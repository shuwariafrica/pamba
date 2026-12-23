//! A confined child, run from inside the program's own job: answering; overrunning its memory, its
//! work and its time; panicking; asked a task it was not given; and trying to reach beyond its
//! confinement. A child kept over a source: each pull's work bounded alone, the source's end told
//! and asked again, one such child at a time, and a child that stops reading or answers past its
//! bounds told by what the program read of it.
//! Two children living at once, each reaching nothing of the other's; the program's job holding the
//! child as well as the child's own. The program's profiles forgotten, each container's folder
//! gone, and a child started after it answering.
//! Two copies of the program at a path new to Windows, each starting its first child at one
//! instant, so that both make the copy's container profile at once. A process of Low integrity
//! holding every lock name it can reach while a copy starts its first child.
//! Then a start outside the job that waits for the program's end. Each verdict is a
//! line on standard output, and the program exits with 0 where every one is as named.
//!
//! ```text
//! processes <folder>
//! ```
//!
//! The start outside writes `<folder>/outside.txt` once the program has ended.

use std::ffi::OsStr;
use std::io::Read as _;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use pamba_host::processes::{
    Bounded, Bounds, Source, Task, Unanswered, Waits, end_with_this_one, forget_profiles,
    forget_profiles_of, serve, start_outside, starter,
};

const TASKS: [Task; 11] = [
    Task::pulled("holds", holds),
    Task::new("peeks", peeks),
    Task::pulled("burns", burns),
    Task::pulled("deaf", deaf),
    Task::pulled("boasts", boasts),
    Task::new("echo", echo),
    Task::new("greedy", greedy),
    Task::new("spins", spins),
    Task::new("sleeps", sleeps),
    Task::new("panics", panics),
    Task::new("reach", reach),
];

/// The memory each child is given.
const MEMORY: usize = 64 << 20;

/// The work each child is given.
const WORK: Duration = Duration::from_secs(2);

/// The time each child is given however little it works.
const WAIT: Duration = Duration::from_secs(5);

/// The time a child whose case is its work is given: far past the time its work takes on a loaded
/// machine, so that its work, not its wait, is what ends it.
const WORKING_WAIT: Duration = Duration::from_secs(120);

fn echo(input: Vec<u8>) -> Vec<u8> {
    input.into_iter().rev().collect()
}

fn greedy(_input: Vec<u8>) -> Vec<u8> {
    // Four times what it was given, touched, so that the memory is committed.
    let mut held = Vec::new();
    for _ in 0..256 {
        held.push(vec![1_u8; 1 << 20]);
    }
    vec![u8::try_from(held.len() % 256).unwrap_or(0)]
}

/// Spins until its work bound ends it.
fn spins(_input: Vec<u8>) -> Vec<u8> {
    let mut turns = 0_u64;
    loop {
        turns = std::hint::black_box(turns.wrapping_add(1));
    }
}

fn sleeps(input: Vec<u8>) -> Vec<u8> {
    std::thread::sleep(Duration::from_secs(60));
    input
}

/// A source that answers as many pulls as its input's one byte says, each after spinning for as
/// many hundredths of the work bound as the request's one byte asks, counted in the processor time
/// it spends, as its bound counts it, so that a loaded machine stretches its spin and not its work.
struct Burns(u8);

impl Source for Burns {
    fn pull(&mut self, request: Vec<u8>) -> Option<Vec<u8>> {
        if self.0 == 0 {
            return None;
        }
        self.0 -= 1;
        let spin = WORK * u32::from(request.first().copied().unwrap_or(0)) / 100;
        let begun = windows::worked();
        let mut turns = 0_u64;
        while windows::worked().saturating_sub(begun) < spin {
            turns = turns.wrapping_add(1);
        }
        Some(turns.to_le_bytes().to_vec())
    }
}

fn burns(input: Vec<u8>) -> Box<dyn Source> {
    Box::new(Burns(input.into_iter().next().unwrap_or(0)))
}

/// A source whose opening never ends, so that its child reads no request.
fn deaf(_input: Vec<u8>) -> Box<dyn Source> {
    std::thread::sleep(Duration::from_secs(60));
    Box::new(Burns(0))
}

/// A source that answers each pull with as many bytes as its input's one byte says.
struct Boasts(usize);

impl Source for Boasts {
    fn pull(&mut self, _request: Vec<u8>) -> Option<Vec<u8>> {
        Some(vec![7; self.0])
    }
}

fn boasts(input: Vec<u8>) -> Box<dyn Source> {
    Box::new(Boasts(usize::from(input.into_iter().next().unwrap_or(0))))
}

#[allow(clippy::panic, reason = "a panic in the child is the case")]
fn panics(_input: Vec<u8>) -> Vec<u8> {
    panic!("the child's own failure");
}

/// Tries, from inside the child, to read the file and reach the port its input names, and to start
/// a process; answers what it reached, a line each.
fn reach(input: Vec<u8>) -> Vec<u8> {
    let input = String::from_utf8(input).unwrap_or_default();
    let mut lines = input.lines();
    let file = lines.next().unwrap_or_default();
    let port = lines
        .next()
        .and_then(|port| port.parse::<SocketAddr>().ok());
    let read = std::fs::File::open(file).and_then(|mut opened| {
        let mut text = String::new();
        opened.read_to_string(&mut text).map(|_| text)
    });
    let connected = port.map(|port| TcpStream::connect_timeout(&port, Duration::from_secs(2)));
    let started = Command::new("cmd.exe").args(["/c", "exit", "0"]).status();
    let kept = std::fs::write(std::env::temp_dir().join("pamba-kept.txt"), "kept");
    format!(
        "file {}\nnetwork {}\nprocess {}\ntemp {}\n",
        if read.is_ok() { "reached" } else { "refused" },
        match connected {
            Some(Ok(_)) => "reached",
            Some(Err(_)) => "refused",
            None => "unasked",
        },
        if started.is_ok() {
            "reached"
        } else {
            "refused"
        },
        if kept.is_ok() { "reached" } else { "refused" },
    )
    .into_bytes()
}

fn main() -> ExitCode {
    if let Some(code) = serve(&TASKS) {
        return code;
    }
    let mut arguments = std::env::args_os().skip(1);
    let Some(first) = arguments.next() else {
        println!("usage: processes <folder>");
        return ExitCode::from(2);
    };
    if first == "outside" {
        return outside(arguments.next().map(PathBuf::from));
    }
    if first == "first" {
        return first_child(arguments.next());
    }
    if first == "squat" {
        return squat(arguments.next());
    }
    let folder = PathBuf::from(first);
    let mut held = true;
    let joined = end_with_this_one();
    held &= said(
        "joined the program's job",
        joined.is_ok(),
        &format!("{joined:?}"),
    );
    let Ok(bounds) = Bounds::new(MEMORY, WORK, WAIT) else {
        println!("NOT bounds refused");
        return ExitCode::FAILURE;
    };
    let bounded = |task| Bounded::new(task, bounds);
    let answered = bounded("echo").run(b"abc");
    held &= said(
        "echo answers its input reversed",
        answered.as_deref() == Ok(b"cba".as_slice()),
        &format!("{answered:?}"),
    );
    let overran = bounded("greedy").run(b"");
    held &= said(
        "greedy overran its memory",
        overran == Err(Unanswered::Overran),
        &format!("{overran:?}"),
    );
    let Ok(working) = Bounds::new(MEMORY, WORK, WORKING_WAIT) else {
        println!("NOT bounds refused");
        return ExitCode::FAILURE;
    };
    held &= spent(working);
    let begun = Instant::now();
    let slept = bounded("sleeps").run(b"");
    let took = begun.elapsed();
    held &= said(
        "sleeps, spending no work, was ended at its wait",
        slept == Err(Unanswered::OutOfTime) && took < WAIT + Duration::from_secs(2),
        &format!("{slept:?} after {took:?}"),
    );
    let panicked = bounded("panics").run(b"");
    held &= said(
        "a panic ends the child alone",
        matches!(panicked, Err(Unanswered::Ended { code }) if code != 0),
        &format!("{panicked:?}"),
    );
    let unnamed = bounded("unnamed").run(b"");
    held &= said(
        "a task it was not given ends it with 2",
        unnamed == Err(Unanswered::Ended { code: 2 }),
        &format!("{unnamed:?}"),
    );
    held &= confined(&folder, bounds);
    held &= neighbours(bounds);
    held &= forgotten(bounds);
    held &= forgotten_by_another(&folder);
    held &= pulled(bounds, working);
    held &= together(&folder);
    held &= squatted(&folder);
    let _ = std::fs::remove_file(folder.join("outside.txt"));
    let started = std::env::current_exe()
        .map_err(|error| error.to_string())
        .and_then(|me| {
            start_outside(
                &me,
                &[OsStr::new("outside"), folder.as_os_str()],
                &std::env::temp_dir(),
                Waits::OnThisProgram,
            )
            .map_err(|refused| refused.to_string())
        });
    held &= said(
        "started outside the job, waiting on the program",
        started.is_ok(),
        &format!("{started:?}"),
    );
    if held {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Whether the child reached none of a file of the program's, a port it listens on, and a process.
fn confined(folder: &std::path::Path, bounds: Bounds) -> bool {
    let secret = folder.join("secret.txt");
    let listener = TcpListener::bind("127.0.0.1:0");
    let written = std::fs::write(&secret, "hers");
    let (Ok(listener), Ok(())) = (listener, written) else {
        return said("confinement", false, "the file or the port was not made");
    };
    let port = listener
        .local_addr()
        .map_or_default(|address| address.to_string());
    let input = format!("{}\n{port}\n", secret.display());
    let answer = Bounded::new("reach", bounds).run(input.as_bytes());
    let text = answer
        .as_deref()
        .map_or_default(String::from_utf8_lossy)
        .into_owned();
    said(
        "the child reached no file, network or process",
        text == "file refused\nnetwork refused\nprocess refused\ntemp refused\n",
        &format!("{answer:?} {text:?}"),
    )
}

/// Whether a child that spins past its work is ended at its work.
fn spent(working: Bounds) -> bool {
    let begun = Instant::now();
    let spun = Bounded::new("spins", working).run(b"");
    let took = begun.elapsed();
    said(
        "spins spent its work",
        spun == Err(Unanswered::OutOfWork),
        &format!("{spun:?} after {took:?}"),
    )
}

/// Whether a child kept over a source bounds each pull's work alone and tells the source's end,
/// whether the program holds one such child at a time, and whether a pull to a child that reads no
/// request, or answers past the bounds, ends within its wait and is told by what the program read,
/// not by the code the program ended the child with. Each child is let go before the next opens.
fn pulled(bounds: Bounds, working: Bounds) -> bool {
    let mut held = burned(working);
    held &= spun(working);
    held &= unread(bounds);
    held &= boasted(bounds);
    held
}

fn burned(bounds: Bounds) -> bool {
    let mut held = true;
    let opened = Bounded::new("burns", bounds).open(&[3]);
    let Ok(mut burning) = opened else {
        return said("a child kept over a source", false, &format!("{opened:?}"));
    };
    // Each spins 0.6 of the work: together past it, each within it.
    let first = burning.pull(&[60]).map(|answer| answer.is_some());
    let second = burning.pull(&[60]).map(|answer| answer.is_some());
    held &= said(
        "two pulls, together past the work, each answered",
        first == Ok(true) && second == Ok(true),
        &format!("{first:?} {second:?}"),
    );
    let third = burning.pull(&[0]).map(|answer| answer.is_some());
    let ended = burning.pull(&[0]);
    let again = burning.pull(&[0]);
    held &= said(
        "the source's end told after its last answer, and again when asked again",
        third == Ok(true) && ended == Ok(None) && again == Ok(None),
        &format!("{third:?} {ended:?} {again:?}"),
    );
    let crowded = Bounded::new("burns", bounds).open(&[3]);
    held &= said(
        "a second child kept over a source while the first lives is refused",
        matches!(crowded, Err(Unanswered::Crowded)),
        &format!("{crowded:?}"),
    );
    held
}

fn spun(bounds: Bounds) -> bool {
    let Ok(mut spinning) = Bounded::new("burns", bounds).open(&[3]) else {
        return said("a second child kept over a source", false, "not opened");
    };
    let begun = Instant::now();
    let spun = spinning.pull(&[250]);
    let took = begun.elapsed();
    let after = spinning.pull(&[0]);
    said(
        "a pull past its work ends the child, and the pull after says so",
        spun == Err(Unanswered::OutOfWork) && after == spun,
        &format!("{spun:?} after {took:?}, then {after:?}"),
    )
}

fn unread(bounds: Bounds) -> bool {
    let Ok(mut deaf) = Bounded::new("deaf", bounds).open(&[]) else {
        return said("a child that reads nothing", false, "not opened");
    };
    // Larger than the pipe's buffer, so that its write blocks on a child that does not read.
    let begun = Instant::now();
    let pulled = deaf.pull(&vec![0; 1 << 20]);
    let took = begun.elapsed();
    said(
        "a pull to a child that reads nothing ends with its wait",
        pulled == Err(Unanswered::OutOfTime) && took < WAIT + Duration::from_secs(7),
        &format!("{pulled:?} after {took:?}"),
    )
}

fn boasted(bounds: Bounds) -> bool {
    let Ok(mut boasting) = Bounded::new("boasts", bounds.answering(16)).open(&[64]) else {
        return said("a child that answers past its bounds", false, "not opened");
    };
    let torn = boasting.pull(&[0]);
    said(
        "an answer past the bounds is torn",
        torn == Err(Unanswered::Torn),
        &format!("{torn:?}"),
    )
}

/// Hand declarations, each read from Microsoft's `windows-sys` at the commit `Cargo.lock` names,
/// `crates/libs/sys/src/Windows/Win32/`: the calls a child tries against its neighbour, and the
/// program's read of its own job.
#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "the cases try what only Windows' C interface offers: named objects, other processes and the job's list"
)]
mod windows {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    type Handle = *mut c_void;

    /// `winnt/mod.rs:12243`.
    const SYNCHRONIZE: u32 = 0x0010_0000;
    /// `PROCESS_VM_READ`, `PROCESS_VM_WRITE` and `PROCESS_DUP_HANDLE`, `winnt/mod.rs:9609`, `:9610`
    /// and `:8998`: what a child taking over its neighbour would ask.
    const TAKE_OVER: u32 = 16 | 32 | 64;
    /// `JobObjectBasicProcessIdList`, `winnt/mod.rs:6144`.
    const PROCESS_IDS: i32 = 3;
    /// `winnt/mod.rs:13087`.
    const TOKEN_QUERY: u32 = 8;
    /// `TokenUser`, `winnt/mod.rs:13438`.
    const TOKEN_USER: i32 = 1;
    /// S-1-16-8192, the Medium integrity label, as Windows lays a SID out.
    const MEDIUM_LABEL: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 16, 0x00, 0x20, 0, 0];

    #[link(name = "kernel32")]
    unsafe extern "system" {
        /// `synchapi/mod.rs:14`.
        fn CreateEventW(
            attributes: *const c_void,
            manual: i32,
            set: i32,
            name: *const u16,
        ) -> Handle;
        /// `synchapi/mod.rs:64`.
        fn OpenEventW(access: u32, inherit: i32, name: *const u16) -> Handle;
        /// `processthreadsapi/mod.rs:102`.
        fn OpenProcess(access: u32, inherit: i32, process: u32) -> Handle;
        /// `handleapi/mod.rs:2`.
        fn CloseHandle(handle: Handle) -> i32;
        /// `jobapi2/mod.rs:9`.
        fn QueryInformationJobObject(
            job: Handle,
            class: i32,
            information: *mut c_void,
            size: u32,
            returned: *mut u32,
        ) -> i32;
        /// `synchapi/mod.rs:22`.
        fn CreateMutexW(attributes: *const c_void, owned: i32, name: *const u16) -> Handle;
        /// `synchapi/mod.rs:66`.
        fn OpenMutexW(access: u32, inherit: i32, name: *const u16) -> Handle;
        /// `synchapi/mod.rs:108`.
        fn WaitForSingleObject(handle: Handle, milliseconds: u32) -> u32;
        /// `namespaceapi/mod.rs:6`.
        fn CreateBoundaryDescriptorW(name: *const u16, flags: u32) -> Handle;
        /// `namespaceapi/mod.rs:2`.
        fn AddSIDToBoundaryDescriptor(boundary: *mut Handle, sid: *const c_void) -> i32;
        /// `winbase/mod.rs:18`.
        fn AddIntegrityLabelToBoundaryDescriptor(
            boundary: *mut Handle,
            label: *const c_void,
        ) -> i32;
        /// `namespaceapi/mod.rs:8`.
        fn CreatePrivateNamespaceW(
            attributes: *const c_void,
            boundary: *const c_void,
            alias: *const u16,
        ) -> Handle;
        /// `namespaceapi/mod.rs:12`.
        fn OpenPrivateNamespaceW(boundary: *const c_void, alias: *const u16) -> Handle;
        /// `processthreadsapi/mod.rs:24`.
        fn GetCurrentProcess() -> Handle;
        /// `processthreadsapi/mod.rs:104`.
        fn OpenProcessToken(process: Handle, access: u32, token: *mut Handle) -> i32;
        /// `processthreadsapi/mod.rs:64`.
        fn GetProcessTimes(
            process: Handle,
            created: *mut u64,
            exited: *mut u64,
            kernel: *mut u64,
            user: *mut u64,
        ) -> i32;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        /// `securitybaseapi/mod.rs:134`.
        fn GetTokenInformation(
            token: Handle,
            class: i32,
            information: *mut c_void,
            size: u32,
            returned: *mut u32,
        ) -> i32;
    }

    /// The name the holding child gives its event, in the namespace Windows gives its container.
    const NAME: &str = "Local\\Pamba.Neighbour";

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Makes the named event, held open until the value drops.
    pub(crate) struct Event(Handle);

    impl Event {
        pub(crate) fn made() -> Option<Self> {
            let name = wide(NAME);
            // SAFETY: no attributes; the name is nul-ended and lives for the call.
            let event = unsafe { CreateEventW(null(), 1, 0, name.as_ptr()) };
            (!event.is_null()).then_some(Self(event))
        }
    }

    impl Drop for Event {
        fn drop(&mut self) {
            // SAFETY: the handle was made for this value alone, and is closed once.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    /// Whether the event the neighbour made opens here.
    pub(crate) fn event_reached() -> bool {
        let name = wide(NAME);
        // SAFETY: the name is nul-ended and lives for the call.
        let event = unsafe { OpenEventW(SYNCHRONIZE, 0, name.as_ptr()) };
        if event.is_null() {
            return false;
        }
        // SAFETY: opened above, closed once.
        let _ = unsafe { CloseHandle(event) };
        true
    }

    /// Whether the process numbered `number` opens here for reading and writing its memory.
    pub(crate) fn process_reached(number: u32) -> bool {
        // SAFETY: no pointers.
        let process = unsafe { OpenProcess(TAKE_OVER, 0, number) };
        if process.is_null() {
            return false;
        }
        // SAFETY: opened above, closed once.
        let _ = unsafe { CloseHandle(process) };
        true
    }

    /// Makes or takes every lock its program's container `name` could be guarded by, as a process
    /// of Low integrity would to refuse that program's starts: a mutex of the lock's name in the
    /// session's namespace, the namespace Pamba keeps its locks in, and the lock inside it, made or
    /// opened and waited on; then a namespace of the same alias bounded by the user alone. Says
    /// what each answered; what it holds stays held until the process ends.
    pub(crate) fn squat(name: &str) -> String {
        let mut said = Vec::new();
        let local = wide(&format!("Local\\{name}.Profile"));
        // SAFETY: no attributes; the name is nul-ended and lives for the call.
        let made = unsafe { CreateMutexW(null(), 1, local.as_ptr()) };
        said.push(answer("session lock", !made.is_null()));
        let Some(user) = user_sid() else {
            said.push("user unread".to_owned());
            return said.join("; ");
        };
        let labelled = boundary(&user, true);
        let alias = wide("PambaBounded");
        // SAFETY: no attributes; the boundary and the alias live for the call.
        let space = unsafe { CreatePrivateNamespaceW(null(), labelled, alias.as_ptr()) };
        said.push(answer("namespace made", !space.is_null()));
        // SAFETY: the boundary and the alias live for the call.
        let opened = unsafe { OpenPrivateNamespaceW(labelled, alias.as_ptr()) };
        said.push(answer("namespace opened", !opened.is_null()));
        let lock = wide(&format!("PambaBounded\\{name}.Profile"));
        // SAFETY: no attributes; the name is nul-ended and lives for the call.
        let made = unsafe { CreateMutexW(null(), 1, lock.as_ptr()) };
        said.push(answer("lock made", !made.is_null()));
        // SAFETY: the name is nul-ended and lives for the call.
        let taken = unsafe { OpenMutexW(SYNCHRONIZE, 0, lock.as_ptr()) };
        // SAFETY: the handle is open, where Windows answered one.
        let taken = !taken.is_null() && unsafe { WaitForSingleObject(taken, 0) } == 0;
        said.push(answer("lock taken", taken));
        let plain = boundary(&user, false);
        // SAFETY: no attributes; the boundary and the alias live for the call.
        let alike = unsafe { CreatePrivateNamespaceW(null(), plain, alias.as_ptr()) };
        said.push(answer("namespace alike made", !alike.is_null()));
        said.join("; ")
    }

    fn answer(what: &str, done: bool) -> String {
        if done {
            what.to_owned()
        } else {
            format!("{what} refused {}", std::io::Error::last_os_error())
        }
    }

    /// The boundary Pamba bounds its lock namespace by: the user's SID, and the Medium label where
    /// `labelled`. Never freed: the process ends soon after.
    fn boundary(user: &[u8], labelled: bool) -> Handle {
        let name = wide("Pamba.Bounded");
        // SAFETY: the name is nul-ended and lives for the call.
        let mut boundary = unsafe { CreateBoundaryDescriptorW(name.as_ptr(), 0) };
        // SAFETY: the boundary may be moved by the call, which writes it back; the SID lives for
        // the call.
        let _ = unsafe { AddSIDToBoundaryDescriptor(&raw mut boundary, user.as_ptr().cast()) };
        if labelled {
            // SAFETY: as above; the label is a constant.
            let _ = unsafe {
                AddIntegrityLabelToBoundaryDescriptor(
                    &raw mut boundary,
                    MEDIUM_LABEL.as_ptr().cast(),
                )
            };
        }
        boundary
    }

    /// The SID of the user this process runs as.
    fn user_sid() -> Option<Vec<u8>> {
        let mut token = null_mut();
        // SAFETY: the process's own pseudo handle; the out-pointer is live for the call.
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) } == 0 {
            return None;
        }
        let mut read = [0_usize; 16];
        let mut returned = 0_u32;
        // SAFETY: the token is open; the buffer's size is given.
        let got = unsafe {
            GetTokenInformation(
                token,
                TOKEN_USER,
                read.as_mut_ptr().cast(),
                u32::try_from(size_of_val(&read)).unwrap_or(0),
                &raw mut returned,
            )
        };
        // SAFETY: opened above, closed once.
        let _ = unsafe { CloseHandle(token) };
        if got == 0 {
            return None;
        }
        // SAFETY: the buffer opens with a pointer to the SID, inside it.
        let sid = unsafe { read.as_ptr().cast::<*const u8>().read() };
        if sid.is_null() {
            return None;
        }
        // SAFETY: the SID lies inside the buffer: 8 bytes and four to each sub-authority, whose
        // count is its second byte.
        let length = 8 + 4 * usize::from(unsafe { sid.add(1).read() });
        // SAFETY: as above.
        Some(unsafe { std::slice::from_raw_parts(sid, length) }.to_vec())
    }

    /// The processor time this process has spent in user mode.
    pub(crate) fn worked() -> std::time::Duration {
        let (mut created, mut exited, mut kernel, mut user) = (0, 0, 0, 0);
        // SAFETY: the process's own pseudo handle; each out-pointer is live for the call, and a
        // `FILETIME` is two `u32` laid out as one little-endian `u64`.
        let read = unsafe {
            GetProcessTimes(
                GetCurrentProcess(),
                &raw mut created,
                &raw mut exited,
                &raw mut kernel,
                &raw mut user,
            )
        };
        if read == 0 {
            return std::time::Duration::ZERO;
        }
        // In hundreds of nanoseconds.
        std::time::Duration::from_nanos(user.saturating_mul(100))
    }

    /// Whether the process numbered `number` is in the job this program stands in.
    pub(crate) fn in_this_job(number: u32) -> Result<bool, String> {
        // Room for the list's two counts and 64 numbers.
        let mut list = [0_usize; 66];
        // SAFETY: no job names the job of this process; the list's size is the buffer's.
        let read = unsafe {
            QueryInformationJobObject(
                null_mut(),
                PROCESS_IDS,
                list.as_mut_ptr().cast(),
                u32::try_from(size_of_val(&list)).unwrap_or(0),
                null_mut(),
            )
        };
        if read == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        // The two counts are each four bytes, in the list's first word.
        let listed = list.first().map_or(0, |counts| counts >> 32);
        Ok(list
            .iter()
            .skip(1)
            .take(listed)
            .any(|&listed| listed == number as usize))
    }
}

/// Elsewhere no bounded child starts, so none of these is reached.
#[cfg(not(windows))]
mod windows {
    pub(crate) struct Event;

    impl Event {
        pub(crate) const fn made() -> Option<Self> {
            None
        }
    }

    pub(crate) const fn event_reached() -> bool {
        false
    }

    pub(crate) const fn process_reached(_number: u32) -> bool {
        false
    }

    pub(crate) fn in_this_job(_number: u32) -> Result<bool, String> {
        Err("unbuilt".to_owned())
    }

    pub(crate) fn squat(_name: &str) -> String {
        "unbuilt".to_owned()
    }

    /// Elsewhere the time since the program began, as no child is bounded in work there.
    pub(crate) fn worked() -> std::time::Duration {
        static BEGUN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        BEGUN.get_or_init(std::time::Instant::now).elapsed()
    }
}

/// A source that holds a named event for as long as it lives, and answers each pull with its
/// process's number.
struct Holds(Option<windows::Event>);

impl Source for Holds {
    fn pull(&mut self, _request: Vec<u8>) -> Option<Vec<u8>> {
        let made = u8::from(self.0.is_some());
        let mut answer = std::process::id().to_le_bytes().to_vec();
        answer.push(made);
        Some(answer)
    }
}

fn holds(_input: Vec<u8>) -> Box<dyn Source> {
    Box::new(Holds(windows::Event::made()))
}

/// Tries to open the event its neighbour holds and the neighbour's process, numbered by its input.
fn peeks(input: Vec<u8>) -> Vec<u8> {
    let first: Vec<u8> = input.into_iter().take(4).collect();
    let number = <[u8; 4]>::try_from(first).map_or(0, u32::from_le_bytes);
    format!(
        "event {}\nprocess {}\n",
        if windows::event_reached() {
            "reached"
        } else {
            "refused"
        },
        if windows::process_reached(number) {
            "reached"
        } else {
            "refused"
        },
    )
    .into_bytes()
}

/// Whether a child living beside another reaches neither the named object it holds nor its
/// process, and whether the program's job holds the child as well as the child's own job.
fn neighbours(bounds: Bounds) -> bool {
    let opened = Bounded::new("holds", bounds).open(&[]);
    let Ok(mut holding) = opened else {
        return said(
            "a child holding a named event",
            false,
            &format!("{opened:?}"),
        );
    };
    let answer = holding.pull(&[]);
    let Ok(Some(answer)) = answer else {
        return said(
            "a child holding a named event",
            false,
            &format!("{answer:?}"),
        );
    };
    let number = answer
        .get(..4)
        .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
        .map_or(0, u32::from_le_bytes);
    let mut held = said(
        "a child made its named event",
        answer.get(4) == Some(&1),
        &format!("{answer:?}"),
    );
    let nested = windows::in_this_job(number);
    held &= said(
        "the program's job holds its child too",
        nested == Ok(true),
        &format!("{nested:?} for {number}"),
    );
    let peeked = Bounded::new("peeks", bounds).run(&number.to_le_bytes());
    let text = peeked
        .as_deref()
        .map_or_default(String::from_utf8_lossy)
        .into_owned();
    held &= said(
        "a child reaches neither the named event nor the process of a child living beside it",
        text == "event refused\nprocess refused\n",
        &format!("{peeked:?} {text:?}"),
    );
    held
}

/// How many children the program holds at once, as `pamba-host` bounds them: one container each.
const SLOTS: usize = 2;

/// Whether, with a profile made for each of the program's containers, forgetting them answers, the
/// folder Windows keeps for each is gone, and a child started after it answers.
fn forgotten(bounds: Bounds) -> bool {
    let folders = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| "no LOCALAPPDATA".to_owned())
        .and_then(|data| {
            std::env::current_exe()
                .and_then(std::fs::canonicalize)
                .map(|program| {
                    (0..SLOTS)
                        .map(|slot| {
                            PathBuf::from(&data)
                                .join("Packages")
                                .join(container_name(&program, slot))
                        })
                        .collect::<Vec<_>>()
                })
                .map_err(|error| error.to_string())
        });
    let Ok(folders) = folders else {
        return said(
            "the program's containers' folders",
            false,
            &format!("{folders:?}"),
        );
    };
    let standing = |folders: &[PathBuf]| folders.iter().filter(|folder| folder.is_dir()).count();
    let mut held = said(
        "each of the program's containers has its folder",
        standing(&folders) == SLOTS,
        &format!("{folders:?}"),
    );
    let forgot = forget_profiles();
    held &= said(
        "the program's profiles are forgotten",
        forgot.is_ok(),
        &format!("{forgot:?}"),
    );
    held &= said(
        "no container of the program's keeps its folder",
        standing(&folders) == 0,
        &format!("{} of {SLOTS} stand", standing(&folders)),
    );
    let answered = Bounded::new("echo", bounds).run(b"abc");
    held &= said(
        "a child started after its profile was forgotten answers",
        answered.as_deref() == Ok(b"cba".as_slice()),
        &format!("{answered:?}"),
    );
    held
}

/// Whether this program forgets the profiles of a copy of itself at another path, as a remover
/// forgets a version's: the copy's first child makes its profile, this program forgets it, and the
/// copy's next child makes it again.
fn forgotten_by_another(folder: &std::path::Path) -> bool {
    let made = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())
        .and_then(|now| {
            let place = folder.join(format!("another-{}", now.as_nanos()));
            std::fs::create_dir_all(&place).map_err(|error| error.to_string())?;
            let copy = place.join("processes.exe");
            std::env::current_exe()
                .and_then(|me| std::fs::copy(me, &copy))
                .map_err(|error| error.to_string())?;
            let data =
                std::env::var_os("LOCALAPPDATA").ok_or_else(|| "no LOCALAPPDATA".to_owned())?;
            let named = std::fs::canonicalize(&copy).map_err(|error| error.to_string())?;
            Ok((
                copy,
                PathBuf::from(data)
                    .join("Packages")
                    .join(container_name(&named, 0)),
            ))
        });
    let Ok((copy, profile)) = made else {
        return said(
            "a copy of the program at another path",
            false,
            &format!("{made:?}"),
        );
    };
    let first = || {
        Command::new(&copy)
            .args(["first", "0"])
            .output()
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
            .map_err(|error| error.to_string())
    };
    let answered = first();
    let mut held = said(
        "a copy at another path makes its first child's profile",
        answered
            .as_ref()
            .is_ok_and(|line| line.starts_with("answered"))
            && profile.is_dir(),
        &format!("{answered:?} {}", profile.display()),
    );
    let forgot = forget_profiles_of(&copy);
    held &= said(
        "this program forgets the copy's profiles",
        forgot.is_ok() && !profile.is_dir(),
        &format!("{forgot:?} {}", profile.is_dir()),
    );
    let again = first();
    held &= said(
        "the copy's next child makes its profile again",
        again
            .as_ref()
            .is_ok_and(|line| line.starts_with("answered"))
            && profile.is_dir(),
        &format!("{again:?} {}", profile.is_dir()),
    );
    let cleared = forget_profiles_of(&copy);
    held & said(
        "the copy's profiles are left forgotten",
        cleared.is_ok(),
        &format!("{cleared:?}"),
    )
}

/// How many times two copies race to make one new profile.
const RACES: u32 = 3;

/// Whether two copies of the program at a path Windows has given no container yet, each starting
/// its first child at one instant, both have their child answer, each of [`RACES`] times.
fn together(folder: &std::path::Path) -> bool {
    let mut held = true;
    for race in 0..RACES {
        let answers = raced(folder, race);
        held &= said(
            &format!("two copies at a new path both start their first child ({race})"),
            answers
                .as_ref()
                .is_ok_and(|lines| lines.iter().all(|line| line.starts_with("answered"))),
            &format!("{answers:?}"),
        );
    }
    held
}

/// Copies the program to a folder of its own and runs two copies of it at once; what each said.
fn raced(folder: &std::path::Path, race: u32) -> Result<Vec<String>, String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?;
    let place = folder.join(format!("together-{}-{race}", now.as_nanos()));
    std::fs::create_dir_all(&place).map_err(|error| error.to_string())?;
    let copy = place.join("processes.exe");
    std::env::current_exe()
        .and_then(|me| std::fs::copy(me, &copy))
        .map_err(|error| error.to_string())?;
    // Late enough that both copies are running and waiting for it.
    let instant = (now + Duration::from_secs(2)).as_millis().to_string();
    let copies = [0, 1].map(|_| {
        Command::new(&copy)
            .args(["first", &instant])
            .stdout(std::process::Stdio::piped())
            .spawn()
    });
    let mut lines = Vec::new();
    for started in copies {
        let output = started
            .and_then(std::process::Child::wait_with_output)
            .map_err(|error| error.to_string())?;
        lines.push(String::from_utf8_lossy(&output.stdout).trim().to_owned());
    }
    Ok(lines)
}

/// One copy of a race: waits for the instant its argument names, in milliseconds since the epoch,
/// then starts its first child; says what came back and how long the start took.
fn first_child(instant: Option<std::ffi::OsString>) -> ExitCode {
    let Some(instant) = instant
        .and_then(|instant| instant.into_string().ok())
        .and_then(|instant| instant.parse::<u128>().ok())
    else {
        return ExitCode::from(2);
    };
    while SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .is_ok_and(|now| now.as_millis() < instant)
    {
        std::hint::spin_loop();
    }
    let Ok(bounds) = Bounds::new(MEMORY, WORK, WAIT) else {
        return ExitCode::from(2);
    };
    let begun = Instant::now();
    let answer = Bounded::new("echo", bounds).run(b"abc");
    let took = begun.elapsed();
    if answer.as_deref() == Ok(b"cba".as_slice()) {
        println!("answered after {took:?}");
        ExitCode::SUCCESS
    } else {
        println!("{answer:?} after {took:?}");
        ExitCode::FAILURE
    }
}

/// Whether a copy of the program starts its first child while a copy of it at Low integrity holds
/// every lock name it can reach: a program of Low integrity in her session, such as a browser's
/// sandboxed page, must not refuse her pictures.
fn squatted(folder: &std::path::Path) -> bool {
    let answer = squatted_start(folder);
    said(
        "a first child starts while a Low process holds every lock it can",
        answer
            .as_ref()
            .is_ok_and(|(_, started)| started.starts_with("answered")),
        &format!("{answer:?}"),
    )
}

/// Copies the program to a folder of its own, and again beside it labelled Low, so that the second
/// copy starts at Low integrity; starts the second squatting the first copy's container, then the
/// first copy's first child once it has squatted. What the squatter and the start said.
fn squatted_start(folder: &std::path::Path) -> Result<(String, String), String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?;
    let place = folder.join(format!("squat-{}", now.as_nanos()));
    std::fs::create_dir_all(&place).map_err(|error| error.to_string())?;
    let copy = place.join("processes.exe");
    std::env::current_exe()
        .and_then(|me| std::fs::copy(me, &copy))
        .map_err(|error| error.to_string())?;
    let low = place.join("low");
    std::fs::create_dir_all(&low).map_err(|error| error.to_string())?;
    let squatting = low.join("processes.exe");
    std::fs::copy(&copy, &squatting).map_err(|error| error.to_string())?;
    let name = std::fs::canonicalize(&copy)
        .map(|program| container_name(&program, 0))
        .map_err(|error| error.to_string())?;
    let labelled = Command::new("icacls")
        .arg(&squatting)
        .args(["/setintegritylevel", "low"])
        .output()
        .map_err(|error| error.to_string())?;
    if !labelled.status.success() {
        return Err(format!("icacls said {}", labelled.status));
    }
    let mut squatter = Command::new(&squatting)
        .args(["squat", &name])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let mut line = Vec::new();
    if let Some(out) = squatter.stdout.as_mut() {
        let mut byte = [0_u8];
        while out.read(&mut byte).is_ok_and(|read| read == 1) && byte != *b"\n" {
            line.extend_from_slice(&byte);
        }
    }
    let holding = String::from_utf8_lossy(&line).trim().to_owned();
    let instant = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_millis()
        .to_string();
    let started = Command::new(&copy)
        .args(["first", &instant])
        .output()
        .map_err(|error| error.to_string());
    let _ = squatter.kill();
    let _ = squatter.wait();
    let started = started?;
    Ok((
        holding,
        String::from_utf8_lossy(&started.stdout).trim().to_owned(),
    ))
}

/// The squatter: holds every lock name the container its argument names could be guarded by, says
/// what it got on one line, and holds it until it is ended.
fn squat(name: Option<std::ffi::OsString>) -> ExitCode {
    let Some(name) = name.and_then(|name| name.into_string().ok()) else {
        return ExitCode::from(2);
    };
    println!("{}", windows::squat(&name));
    std::thread::sleep(Duration::from_secs(60));
    ExitCode::SUCCESS
}

/// The name of the container of `program`'s `slot`, as `pamba-host` forms it: FNV-1a 64 over the
/// path's UTF-16 units.
fn container_name(program: &std::path::Path, slot: usize) -> String {
    #[cfg(windows)]
    let units: Vec<u16> =
        std::os::windows::ffi::OsStrExt::encode_wide(program.as_os_str()).collect();
    #[cfg(not(windows))]
    let units: Vec<u16> = program.to_string_lossy().encode_utf16().collect();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in units.iter().flat_map(|unit| unit.to_le_bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("Pamba.Bounded.{hash:016x}.{slot}")
}

/// The start outside: waits for the program that started it, then writes what it saw.
fn outside(folder: Option<PathBuf>) -> ExitCode {
    let Some(folder) = folder else {
        return ExitCode::from(2);
    };
    let ended = starter().is_some_and(|starter| starter.ended(Duration::from_secs(30)));
    let line = if ended {
        "outlived the program"
    } else {
        "the program did not end"
    };
    match std::fs::write(folder.join("outside.txt"), line) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

fn said(claim: &str, held: bool, answer: &str) -> bool {
    println!("{} {claim}: {answer}", if held { "held" } else { "NOT" });
    held
}
