//! A voice note's sound played through Windows' audio engine.
//!
//! The sound is decoded and handed to the engine on a thread of its own, in shared mode, the
//! engine signalling each time its buffer has room, so the window's thread never waits on sound.
//! The engine converts the 48,000-a-second sound to whatever its output takes. The default output
//! is followed: where it changes, or the one in use goes, the sound goes on from where it was on
//! the new one.

#![allow(
    unsafe_code,
    reason = "Windows' audio engine is reached through COM, and nothing safe beneath this crate offers it"
)]

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use crate::logic::{ConfinedSamples, Speed, Unplayed, Voice};
use pamba_host::processes::Unanswered;
use windows_core::{HSTRING, PWSTR};

use self::bindings::{
    AUDCLNT_E_DEVICE_INVALIDATED, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CLSCTX, CLSCTX_INPROC_HANDLER,
    CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, CLSCTX_REMOTE_SERVER, COINIT_MULTITHREADED,
    CloseHandle, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CreateEventW,
    HANDLE, IAudioClient, IAudioRenderClient, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
    WAVE_FORMAT_IEEE_FLOAT, WAVEFORMATEX, WaitForSingleObject, eConsole, eRender,
};

#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::unwrap_used,
    dead_code,
    elided_lifetimes_in_paths,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    trivial_casts,
    unreachable_pub,
    unsafe_code,
    reason = "written by Microsoft's generator from Windows' own metadata: see `tools/bind`"
)]
#[rustfmt::skip]
mod bindings;

/// Every context a class may be made in, as Windows' `CLSCTX_ALL` names them, which its metadata
/// does not hold.
const ALL: CLSCTX =
    CLSCTX_INPROC_SERVER | CLSCTX_INPROC_HANDLER | CLSCTX_LOCAL_SERVER | CLSCTX_REMOTE_SERVER;

/// The samples a second the sound is handed over at.
const RATE: u32 = 48_000;

/// The engine's buffer asked for, in hundreds of nanoseconds: 200 ms, so that a busy machine's
/// late turn of this thread is not heard as a gap.
const BUFFER: i64 = 2_000_000;

/// How long the thread waits for the engine's signal before it reads its messages again.
const WAIT_MS: u32 = 50;

/// How often where the sound stands is told while it plays.
const TELL_EVERY: Duration = Duration::from_millis(250);

/// How often the default output is read again, to follow a change of it.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// What the playing thread tells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Heard {
    /// Where in the note the sound heard now stands.
    At(Duration),
    /// The note was played to its end.
    Ended,
    /// A packet was refused; the sound before it was played.
    Refused(Unplayed),
    /// No output took the sound, in Windows' words.
    NoOutput(String),
}

/// How long a note stands paused before its decoding child is let go: a pause to take in what was
/// said keeps it, and a note left paused gives its room to another. Provisional until a child's
/// start is measured.
const IDLE: Duration = Duration::from_secs(10);

/// How long a note waits for room for its decoding child, which another note gives back within
/// one pull's wait of being paused, before it is refused.
const CROWDED_WAIT: Duration = Duration::from_secs(3);

/// What the playing thread is asked.
enum Asked {
    Pause,
    Resume,
    /// Go on from this place in the note.
    At(Duration),
    Speed(Speed),
    /// Let the decoding child go now: another note takes the sound.
    Rest,
}

/// A note playing, or paused, on its thread, which ends as this is dropped.
pub(crate) struct Playing {
    asked: Sender<Asked>,
}

impl Playing {
    /// Plays `voice` from `at` at `speed`, decoded in a confined child, telling `heard` on the
    /// playing thread.
    pub(crate) fn start(
        voice: Arc<Voice<Arc<[u8]>>>,
        at: Duration,
        speed: Speed,
        heard: impl Fn(Heard) + Send + 'static,
    ) -> Self {
        let (asked, given) = mpsc::channel();
        let channels = voice.channels();
        let sound = Sound {
            voice,
            samples: None,
            at,
            speed,
            crowded: None,
        };
        let started = thread::Builder::new()
            .name("pamba-voice".to_owned())
            .spawn(move || in_apartment(|| play(sound, channels, &given, &heard)));
        if let Err(unmade) = started {
            // The thread, and the closure that held `heard`, are gone: nothing can be told.
            drop(unmade);
        }
        Self { asked }
    }

    pub(crate) fn pause(&self) {
        let _ = self.asked.send(Asked::Pause);
    }

    pub(crate) fn resume(&self) {
        let _ = self.asked.send(Asked::Resume);
    }

    /// Goes on from `at`, what was buffered of the sound before it dropped.
    pub(crate) fn at(&self, at: Duration) {
        let _ = self.asked.send(Asked::At(at));
    }

    /// Plays on at `speed` from the sound not yet buffered.
    pub(crate) fn set_speed(&self, speed: Speed) {
        let _ = self.asked.send(Asked::Speed(speed));
    }

    /// Lets the note's decoding child go, to start again where the note stands when it plays on.
    pub(crate) fn rest(&self) {
        let _ = self.asked.send(Asked::Rest);
    }
}

/// The note's sound on the playing thread: its samples from a confined child while one stands,
/// else where the note stands to start one again.
struct Sound {
    voice: Arc<Voice<Arc<[u8]>>>,
    samples: Option<ConfinedSamples<Arc<[u8]>>>,
    /// Where the note stands while no child does.
    at: Duration,
    speed: Speed,
    /// Since when the note has waited for room for its child.
    crowded: Option<Instant>,
}

impl Sound {
    /// Where the next sample given stands.
    fn position(&self) -> Duration {
        self.samples
            .as_ref()
            .map_or(self.at, ConfinedSamples::position)
    }

    /// Fills `into` with the next samples: how many, or `None` while the note waits for room for
    /// its child.
    fn fill(&mut self, into: &mut [f32]) -> Result<Option<usize>, Unplayed> {
        let samples = match &mut self.samples {
            Some(samples) => samples,
            None => match self.voice.samples_confined(self.at) {
                Ok(mut samples) => {
                    samples.set_speed(self.speed);
                    self.samples.insert(samples)
                }
                Err(Unplayed::Unanswered(Unanswered::Crowded)) => return self.crowded(),
                Err(unplayed) => return Err(unplayed),
            },
        };
        match samples.fill(into) {
            Ok(filled) => {
                self.crowded = None;
                Ok(Some(filled))
            }
            Err(Unplayed::Unanswered(Unanswered::Crowded)) => self.crowded(),
            Err(unplayed) => Err(unplayed),
        }
    }

    /// Waits on for room, or refuses once the note has waited [`CROWDED_WAIT`].
    fn crowded(&mut self) -> Result<Option<usize>, Unplayed> {
        let since = *self.crowded.get_or_insert_with(Instant::now);
        if since.elapsed() >= CROWDED_WAIT {
            Err(Unplayed::Unanswered(Unanswered::Crowded))
        } else {
            Ok(None)
        }
    }

    /// Lets the child go, the note standing where it did.
    fn rest(&mut self) {
        if let Some(samples) = self.samples.take() {
            self.at = samples.position();
        }
    }

    /// Goes on from `at` in a child started there.
    fn go_to(&mut self, at: Duration) {
        self.samples = None;
        self.at = at;
        self.crowded = None;
    }

    fn set_speed(&mut self, speed: Speed) {
        self.speed = speed;
        if let Some(samples) = &mut self.samples {
            samples.set_speed(speed);
        }
    }
}

/// Runs `work` in the process's multithreaded apartment, which the audio engine takes, on this
/// thread that is the sound's alone.
fn in_apartment<T>(work: impl FnOnce() -> T) -> T {
    // SAFETY: called once on a thread made for the sound, before any other COM call on it.
    let joined = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED.cast_unsigned()) };
    let answer = work();
    if joined.is_ok() {
        // SAFETY: balances the `CoInitializeEx` that succeeded above, after every interface `work`
        // made has been dropped with it.
        unsafe { CoUninitialize() };
    }
    answer
}

/// How a turn of feeding the engine ended.
enum Fed {
    More,
    /// The note's sound has all been handed over, and the engine has played it.
    Drained,
}

fn play(mut sound: Sound, channels: u16, asked: &Receiver<Asked>, heard: &impl Fn(Heard)) {
    let mut index = 0;
    // SAFETY: the task's name is a constant string; the handle is reverted below on this thread.
    let task = unsafe { AvSetMmThreadCharacteristicsW(&HSTRING::from("Audio"), &raw mut index) };
    let mut paused = false;
    let mut paused_since = Instant::now();
    let mut refused: Option<Unplayed> = None;
    // SAFETY: the enumerator is made and used on this thread, in its apartment.
    let devices: Result<IMMDeviceEnumerator, _> =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, ALL.cast_unsigned()) };
    'output: loop {
        let stream = match devices
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|devices| Stream::open(devices, channels))
        {
            Ok(stream) => stream,
            Err(error) => {
                heard(Heard::NoOutput(error.message()));
                break 'output;
            }
        };
        let mut draining = false;
        if !paused && stream.start().is_err() {
            heard(Heard::NoOutput("the output did not start".to_owned()));
            break 'output;
        }
        let (mut told, mut looked) = (Instant::now(), Instant::now());
        loop {
            // SAFETY: the event is the stream's, open while it stands.
            let _ = unsafe { WaitForSingleObject(stream.event, WAIT_MS) };
            loop {
                match asked.try_recv() {
                    Ok(Asked::Pause) => {
                        if !paused {
                            paused = true;
                            paused_since = Instant::now();
                        }
                        let _ = stream.stop();
                    }
                    Ok(Asked::Resume) => {
                        paused = false;
                        let _ = stream.start();
                    }
                    Ok(Asked::At(at)) => {
                        let _ = stream.stop();
                        let _ = stream.reset();
                        sound.go_to(at);
                        draining = false;
                        refused = None;
                        if !paused {
                            let _ = stream.start();
                        }
                    }
                    Ok(Asked::Speed(speed)) => sound.set_speed(speed),
                    Ok(Asked::Rest) => sound.rest(),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => break 'output,
                }
            }
            if paused {
                if paused_since.elapsed() >= IDLE {
                    sound.rest();
                }
                continue;
            }
            match stream.feed(&mut sound, &mut draining, &mut refused) {
                Ok(Fed::More) => {}
                Ok(Fed::Drained) => {
                    heard(refused.take().map_or(Heard::Ended, Heard::Refused));
                    break 'output;
                }
                Err(error) if error.code() == AUDCLNT_E_DEVICE_INVALIDATED => continue 'output,
                Err(error) => {
                    heard(Heard::NoOutput(error.message()));
                    break 'output;
                }
            }
            if told.elapsed() >= TELL_EVERY {
                told = Instant::now();
                heard(Heard::At(stream.heard_at(sound.position())));
            }
            if looked.elapsed() >= LOOK_EVERY {
                looked = Instant::now();
                if devices.as_ref().is_ok_and(|devices| {
                    default_output(devices).is_ok_and(|now| now != stream.output)
                }) {
                    continue 'output;
                }
            }
        }
    }
    if !task.is_null() {
        // SAFETY: the handle `AvSetMmThreadCharacteristicsW` gave this thread.
        let _ = unsafe { AvRevertMmThreadCharacteristics(task) };
    }
}

/// The default output's identity, in Windows' words.
fn default_output(devices: &IMMDeviceEnumerator) -> windows_core::Result<String> {
    let mut device: Option<IMMDevice> = None;
    // SAFETY: `device` is written by the call, on success, with an interface this thread owns.
    unsafe { devices.GetDefaultAudioEndpoint(eRender, eConsole, &raw mut device) }.ok()?;
    let device = device.ok_or_else(|| windows_core::Error::from(AUDCLNT_E_DEVICE_INVALIDATED))?;
    identity(&device)
}

fn identity(device: &IMMDevice) -> windows_core::Result<String> {
    let mut id = PWSTR::null();
    // SAFETY: Windows writes a string it allocated, freed below once copied.
    unsafe { device.GetId(&raw mut id) }.ok()?;
    // SAFETY: `id` is the string Windows wrote, whole and ended by a nought.
    let text = unsafe { id.to_string() }.unwrap_or_default();
    // SAFETY: frees the string `GetId` allocated, once.
    unsafe { CoTaskMemFree(id.as_ptr().cast()) };
    Ok(text)
}

/// A shared stream on the default output, its buffer signalled by an event.
struct Stream {
    client: IAudioClient,
    render: IAudioRenderClient,
    event: HANDLE,
    frames: u32,
    channels: usize,
    output: String,
}

impl Stream {
    fn open(devices: &IMMDeviceEnumerator, channels: u16) -> windows_core::Result<Self> {
        let mut device: Option<IMMDevice> = None;
        // SAFETY: as in `default_output`.
        unsafe { devices.GetDefaultAudioEndpoint(eRender, eConsole, &raw mut device) }.ok()?;
        let device =
            device.ok_or_else(|| windows_core::Error::from(AUDCLNT_E_DEVICE_INVALIDATED))?;
        let output = identity(&device)?;
        // SAFETY: the client is made on this thread from a device it holds.
        let client: IAudioClient = unsafe { device.Activate(ALL.cast_unsigned(), None) }?;
        let block = 4 * channels;
        let format = WAVEFORMATEX {
            wFormatTag: u16::try_from(WAVE_FORMAT_IEEE_FLOAT).unwrap_or_default(),
            nChannels: channels,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * u32::from(block),
            nBlockAlign: block,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK.cast_unsigned()
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY.cast_unsigned();
        // SAFETY: `format` lives across the call, which copies it.
        unsafe {
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                flags,
                BUFFER,
                0,
                &raw const format,
                None,
            )
        }
        .ok()?;
        // SAFETY: an unnamed, auto-reset event with no security of its own, closed as the stream
        // drops.
        let event = unsafe { CreateEventW(None, false, false, None) };
        if event.is_null() {
            return Err(windows_core::Error::from_thread());
        }
        let opened = (|| {
            // SAFETY: the event stands for as long as the client.
            unsafe { client.SetEventHandle(event) }.ok()?;
            let mut frames = 0;
            // SAFETY: written by the call.
            unsafe { client.GetBufferSize(&raw mut frames) }.ok()?;
            // SAFETY: the client is initialised.
            let render: IAudioRenderClient = unsafe { client.GetService() }?;
            Ok((frames, render))
        })();
        match opened {
            Ok((frames, render)) => Ok(Self {
                client,
                render,
                event,
                frames,
                channels: usize::from(channels),
                output,
            }),
            Err(error) => {
                // SAFETY: the event made above, closed once.
                let _ = unsafe { CloseHandle(event) };
                Err(error)
            }
        }
    }

    fn start(&self) -> windows_core::Result<()> {
        // SAFETY: the client is initialised; starting a started stream is refused harmlessly.
        unsafe { self.client.Start() }.ok()
    }

    fn stop(&self) -> windows_core::Result<()> {
        // SAFETY: as `start`.
        unsafe { self.client.Stop() }.ok()
    }

    fn reset(&self) -> windows_core::Result<()> {
        // SAFETY: called after `stop`, as Windows asks.
        unsafe { self.client.Reset() }.ok()
    }

    fn padding(&self) -> windows_core::Result<u32> {
        let mut padding = 0;
        // SAFETY: written by the call.
        unsafe { self.client.GetCurrentPadding(&raw mut padding) }.ok()?;
        Ok(padding)
    }

    /// Where in the note the sound heard now stands: the next sample decoded, less what waits in
    /// the engine's buffer.
    fn heard_at(&self, position: Duration) -> Duration {
        let waiting = self.padding().unwrap_or(0);
        position.saturating_sub(Duration::from_micros(
            u64::from(waiting) * 1_000_000 / u64::from(RATE),
        ))
    }

    /// Fills the room the engine's buffer has with the next of `sound`, silence after its end and
    /// while it waits for room for its child.
    fn feed(
        &self,
        sound: &mut Sound,
        draining: &mut bool,
        refused: &mut Option<Unplayed>,
    ) -> windows_core::Result<Fed> {
        let padding = self.padding()?;
        if *draining {
            return Ok(if padding == 0 {
                Fed::Drained
            } else {
                Fed::More
            });
        }
        let room = self.frames.saturating_sub(padding);
        if room == 0 {
            return Ok(Fed::More);
        }
        let mut data = std::ptr::null_mut();
        // SAFETY: asks for no more frames than the buffer has room for.
        unsafe { self.render.GetBuffer(room, &raw mut data) }.ok()?;
        let values = room as usize * self.channels;
        let mut waiting = false;
        let filled = if data.is_null() || data.align_offset(align_of::<f32>()) != 0 {
            0
        } else {
            // SAFETY: Windows gave `room` frames of `channels` 32-bit samples at `data`, aligned
            // as checked, writable until `ReleaseBuffer`, and nothing else reads them meanwhile.
            #[allow(
                clippy::cast_ptr_alignment,
                reason = "the pointer's alignment for an f32 is checked just above, before the cast"
            )]
            let buffer = unsafe { std::slice::from_raw_parts_mut(data.cast::<f32>(), values) };
            let filled = match sound.fill(buffer) {
                Ok(Some(filled)) => filled,
                Ok(None) => {
                    waiting = true;
                    0
                }
                Err(error) => {
                    *refused = Some(error);
                    0
                }
            };
            if let Some(rest) = buffer.get_mut(filled * self.channels..) {
                rest.fill(0.0);
            }
            filled
        };
        if filled < room as usize && !waiting {
            *draining = true;
        }
        // SAFETY: releases what `GetBuffer` gave, all of it written.
        unsafe { self.render.ReleaseBuffer(room, 0) }.ok()?;
        Ok(Fed::More)
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.stop();
        // SAFETY: the stream's own event, closed once, after the client stopped signalling it.
        let _ = unsafe { CloseHandle(self.event) };
    }
}
