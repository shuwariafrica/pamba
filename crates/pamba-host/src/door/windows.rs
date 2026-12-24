//! The door as a named pipe that she and the system alone may open.
//!
//! Each declaration below cites the line of Microsoft's `windows-sys` it was read from: at the
//! commit of `windows-rs` that `Cargo.lock` names, `crates/libs/sys/src/Windows/Win32/`.

#![allow(
    unsafe_code,
    reason = "Windows makes named pipes with an access list and names a pipe's server through its C interface alone"
)]

use std::ffi::{OsString, c_void};
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::os::windows::ffi::{OsStrExt as _, OsStringExt as _};
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::path::Path;
use std::ptr::null_mut;
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::{Foreground, Knocked, Unknocked};
use crate::Refused;
use crate::files::windows::{Descriptor, user_sid};
use crate::found::Library;
use crate::refused::windows::{hresult, last, refused};

type Handle = *mut c_void;

/// `winbase/mod.rs:2315`.
const ACCESS_DUPLEX: u32 = 3;
/// `winbase/mod.rs:1610`: the call fails where an instance of the name already stands, so no
/// other process holds the door's name first.
const FIRST_INSTANCE: u32 = 524_288;
/// `winbase/mod.rs:2324`, `:2320`, `:2327`: bytes read and written as bytes, each call waiting.
const BYTES_WAITING: u32 = 0;
/// `winbase/mod.rs:2322`.
const REJECT_REMOTE: u32 = 8;
/// `winbase/mod.rs:2326`.
const UNLIMITED: u32 = 255;
/// The size each side's buffer is asked to hold: a knock and its answer are a line each.
const BUFFER: u32 = 4096;
/// `winerror/mod.rs:3498`: a client connected between the instance's making and its wait.
const PIPE_CONNECTED: i32 = 535;
/// `winerror/mod.rs:3497`.
const PIPE_BUSY: i32 = 231;
/// `winerror/mod.rs:3433`.
const OPERATION_ABORTED: i32 = 995;
/// `shared/mod.rs:418`.
const INVALID_HANDLE: Handle = std::ptr::without_provenance_mut(usize::MAX);
/// `bcrypt/mod.rs:774`.
const SYSTEM_RNG: u32 = 2;
/// `winnt/mod.rs:9600`.
const QUERY_LIMITED: u32 = 4096;
/// `winerror/mod.rs:3581`.
const PROC_NOT_FOUND: u32 = 127;
/// How often a knock looks again for the door's file and a free instance.
const AGAIN: Duration = Duration::from_millis(20);
/// How long a read cancelled at its wait is given to end.
const CANCELLED: Duration = Duration::from_millis(50);

/// `minwinbase/mod.rs:430`.
#[repr(C)]
struct SecurityAttributes {
    length: u32,
    descriptor: *mut c_void,
    inherit: i32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    /// `namedpipeapi/mod.rs:6`.
    fn CreateNamedPipeW(
        name: *const u16,
        open_mode: u32,
        pipe_mode: u32,
        instances: u32,
        out_size: u32,
        in_size: u32,
        timeout: u32,
        attributes: *const SecurityAttributes,
    ) -> Handle;
    /// `namedpipeapi/mod.rs:4`.
    fn ConnectNamedPipe(pipe: Handle, overlapped: *mut c_void) -> i32;
    /// `winbase/mod.rs:387`.
    fn GetNamedPipeServerProcessId(pipe: Handle, number: *mut u32) -> i32;
    /// `winbase/mod.rs:698`.
    fn QueryFullProcessImageNameW(
        process: Handle,
        flags: u32,
        name: *mut u16,
        size: *mut u32,
    ) -> i32;
    /// `processthreadsapi/mod.rs:102`.
    fn OpenProcess(access: u32, inherit: i32, number: u32) -> Handle;
    /// `ioapiset/mod.rs:6`.
    fn CancelSynchronousIo(thread: Handle) -> i32;
}

/// `bcrypt/mod.rs:59`.
type GenRandom = unsafe extern "system" fn(*mut c_void, *mut u8, u32, u32) -> i32;

/// The secret kept in `file` as 32 hexadecimal digits, or one drawn now and written there where
/// the file holds none.
pub(super) fn secret(file: &Path) -> Result<String, Refused> {
    let kept = std::fs::read_to_string(file).ok();
    let whole = |kept: &&str| kept.len() == 32 && kept.bytes().all(|byte| byte.is_ascii_hexdigit());
    if let Some(kept) = kept.as_deref().map(str::trim).filter(whole) {
        return Ok(kept.to_owned());
    }
    let mut drawn = String::with_capacity(32);
    for byte in random()? {
        let _ = write!(drawn, "{byte:02x}");
    }
    std::fs::write(file, &drawn).map_err(|error| {
        refused(
            error
                .raw_os_error()
                .map_or(-1, |code| hresult(code.cast_unsigned())),
        )
    })?;
    Ok(drawn)
}

/// 16 bytes from the system's preferred generator.
fn random() -> Result<[u8; 16], Refused> {
    let bcrypt = Library::system("bcrypt.dll").ok_or_else(last)?;
    let generate = bcrypt
        .function(c"BCryptGenRandom")
        // SAFETY: the function's declaration, cited at its type, states this type.
        .map(|function| unsafe {
            std::mem::transmute::<unsafe extern "system" fn(), GenRandom>(function)
        })
        .ok_or_else(|| refused(hresult(PROC_NOT_FOUND)))?;
    let mut bytes = [0_u8; 16];
    // SAFETY: the buffer holds the count given; the system's generator needs no handle.
    let status = unsafe { generate(null_mut(), bytes.as_mut_ptr(), 16, SYSTEM_RNG) };
    if status != 0 {
        return Err(refused(status));
    }
    Ok(bytes)
}

/// One instance of the door, she and the system alone admitted.
fn instance(name: &[u16], sddl: &str, first: bool) -> Result<OwnedHandle, Refused> {
    let descriptor = Descriptor::of(sddl)?;
    let attributes = SecurityAttributes {
        length: u32::try_from(size_of::<SecurityAttributes>()).unwrap_or(0),
        descriptor: descriptor.as_ptr(),
        inherit: 0,
    };
    let open_mode = ACCESS_DUPLEX | if first { FIRST_INSTANCE } else { 0 };
    // SAFETY: the name is nul-ended; the attributes and the descriptor they name live for the call.
    let pipe = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            open_mode,
            BYTES_WAITING | REJECT_REMOTE,
            UNLIMITED,
            BUFFER,
            BUFFER,
            0,
            &raw const attributes,
        )
    };
    if pipe == INVALID_HANDLE {
        return Err(last());
    }
    // SAFETY: Windows' own handle, just made, owned here alone.
    Ok(unsafe { OwnedHandle::from_raw_handle(pipe) })
}

#[derive(Debug)]
pub(super) struct Door {
    name: Vec<u16>,
    sddl: String,
    first: OwnedHandle,
}

impl Door {
    pub(super) fn open(name_file: &Path, identifier: &str) -> Result<Self, Refused> {
        let secret = random()?;
        let mut name = format!(r"\\.\pipe\{identifier}.");
        for byte in secret {
            let _ = write!(name, "{byte:02x}");
        }
        let sddl = format!("D:P(A;;GA;;;SY)(A;;GA;;;{})", user_sid()?);
        let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let first = instance(&wide, &sddl, true)?;
        std::fs::write(name_file, &name).map_err(|error| {
            refused(
                error
                    .raw_os_error()
                    .map_or(-1, |code| hresult(code.cast_unsigned())),
            )
        })?;
        Ok(Self {
            name: wide,
            sddl,
            first,
        })
    }

    pub(super) fn serve(
        self,
        on_knock: impl Fn(Knocked) + Send + Sync + 'static,
    ) -> JoinHandle<Refused> {
        let on_knock = Arc::new(on_knock);
        thread::spawn(move || {
            let Self { name, sddl, first } = self;
            let mut current = first;
            loop {
                // SAFETY: the instance is open; no overlapped structure, so the call waits.
                if unsafe { ConnectNamedPipe(current.as_raw_handle(), null_mut()) } == 0
                    && io::Error::last_os_error().raw_os_error() != Some(PIPE_CONNECTED)
                {
                    return last();
                }
                // The next instance stands before this knock is read, so a second launch close
                // behind finds the door.
                let next = match instance(&name, &sddl, false) {
                    Ok(next) => next,
                    Err(refused) => return refused,
                };
                let taken = std::mem::replace(&mut current, next);
                let on_knock = Arc::clone(&on_knock);
                thread::spawn(move || {
                    on_knock(Knocked {
                        side: Talk(Some(File::from(taken))),
                    });
                });
            }
        })
    }
}

/// One side of a knock: a pipe's end, read within a wait.
#[derive(Debug)]
pub(super) struct Talk(Option<File>);

impl Talk {
    pub(super) fn write(&mut self, words: &[u8]) -> io::Result<()> {
        let file = self.0.as_mut().ok_or_else(closed)?;
        file.write_all(words)?;
        file.flush()
    }

    pub(super) fn line(&mut self, longest: usize, wait: Duration) -> io::Result<Vec<u8>> {
        self.within(wait, move |file| {
            let mut line = Vec::new();
            let mut byte = [0_u8];
            while line.len() < longest {
                if file.read(&mut byte)? == 0 {
                    break;
                }
                line.push(byte[0]);
                if byte[0] == b'\n' {
                    break;
                }
            }
            Ok(line)
        })
    }

    pub(super) fn read_to_end(&mut self, longest: usize, wait: Duration) -> io::Result<Vec<u8>> {
        let longest = u64::try_from(longest).unwrap_or(u64::MAX);
        self.within(wait, move |file| {
            let mut said = Vec::new();
            file.take(longest).read_to_end(&mut said)?;
            Ok(said)
        })
    }

    /// `read` over the pipe on a thread of its own, its call cancelled where `wait` passes: a
    /// read from a pipe has no time of its own.
    fn within<T: Send + 'static>(
        &mut self,
        wait: Duration,
        read: impl FnOnce(&mut File) -> io::Result<T> + Send + 'static,
    ) -> io::Result<T> {
        let mut file = self.0.take().ok_or_else(closed)?;
        let (done, finished) = mpsc::channel();
        let reader = thread::spawn(move || {
            let read = read(&mut file);
            let _ = done.send(());
            (file, read)
        });
        let timed_out = finished.recv_timeout(wait).is_err();
        if timed_out {
            while !reader.is_finished() {
                // SAFETY: the reader's thread handle is open while its `JoinHandle` stands; a
                // call not yet in its read is cancelled at the next pass.
                let _ = unsafe { CancelSynchronousIo(reader.as_raw_handle()) };
                thread::sleep(CANCELLED);
            }
        }
        let (file, read) = reader
            .join()
            .map_err(|_| io::Error::other("the read's thread ended in a panic"))?;
        self.0 = Some(file);
        match read {
            Err(error) if timed_out && error.raw_os_error() == Some(OPERATION_ABORTED) => {
                Err(io::Error::from(io::ErrorKind::TimedOut))
            }
            read => read,
        }
    }
}

fn closed() -> io::Error {
    io::Error::other("the knock's pipe is closed")
}

pub(super) fn knock(name_file: &Path, within: Duration) -> Result<(Talk, Foreground), Unknocked> {
    let until = Instant::now() + within;
    let busy = |error: &io::Error| {
        error.raw_os_error() == Some(PIPE_BUSY) || error.kind() == io::ErrorKind::NotFound
    };
    let unreached = |error: &io::Error| {
        Unknocked::Unreached(refused(
            error
                .raw_os_error()
                .map_or(-1, |code| hresult(code.cast_unsigned())),
        ))
    };
    let pipe = loop {
        match std::fs::read_to_string(name_file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(unreached(&error)),
            Err(_) if Instant::now() >= until => return Err(Unknocked::Unanswered),
            Err(_) => thread::sleep(AGAIN),
            Ok(name) => match OpenOptions::new().read(true).write(true).open(name.trim()) {
                Ok(pipe) => break pipe,
                Err(error) if busy(&error) && Instant::now() < until => thread::sleep(AGAIN),
                Err(error) if busy(&error) => return Err(Unknocked::Unanswered),
                Err(error) => return Err(unreached(&error)),
            },
        }
    };
    let mut number = 0_u32;
    // SAFETY: the pipe is open; the out-pointer is live for the call.
    let foreground =
        if unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &raw mut number) } == 0 {
            Foreground::Refused(last())
        } else if !runs_this_program(number) {
            Foreground::NotThisProgram
        } else {
            match crate::processes::hand_foreground(number) {
                Ok(()) => Foreground::Handed,
                Err(refused) => Foreground::Refused(refused),
            }
        };
    Ok((Talk(Some(pipe)), foreground))
}

/// Whether the process numbered `number` runs the file this one runs.
fn runs_this_program(number: u32) -> bool {
    let Ok(ours) = std::env::current_exe() else {
        return false;
    };
    // SAFETY: a number and an access right; the handle answered is owned below.
    let process = unsafe { OpenProcess(QUERY_LIMITED, 0, number) };
    if process.is_null() {
        return false;
    }
    // SAFETY: Windows' own handle, just opened, owned here alone.
    let process = unsafe { OwnedHandle::from_raw_handle(process) };
    let mut image = vec![0_u16; 32_768];
    let mut length = u32::try_from(image.len()).unwrap_or(0);
    // SAFETY: the process is open; the buffer holds the length given.
    if unsafe {
        QueryFullProcessImageNameW(
            process.as_raw_handle(),
            0,
            image.as_mut_ptr(),
            &raw mut length,
        )
    } == 0
    {
        return false;
    }
    let theirs = OsString::from_wide(
        image
            .get(..usize::try_from(length).unwrap_or(0))
            .unwrap_or_default(),
    );
    let ours: Vec<u16> = ours.as_os_str().encode_wide().collect();
    theirs
        .to_string_lossy()
        .eq_ignore_ascii_case(&String::from_utf16_lossy(&ours))
}
