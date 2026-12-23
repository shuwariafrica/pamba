//! The program's processes on Windows: jobs, an app container for the bounded child, and starts.
//!
//! Each declaration below cites the line of Microsoft's `windows-sys` it was read from: at the
//! commit of `windows-rs` that `Cargo.lock` names, `crates/libs/sys/src/Windows/Win32/`.

#![allow(
    unsafe_code,
    reason = "Windows offers jobs, app containers and process starts through its C interface alone, and nothing safe beneath this crate offers them"
)]

use std::ffi::{OsStr, OsString, c_void};
use std::fmt;
use std::fs::File;
use std::io::{self, Write as _};
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, IntoRawHandle as _, OwnedHandle};
use std::path::Path;
use std::ptr::{self, null, null_mut};
use std::sync::OnceLock;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::{
    Bounds, End, Ending, Exchange, ForgetStep, Frame, JobStep, StartStep, Stop, Unanswered,
    Unforgotten, Unjoined, Unstarted, Waits, quoted, read_answer, verdict, waits_on_argument,
};

type Handle = *mut c_void;

/// `winnt/mod.rs:6062`.
const LIMIT_ACTIVE_PROCESS: u32 = 8;
/// `winnt/mod.rs:6079`.
const LIMIT_PROCESS_TIME: u32 = 2;
/// `winnt/mod.rs:6072`.
const LIMIT_JOB_TIME: u32 = 4;
/// `winnt/mod.rs:6078`.
const LIMIT_PROCESS_MEMORY: u32 = 256;
/// `winnt/mod.rs:6066`.
const LIMIT_DIE_ON_UNHANDLED_EXCEPTION: u32 = 1024;
/// `winnt/mod.rs:6064`.
const LIMIT_BREAKAWAY_OK: u32 = 2048;
/// `winnt/mod.rs:6074`.
const LIMIT_KILL_ON_JOB_CLOSE: u32 = 8192;
/// Every `JOB_OBJECT_UILIMIT_*`, `winnt/mod.rs:6119-6129`: handles of others' windows (1), the
/// clipboard read (2) and written (4), system parameters (8), display settings (16), global atoms
/// (32), desktops (64), leaving Windows (128), the input method (256) and input sent to others'
/// windows (512).
const UI_LIMITS: u32 = 1 | 2 | 4 | 8 | 16 | 32 | 64 | 128 | 256 | 512;
/// `JOB_OBJECT_MSG_END_OF_PROCESS_TIME`, `winnt/mod.rs:6090`.
const SAID_OUT_OF_WORK: u32 = 2;
/// `JOB_OBJECT_MSG_EXIT_PROCESS`, `winnt/mod.rs:6091`.
const SAID_EXITED: u32 = 7;
/// `JOB_OBJECT_MSG_ABNORMAL_EXIT_PROCESS`, `winnt/mod.rs:6086`.
const SAID_EXITED_ABNORMALLY: u32 = 8;
/// `JOB_OBJECT_MSG_PROCESS_MEMORY_LIMIT`, `winnt/mod.rs:6098`.
const SAID_OVERRAN: u32 = 9;
/// `STATUS_QUOTA_EXCEEDED`, `ntstatus/mod.rs:2114`: the code Windows ends a job's processes with
/// when the job's work has passed, as the look machine showed. Microsoft's page for the limit names
/// `ERROR_NOT_ENOUGH_QUOTA` (`winerror/mod.rs:3302`), the same failure's Win32 code.
const QUOTA_EXCEEDED: u32 = 0xC000_0044;
/// The answer of `CreateAppContainerProfile` where the profile stands.
const PROFILE_STANDS: i32 = hresult(ERROR_ALREADY_EXISTS);
/// `JobObjectBasicUIRestrictions`, `winnt/mod.rs:6145`.
const UI_INFORMATION: i32 = 4;
/// `JobObjectAssociateCompletionPortInformation`, `winnt/mod.rs:6140`.
const PORT_INFORMATION: i32 = 7;
/// `JobObjectExtendedLimitInformation`, `winnt/mod.rs:6152`.
const LIMIT_INFORMATION: i32 = 9;
/// `winbase/mod.rs:1414`.
const CREATE_SUSPENDED: u32 = 4;
/// `winbase/mod.rs:1415`.
const CREATE_UNICODE_ENVIRONMENT: u32 = 1024;
/// `winbase/mod.rs:1400`.
const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
/// `winbase/mod.rs:1408`.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// `winbase/mod.rs:1503`.
const EXTENDED_STARTUPINFO_PRESENT: u32 = 0x0008_0000;
/// `winbase/mod.rs:2787`.
const STARTF_USESTDHANDLES: u32 = 256;
/// `winbase/mod.rs:2583`.
const ATTRIBUTE_HANDLE_LIST: usize = 0x0002_0002;
/// `winbase/mod.rs:2597`.
const ATTRIBUTE_SECURITY_CAPABILITIES: usize = 0x0002_0009;
/// `winbase/mod.rs:1963`.
const HANDLE_FLAG_INHERIT: u32 = 1;
/// `winnt/mod.rs:12243`.
const SYNCHRONIZE: u32 = 0x0010_0000;
/// `winnt/mod.rs:9600`.
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
/// `winnt/mod.rs:13087`.
const TOKEN_QUERY: u32 = 8;
/// `TokenIsAppContainer`, `winnt/mod.rs:13406`.
const IS_APP_CONTAINER: i32 = 29;
/// `TokenUser`, `winnt/mod.rs:13438`.
const TOKEN_USER: i32 = 1;
/// `winerror/mod.rs:930`.
const ERROR_ALREADY_EXISTS: u32 = 183;
/// `SDDL_REVISION_1`, `sddl/mod.rs:163`.
const SDDL_REVISION: u32 = 1;
/// The SID of the Medium integrity label, S-1-16-8192, as Windows lays a SID out: revision 1, one
/// sub-authority, the mandatory label authority 16, then 0x2000 little-endian.
const MEDIUM_LABEL: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 16, 0x00, 0x20, 0, 0];
/// The name of the boundary and the alias of the namespace the profile locks live in.
const LOCK_BOUNDARY: &str = "Pamba.Bounded";
const LOCK_SPACE: &str = "PambaBounded";
/// A lock labelled Medium with no read, write or execute up: a process of Low integrity that opens
/// the namespace still cannot open the lock, so cannot take it and hold it.
const LOCK_DESCRIPTOR: &str = "S:(ML;;NWNRNX;;;ME)";
/// How many times a making tries to make or open the namespace: it ends with its last holder, so
/// one found standing may be gone before it opens.
const SPACE_TRIES: u32 = 3;
/// `winbase/mod.rs:2939`.
const WAIT_OBJECT_0: u32 = 0;
/// `winbase/mod.rs:2934`: the wait's mutex was let go by a thread that ended holding it.
const WAIT_ABANDONED: u32 = 0x80;
/// `winerror/mod.rs:7399`.
const WAIT_TIMEOUT: u32 = 258;
/// How long a program waits for another making its profile: the making and the taking-out of its
/// grants end in well under this, so a wait that runs out is a hold no making explains.
const MAKING_WAIT: u32 = 10_000;
/// `winbase/mod.rs:2008`.
const INFINITE: u32 = u32::MAX;
/// `SE_FILE_OBJECT`, `accctrl/mod.rs:419`.
const FILE_OBJECT: i32 = 1;
/// `DACL_SECURITY_INFORMATION`, `winnt/mod.rs:1468`.
const DACL: u32 = 4;
/// `GRANT_ACCESS`, `accctrl/mod.rs:258`.
const GRANT: i32 = 1;
/// `NO_INHERITANCE`, `accctrl/mod.rs:283`: the grant reaches the file it is set on alone.
const NOT_INHERITED: u32 = 0;
/// `TRUSTEE_IS_SID`, `accctrl/mod.rs:486`.
const TRUSTEE_IS_SID: i32 = 0;
/// `GENERIC_READ`, `winnt/mod.rs:2570`, and `GENERIC_EXECUTE`, `winnt/mod.rs:2560`.
const READ_AND_RUN: u32 = 0x8000_0000 | 0x2000_0000;
/// `REVOKE_ACCESS`, `accctrl/mod.rs:413`: every entry naming the trustee is taken out.
const REVOKE: i32 = 4;
/// `SE_REGISTRY_KEY`, `accctrl/mod.rs:425`.
const REGISTRY_KEY: i32 = 4;
/// Where Windows keeps each app container's key, by the container's name, as the security calls
/// name it.
const STORAGE_KEYS: &str = r"CURRENT_USER\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppContainer\Storage\";

/// How long the reading and writing of a child's pipes may go on after the child has ended: a pipe
/// another process holds open never ends otherwise.
const GRACE: Duration = Duration::from_secs(2);

/// How long the job's port is listened to for the child's exit once its process has ended of
/// itself. Where the job was ended, by the program or by its work passing, Windows tells no exit,
/// and the port gives only what it holds.
const HEARD: Duration = Duration::from_secs(2);

/// `winnt/mod.rs:5670`.
#[repr(C)]
#[derive(Default)]
struct BasicLimits {
    per_process_user_time: i64,
    per_job_user_time: i64,
    flags: u32,
    minimum_working_set: usize,
    maximum_working_set: usize,
    active_processes: u32,
    affinity: usize,
    priority_class: u32,
    scheduling_class: u32,
}

/// `winnt/mod.rs:5750`, with `IoInfo` (`winnt/mod.rs:5521`) as its six counts.
#[repr(C)]
#[derive(Default)]
struct ExtendedLimits {
    basic: BasicLimits,
    io: [u64; 6],
    process_memory: usize,
    job_memory: usize,
    peak_process_memory: usize,
    peak_job_memory: usize,
}

/// `winnt/mod.rs:5704`.
#[repr(C)]
struct UiLimits {
    class: u32,
}

/// `winnt/mod.rs:5631`.
#[repr(C)]
struct CompletionPort {
    key: *mut c_void,
    port: Handle,
}

/// `processthreadsapi/mod.rs:344`.
#[repr(C)]
struct StartupInfo {
    size: u32,
    reserved: *mut u16,
    desktop: *mut u16,
    title: *mut u16,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    columns: u32,
    rows: u32,
    fill: u32,
    flags: u32,
    show: u16,
    reserved_size: u16,
    reserved_bytes: *mut u8,
    input: Handle,
    output: Handle,
    error: Handle,
}

/// `SECURITY_ATTRIBUTES`, `minwinbase/mod.rs:430`.
#[repr(C)]
struct SecurityAttributes {
    length: u32,
    descriptor: *mut c_void,
    inherit: i32,
}

/// `winbase/mod.rs:2800`.
#[repr(C)]
struct StartupInfoEx {
    info: StartupInfo,
    attributes: *mut c_void,
}

/// `processthreadsapi/mod.rs:246`.
#[repr(C)]
struct ProcessInformation {
    process: Handle,
    thread: Handle,
    process_id: u32,
    thread_id: u32,
}

/// `winnt/mod.rs:11092`.
#[repr(C)]
struct SecurityCapabilities {
    container: *mut c_void,
    capabilities: *mut c_void,
    capability_count: u32,
    reserved: u32,
}

/// `_TRUSTEE_W`, `accctrl/mod.rs`, read beside `_EXPLICIT_ACCESS_W`.
#[repr(C)]
struct Trustee {
    multiple: *mut Trustee,
    multiple_operation: i32,
    form: i32,
    kind: i32,
    name: *mut c_void,
}

/// `_EXPLICIT_ACCESS_W`, `accctrl/mod.rs`.
#[repr(C)]
struct ExplicitAccess {
    permissions: u32,
    mode: i32,
    inheritance: u32,
    trustee: Trustee,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    /// `jobapi2/mod.rs:4`.
    fn CreateJobObjectW(attributes: *const c_void, name: *const u16) -> Handle;
    /// `jobapi2/mod.rs:13`.
    fn SetInformationJobObject(
        job: Handle,
        class: i32,
        information: *const c_void,
        size: u32,
    ) -> i32;
    /// `jobapi2/mod.rs:2`.
    fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
    /// `jobapi2/mod.rs:17`.
    fn TerminateJobObject(job: Handle, code: u32) -> i32;
    /// `ioapiset/mod.rs:8`.
    fn CreateIoCompletionPort(file: Handle, existing: Handle, key: usize, threads: u32) -> Handle;
    /// `ioapiset/mod.rs:16`.
    fn GetQueuedCompletionStatus(
        port: Handle,
        message: *mut u32,
        key: *mut usize,
        overlapped: *mut *mut c_void,
        milliseconds: u32,
    ) -> i32;
    /// `ioapiset/mod.rs:6`.
    fn CancelSynchronousIo(thread: Handle) -> i32;
    /// `processthreadsapi/mod.rs:8`.
    fn CreateProcessW(
        program: *const u16,
        line: *mut u16,
        process_attributes: *const c_void,
        thread_attributes: *const c_void,
        inherit: i32,
        flags: u32,
        environment: *const c_void,
        folder: *const u16,
        startup: *const StartupInfoEx,
        information: *mut ProcessInformation,
    ) -> i32;
    /// `processthreadsapi/mod.rs:96`.
    fn InitializeProcThreadAttributeList(
        list: *mut c_void,
        count: u32,
        flags: u32,
        size: *mut usize,
    ) -> i32;
    /// `processthreadsapi/mod.rs:183`.
    fn UpdateProcThreadAttribute(
        list: *mut c_void,
        flags: u32,
        attribute: usize,
        value: *const c_void,
        size: usize,
        previous: *mut c_void,
        returned: *mut usize,
    ) -> i32;
    /// `processthreadsapi/mod.rs:15`.
    fn DeleteProcThreadAttributeList(list: *mut c_void);
    /// `processthreadsapi/mod.rs:120`.
    fn ResumeThread(thread: Handle) -> u32;
    /// `processthreadsapi/mod.rs:169`.
    fn TerminateProcess(process: Handle, code: u32) -> i32;
    /// `processthreadsapi/mod.rs:24`.
    fn GetCurrentProcess() -> Handle;
    /// `processthreadsapi/mod.rs:38`.
    fn GetExitCodeProcess(process: Handle, code: *mut u32) -> i32;
    /// `processthreadsapi/mod.rs:52`.
    fn GetProcessId(process: Handle) -> u32;
    /// `processthreadsapi/mod.rs:104`.
    fn OpenProcessToken(process: Handle, access: u32, token: *mut Handle) -> i32;
    /// `synchapi/mod.rs:108`.
    fn WaitForSingleObject(handle: Handle, milliseconds: u32) -> u32;
    /// `synchapi/mod.rs:22`.
    fn CreateMutexW(attributes: *const c_void, owned: i32, name: *const u16) -> Handle;
    /// `synchapi/mod.rs:72`.
    fn ReleaseMutex(mutex: Handle) -> i32;
    /// `namespaceapi/mod.rs:6`.
    fn CreateBoundaryDescriptorW(name: *const u16, flags: u32) -> Handle;
    /// `namespaceapi/mod.rs:2`.
    fn AddSIDToBoundaryDescriptor(boundary: *mut Handle, sid: *const c_void) -> i32;
    /// `winbase/mod.rs:18`.
    fn AddIntegrityLabelToBoundaryDescriptor(boundary: *mut Handle, label: *const c_void) -> i32;
    /// `namespaceapi/mod.rs:10`.
    fn DeleteBoundaryDescriptor(boundary: Handle);
    /// `namespaceapi/mod.rs:8`.
    fn CreatePrivateNamespaceW(
        attributes: *const SecurityAttributes,
        boundary: *const c_void,
        alias: *const u16,
    ) -> Handle;
    /// `namespaceapi/mod.rs:12`.
    fn OpenPrivateNamespaceW(boundary: *const c_void, alias: *const u16) -> Handle;
    /// `namespaceapi/mod.rs:4`.
    fn ClosePrivateNamespace(space: Handle, flags: u32) -> u8;
    /// `namedpipeapi/mod.rs:8`.
    fn CreatePipe(
        read: *mut Handle,
        write: *mut Handle,
        attributes: *const c_void,
        size: u32,
    ) -> i32;
    /// `handleapi/mod.rs:10`.
    fn SetHandleInformation(handle: Handle, mask: u32, flags: u32) -> i32;
    /// `handleapi/mod.rs:6`.
    fn DuplicateHandle(
        source_process: Handle,
        source: Handle,
        target_process: Handle,
        target: *mut Handle,
        access: u32,
        inherit: i32,
        options: u32,
    ) -> i32;
    /// `winbase/mod.rs:569`.
    fn LocalFree(memory: *mut c_void) -> *mut c_void;
    /// `libloaderapi/mod.rs:51`.
    fn LoadLibraryExW(name: *const u16, file: Handle, flags: u32) -> *mut c_void;
    /// `libloaderapi/mod.rs:45`.
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> Option<unsafe extern "system" fn()>;
    /// `libloaderapi/mod.rs:27`.
    fn FreeLibrary(module: *mut c_void) -> i32;
}

#[link(name = "userenv")]
unsafe extern "system" {
    /// `userenv/mod.rs:11`.
    fn DeriveAppContainerSidFromAppContainerName(name: *const u16, sid: *mut *mut c_void) -> i32;
    /// `userenv/mod.rs:2`.
    fn CreateAppContainerProfile(
        name: *const u16,
        display: *const u16,
        description: *const u16,
        capabilities: *const c_void,
        count: u32,
        sid: *mut *mut c_void,
    ) -> i32;
    /// `userenv/mod.rs:7`.
    fn DeleteAppContainerProfile(name: *const u16) -> i32;
    /// `userenv/mod.rs:32`.
    fn GetAppContainerFolderPath(sid: *const u16, path: *mut *mut u16) -> i32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    /// `securitybaseapi/mod.rs:94`.
    fn FreeSid(sid: *mut c_void) -> *mut c_void;
    /// `sddl/mod.rs:8`.
    fn ConvertSidToStringSidW(sid: *mut c_void, text: *mut *mut u16) -> i32;
    /// `sddl/mod.rs:12`.
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        text: *const u16,
        revision: u32,
        descriptor: *mut *mut c_void,
        size: *mut u32,
    ) -> i32;
    /// `securitybaseapi/mod.rs:134`.
    fn GetTokenInformation(
        token: Handle,
        class: i32,
        information: *mut c_void,
        size: u32,
        returned: *mut u32,
    ) -> i32;
    /// `aclapi/mod.rs:62`.
    fn GetNamedSecurityInfoW(
        name: *const u16,
        kind: i32,
        information: u32,
        owner: *mut *mut c_void,
        group: *mut *mut c_void,
        dacl: *mut *mut c_void,
        sacl: *mut *mut c_void,
        descriptor: *mut *mut c_void,
    ) -> u32;
    /// `aclapi/mod.rs:84`.
    fn SetEntriesInAclW(
        count: u32,
        entries: *const ExplicitAccess,
        old: *const c_void,
        new: *mut *mut c_void,
    ) -> u32;
    /// `aclapi/mod.rs:88`.
    fn SetNamedSecurityInfoW(
        name: *const u16,
        kind: i32,
        information: u32,
        owner: *const c_void,
        group: *const c_void,
        dacl: *const c_void,
        sacl: *const c_void,
    ) -> u32;
}

/// Windows' mapping of a Win32 error to an `HRESULT`: failure, `FACILITY_WIN32`.
const fn hresult(code: u32) -> i32 {
    if code == 0 {
        0
    } else {
        (0x8007_0000 | (code & 0xFFFF)).cast_signed()
    }
}

/// Windows' code for the failure the calling thread last met, as an `HRESULT`.
fn last_code() -> i32 {
    io_code(&io::Error::last_os_error())
}

/// `error`'s code as an `HRESULT`, where Windows gave one.
fn io_code(error: &io::Error) -> i32 {
    error
        .raw_os_error()
        .map_or(-1, |code| hresult(code.cast_unsigned()))
}

/// `text` as Windows takes it: UTF-16, ending in a nul.
fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(std::iter::once(0)).collect()
}

/// Owns a handle Windows just answered, where it answered one.
fn owned(handle: Handle) -> Result<OwnedHandle, i32> {
    if handle.is_null() {
        return Err(last_code());
    }
    // SAFETY: Windows' own handle, just made, owned here alone.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

/// Whether a call answering a `BOOL` succeeded, else Windows' code.
fn done(answer: i32) -> Result<(), i32> {
    if answer == 0 {
        Err(last_code())
    } else {
        Ok(())
    }
}

/// Sets one of `job`'s information classes to `value`.
fn set<T>(job: &OwnedHandle, class: i32, value: &T) -> Result<(), i32> {
    // SAFETY: the size is the size of the structure the pointer names, live for the call.
    done(unsafe {
        SetInformationJobObject(
            job.as_raw_handle(),
            class,
            ptr::from_ref(value).cast(),
            u32::try_from(size_of::<T>()).unwrap_or(0),
        )
    })
}

/// A job of no name, which no other process can open, with `limits` set on it.
fn job(limits: &ExtendedLimits) -> Result<OwnedHandle, (bool, i32)> {
    // SAFETY: no attributes and no name.
    let job = owned(unsafe { CreateJobObjectW(null(), null()) }).map_err(|code| (false, code))?;
    set(&job, LIMIT_INFORMATION, limits).map_err(|code| (true, code))?;
    Ok(job)
}

pub(super) fn end_with_this_one() -> Result<(), Unjoined> {
    let limits = ExtendedLimits {
        basic: BasicLimits {
            flags: LIMIT_KILL_ON_JOB_CLOSE | LIMIT_BREAKAWAY_OK,
            ..BasicLimits::default()
        },
        ..ExtendedLimits::default()
    };
    let job = job(&limits).map_err(|(made, code)| Unjoined {
        step: if made {
            JobStep::Limited
        } else {
            JobStep::Made
        },
        code,
    })?;
    // SAFETY: the job's handle is open; the process's own handle is a pseudo handle.
    done(unsafe { AssignProcessToJobObject(job.as_raw_handle(), GetCurrentProcess()) }).map_err(
        |code| Unjoined {
            step: JobStep::Joined,
            code,
        },
    )?;
    // The job's one handle is held for the process's life: it closes as the process ends, and the
    // job's processes end with it.
    let _ = job.into_raw_handle();
    Ok(())
}

/// The name of the app container a child in this program's `slot` runs in, from its executable's
/// full path: one container to each slot of one program, so that its grants reach no other
/// program's children, and no child reaches what a child living beside it holds.
fn container_name(program: &Path, slot: usize) -> String {
    // FNV-1a over the path's UTF-16 units: stable from run to run, as the container's grants must be.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for unit in program.as_os_str().encode_wide() {
        for byte in unit.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    format!("Pamba.Bounded.{hash:016x}.{slot}")
}

/// The SID of this program's app container, whose profile is made where it does not stand already,
/// since Windows refuses to start a process in a container with no profile, and whose grants on its
/// own storage are taken out; freed on drop.
struct Container(*mut c_void);

impl Container {
    fn sid(program: &Path, slot: usize) -> Result<Self, i32> {
        let name = container_name(program, slot);
        let _making = Making::taken(&name)?;
        let name = wide(OsStr::new(&name));
        let mut sid = null_mut();
        // SAFETY: the name is nul-ended and lives for the call, which reads no capabilities where
        // their count is 0; the SID is written by the call.
        let made = unsafe {
            CreateAppContainerProfile(
                name.as_ptr(),
                name.as_ptr(),
                name.as_ptr(),
                null(),
                0,
                &raw mut sid,
            )
        };
        if made < 0 {
            if made != PROFILE_STANDS {
                return Err(made);
            }
            // SAFETY: the name is nul-ended and lives for the call; the SID is written by the call.
            let derived =
                unsafe { DeriveAppContainerSidFromAppContainerName(name.as_ptr(), &raw mut sid) };
            if derived < 0 {
                return Err(derived);
            }
        }
        let container = Self(sid);
        container.storage_revoked(&name, slot, made >= 0)?;
        Ok(container)
    }

    /// Takes out the grants Windows gives the container of `slot` on its own folder and key, once
    /// for the process where Windows takes it and again wherever the profile was just `made`, as a
    /// profile deleted while the program runs is made again with Windows' grants: so that nothing
    /// inside either is the container's, where a child could leave something for a later child.
    /// An entry denying the container leaves it writing both.
    fn storage_revoked(&self, name: &[u16], slot: usize, made: bool) -> Result<(), i32> {
        static REVOKED: [OnceLock<()>; super::MOST_CHILDREN] =
            [const { OnceLock::new() }; super::MOST_CHILDREN];
        let revoked = REVOKED.get(slot);
        if !made && revoked.is_some_and(|revoked| revoked.get().is_some()) {
            return Ok(());
        }
        let folder = container_folder(&self.text()?)?;
        entry(self, &folder, FILE_OBJECT, 0, REVOKE, NOT_INHERITED)?;
        let mut key = wide(OsStr::new(STORAGE_KEYS));
        key.pop();
        key.extend_from_slice(name);
        entry(self, &key, REGISTRY_KEY, 0, REVOKE, NOT_INHERITED)?;
        if let Some(revoked) = revoked {
            let _ = revoked.set(());
        }
        Ok(())
    }

    /// The SID in its string form, nul-ended.
    fn text(&self) -> Result<Vec<u16>, i32> {
        let mut text: *mut u16 = null_mut();
        // SAFETY: the SID is live; the call writes a string it allocated, freed below.
        if unsafe { ConvertSidToStringSidW(self.0, &raw mut text) } == 0 {
            return Err(last_code());
        }
        // SAFETY: Windows answered a nul-ended string, live until freed below.
        let owned = unsafe { nul_ended(text) };
        // SAFETY: allocated by the call above for this string alone, and freed once.
        let _ = unsafe { LocalFree(text.cast()) };
        Ok(owned)
    }
}

fn unnamed(error: &io::Error) -> Unforgotten {
    Unforgotten {
        step: ForgetStep::Named,
        code: io_code(error),
    }
}

/// The names of the containers of the program at `program`, one to each slot, from its full path as
/// its starts name them.
fn profile_names(program: &Path) -> Result<Vec<String>, Unforgotten> {
    let program = std::fs::canonicalize(program).map_err(|error| unnamed(&error))?;
    Ok((0..super::MOST_CHILDREN)
        .map(|slot| container_name(&program, slot))
        .collect())
}

pub(super) fn forget_profiles_of(program: &Path) -> Result<(), Unforgotten> {
    let names = profile_names(program)?;
    super::each_forgotten(|slot| names.get(slot).map_or(Ok(()), |name| forget(name)))
}

pub(super) fn forget_profiles() -> Result<(), Unforgotten> {
    forget_profiles_of(&std::env::current_exe().map_err(|error| unnamed(&error))?)
}

/// Deletes the profile of the container `name`, under the lock it is made under, so that no making
/// is cut through.
fn forget(name: &str) -> Result<(), Unforgotten> {
    let _making = Making::taken(name).map_err(|code| Unforgotten {
        step: ForgetStep::Locked,
        code,
    })?;
    let name = wide(OsStr::new(name));
    // SAFETY: the name is nul-ended and lives for the call.
    let deleted = unsafe { DeleteAppContainerProfile(name.as_ptr()) };
    if deleted < 0 {
        return Err(Unforgotten {
            step: ForgetStep::Deleted,
            code: deleted,
        });
    }
    Ok(())
}

/// One making of a container's profile at a time, across every thread and process of the user's
/// session: two makings at once have Windows answer the second with `ERROR_BAD_ENVIRONMENT`, not
/// `ERROR_ALREADY_EXISTS`, and refuse its start. Let go on drop, on the thread that took it.
struct Making {
    mutex: OwnedHandle,
    // Dropped after the mutex, which lives in it.
    _space: Space,
    on_this_thread: std::marker::PhantomData<*const ()>,
}

impl Making {
    /// Waits for the lock named for the container `name`. One a thread ended holding is taken as it
    /// stands, since a profile half made is made again or found by the next making. A lock that
    /// cannot be made or opened, or is not let go within the wait, refuses the start.
    ///
    /// The lock lives in a namespace private to the user's processes of Medium integrity or more:
    /// in the session's own namespace, a process of Low integrity in her session can make an object
    /// of the lock's name first and refuse every confined start.
    fn taken(name: &str) -> Result<Self, i32> {
        let space = Space::joined()?;
        let mut descriptor = null_mut();
        let text = wide(OsStr::new(LOCK_DESCRIPTOR));
        // SAFETY: the text is nul-ended and lives for the call, which writes a descriptor it
        // allocated, freed below.
        done(unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                SDDL_REVISION,
                &raw mut descriptor,
                null_mut(),
            )
        })?;
        let attributes = SecurityAttributes {
            length: u32::try_from(size_of::<SecurityAttributes>()).unwrap_or(0),
            descriptor,
            inherit: 0,
        };
        let named = wide(OsStr::new(&format!("{LOCK_SPACE}\\{name}.Profile")));
        // SAFETY: the attributes and the descriptor they name live for the call; the name is
        // nul-ended and lives for the call.
        let made = unsafe { CreateMutexW((&raw const attributes).cast(), 0, named.as_ptr()) };
        let made = owned(made);
        // SAFETY: allocated by the conversion above for this descriptor alone, and freed once.
        let _ = unsafe { LocalFree(descriptor) };
        let mutex = made?;
        // SAFETY: the handle is open.
        match unsafe { WaitForSingleObject(mutex.as_raw_handle(), MAKING_WAIT) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Self {
                mutex,
                _space: space,
                on_this_thread: std::marker::PhantomData,
            }),
            WAIT_TIMEOUT => Err(hresult(WAIT_TIMEOUT)),
            _ => Err(last_code()),
        }
    }
}

impl Drop for Making {
    fn drop(&mut self) {
        // SAFETY: the mutex was taken by this thread, which the value cannot leave, and is let go
        // once.
        let _ = unsafe { ReleaseMutex(self.mutex.as_raw_handle()) };
    }
}

/// The namespace the profile locks live in, bounded by the user's SID and the Medium integrity
/// label, so that only her processes of Medium integrity or more make it or make an object in it.
/// It stands while any process holds it; closed and its boundary freed on drop.
struct Space {
    space: Handle,
    boundary: Handle,
}

impl Space {
    fn joined() -> Result<Self, i32> {
        let user = user_sid()?;
        let name = wide(OsStr::new(LOCK_BOUNDARY));
        // SAFETY: the name is nul-ended and lives for the call.
        let boundary = unsafe { CreateBoundaryDescriptorW(name.as_ptr(), 0) };
        if boundary.is_null() {
            return Err(last_code());
        }
        let mut space = Self {
            space: null_mut(),
            boundary,
        };
        // SAFETY: the boundary is live and may be moved by the call, which writes it back; the SID
        // lives in `user` for the call.
        done(unsafe { AddSIDToBoundaryDescriptor(&raw mut space.boundary, user.as_ptr().cast()) })?;
        // SAFETY: as above; the label's SID is a constant.
        done(unsafe {
            AddIntegrityLabelToBoundaryDescriptor(
                &raw mut space.boundary,
                MEDIUM_LABEL.as_ptr().cast(),
            )
        })?;
        let alias = wide(OsStr::new(LOCK_SPACE));
        let mut code = 0;
        for _ in 0..SPACE_TRIES {
            // SAFETY: no attributes; the boundary is live; the alias is nul-ended and lives for
            // the call.
            space.space =
                unsafe { CreatePrivateNamespaceW(null(), space.boundary, alias.as_ptr()) };
            if !space.space.is_null() {
                return Ok(space);
            }
            code = last_code();
            if code != hresult(ERROR_ALREADY_EXISTS) {
                return Err(code);
            }
            // SAFETY: the boundary is live; the alias is nul-ended and lives for the call.
            space.space = unsafe { OpenPrivateNamespaceW(space.boundary, alias.as_ptr()) };
            if !space.space.is_null() {
                return Ok(space);
            }
            code = last_code();
        }
        Err(code)
    }
}

impl Drop for Space {
    fn drop(&mut self) {
        if !self.space.is_null() {
            // SAFETY: made or opened for this value alone, and closed once; without the flag to
            // destroy it, so that it stands for the processes still holding it.
            let _ = unsafe { ClosePrivateNamespace(self.space, 0) };
        }
        // SAFETY: made for this value alone, and freed once.
        unsafe { DeleteBoundaryDescriptor(self.boundary) };
    }
}

/// The SID of the user this process runs as, laid out as Windows lays a SID out.
fn user_sid() -> Result<Vec<u8>, i32> {
    let mut token = null_mut();
    // SAFETY: the process's own pseudo handle; the out-pointer is live for the call.
    done(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) })?;
    let token = owned(token)?;
    // `TOKEN_USER` and the SID it points to: a SID is at most 68 bytes.
    let mut read = [0_usize; 16];
    let mut returned = 0_u32;
    // SAFETY: the token is open; the buffer's size is given, and the call writes no more.
    done(unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TOKEN_USER,
            read.as_mut_ptr().cast(),
            u32::try_from(size_of_val(&read)).unwrap_or(0),
            &raw mut returned,
        )
    })?;
    // SAFETY: `TOKEN_USER` (`winnt/mod.rs:13136`) opens with a pointer to the SID, inside the
    // buffer, written by the call above.
    let sid = unsafe { read.as_ptr().cast::<*const u8>().read() };
    if sid.is_null() {
        return Err(hresult(0x57));
    }
    // SAFETY: the SID lies inside `read`, written by the call above; its count of
    // sub-authorities is its second byte, and its length 8 bytes and four to each.
    let length = 8 + 4 * usize::from(unsafe { sid.add(1).read() });
    // SAFETY: as above, the whole SID lies inside `read`.
    Ok(unsafe { std::slice::from_raw_parts(sid, length) }.to_vec())
}

/// The folder Windows keeps for the container whose SID's string is `sid`, nul-ended.
fn container_folder(sid: &[u16]) -> Result<Vec<u16>, i32> {
    let mut path: *mut u16 = null_mut();
    // SAFETY: the SID's string is nul-ended and lives for the call; the call writes a path it
    // allocated, freed below.
    let found = unsafe { GetAppContainerFolderPath(sid.as_ptr(), &raw mut path) };
    if found < 0 {
        return Err(found);
    }
    // SAFETY: Windows answered a nul-ended string, live until freed below.
    let owned = unsafe { nul_ended(path) };
    // SAFETY: allocated by the call above with the COM allocator, and freed once.
    unsafe { com_free(path.cast()) };
    Ok(owned)
}

/// `LOAD_LIBRARY_SEARCH_SYSTEM32`, `libloaderapi/mod.rs:106`.
const SYSTEM32_ONLY: u32 = 0x800;

/// Frees memory the COM allocator gave, through `CoTaskMemFree` (`combaseapi/mod.rs:118`) found
/// when called. Linking it would put `ole32` in every bounded child, which is the program's own
/// executable, and a child that loads `ole32` without a window's libraries before it fails to
/// start in its container (`STATUS_DLL_INIT_FAILED`); only the program's own process frees here.
/// Where `ole32` cannot be found the memory is left, once in the process.
///
/// # Safety
///
/// `memory` was given by the COM allocator and is freed nowhere else.
unsafe fn com_free(memory: *mut c_void) {
    let library = wide(OsStr::new("ole32.dll"));
    // SAFETY: the name is nul-ended and lives for the call; no file handle is passed.
    let module = unsafe { LoadLibraryExW(library.as_ptr(), null_mut(), SYSTEM32_ONLY) };
    if module.is_null() {
        return;
    }
    // SAFETY: the module is loaded; the name is nul-ended.
    if let Some(found) = unsafe { GetProcAddress(module, c"CoTaskMemFree".as_ptr().cast()) } {
        // SAFETY: `CoTaskMemFree` takes one pointer and returns nothing (`combaseapi/mod.rs:118`).
        let free: unsafe extern "system" fn(*mut c_void) = unsafe { std::mem::transmute(found) };
        // SAFETY: the caller's memory came from the COM allocator and is freed once.
        unsafe { free(memory) };
    }
    // SAFETY: loaded above, and released once.
    let _ = unsafe { FreeLibrary(module) };
}

/// Copies a nul-ended string Windows answered, its nul included.
///
/// # Safety
///
/// `text` points to a nul-ended string of UTF-16 units, live for the call.
unsafe fn nul_ended(text: *const u16) -> Vec<u16> {
    let mut length = 0;
    // SAFETY: the caller's string is nul-ended, so every unit read up to its nul lies inside it.
    while unsafe { *text.add(length) } != 0 {
        length += 1;
    }
    // SAFETY: the `length + 1` units read lie inside the caller's string, its nul the last.
    unsafe { std::slice::from_raw_parts(text, length + 1) }.to_vec()
}

impl Drop for Container {
    fn drop(&mut self) {
        // SAFETY: the SID was answered by Windows for this value alone, and is freed once.
        let _ = unsafe { FreeSid(self.0) };
    }
}

/// Grants `container`, the one of `slot`, read and run of the program and of each library beside
/// it, each alone and not passed on, once for the process where it succeeds. A grant refused, as in a folder whose
/// permissions are not hers, is left to the start, which runs where the folder already lets an
/// app container read it and is refused where it does not.
fn granted(container: &Container, program: &Path, slot: usize) {
    static GRANTED: [OnceLock<()>; super::MOST_CHILDREN] =
        [const { OnceLock::new() }; super::MOST_CHILDREN];
    let Some(granted) = GRANTED.get(slot) else {
        return;
    };
    if granted.get().is_some() {
        return;
    }
    let mut every = grant(container, program).is_ok();
    if let Some(folder) = program.parent()
        && let Ok(entries) = std::fs::read_dir(folder)
    {
        for entry in entries.flatten() {
            let path = entry.path();
            let library = path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("dll"));
            if library {
                every &= grant(container, &path).is_ok();
            }
        }
    }
    if every {
        let _ = granted.set(());
    }
}

fn grant(container: &Container, file: &Path) -> Result<(), i32> {
    entry(
        container,
        &wide(file.as_os_str()),
        FILE_OBJECT,
        READ_AND_RUN,
        GRANT,
        NOT_INHERITED,
    )
}

/// Merges into the permissions of the object Windows names `name` (nul-ended), of the `kind` given,
/// `container`'s `permissions` as `mode` says (granted, or every entry naming it taken out), passed
/// on as `inheritance` says.
fn entry(
    container: &Container,
    name: &[u16],
    kind: i32,
    permissions: u32,
    mode: i32,
    inheritance: u32,
) -> Result<(), i32> {
    let mut old = null_mut();
    let mut descriptor = null_mut();
    // SAFETY: the name is nul-ended; the call writes the DACL's address, which lies inside the
    // descriptor it also writes, freed below.
    let read = unsafe {
        GetNamedSecurityInfoW(
            name.as_ptr(),
            kind,
            DACL,
            null_mut(),
            null_mut(),
            &raw mut old,
            null_mut(),
            &raw mut descriptor,
        )
    };
    if read != 0 {
        return Err(hresult(read));
    }
    let entry = ExplicitAccess {
        permissions,
        mode,
        inheritance,
        trustee: Trustee {
            multiple: null_mut(),
            multiple_operation: 0,
            form: TRUSTEE_IS_SID,
            kind: 0,
            name: container.0,
        },
    };
    let mut new = null_mut();
    // SAFETY: one entry, live for the call; the old DACL lies in the descriptor still held.
    let merged = unsafe { SetEntriesInAclW(1, &raw const entry, old, &raw mut new) };
    let answer = if merged == 0 {
        // SAFETY: the name is nul-ended; the new DACL was made by the call above, freed below.
        let set = unsafe {
            SetNamedSecurityInfoW(name.as_ptr(), kind, DACL, null(), null(), new, null())
        };
        if set == 0 { Ok(()) } else { Err(hresult(set)) }
    } else {
        Err(hresult(merged))
    };
    // SAFETY: each was allocated by Windows for these calls alone, and is freed once.
    unsafe {
        let _ = LocalFree(new);
        let _ = LocalFree(descriptor);
    }
    answer
}

/// The environment a bounded child is given: Windows' own folder, without which a process cannot
/// load its system libraries; her local application data folder, without which Windows refuses to
/// start a process in an app container (`ERROR_ENVVAR_NOT_FOUND`); and nothing else of the
/// program's. A folder the program lacks is left out, and the start refuses.
fn environment() -> Vec<u16> {
    // Windows reads the block as sorted by name, case aside.
    let mut block: Vec<u16> = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        block.extend(OsStr::new("LOCALAPPDATA=").encode_wide());
        block.extend(local.encode_wide());
        block.push(0);
    }
    block.extend(OsStr::new("SystemRoot=").encode_wide());
    block.extend(
        std::env::var_os("SystemRoot")
            .unwrap_or_else(|| OsString::from(r"C:\Windows"))
            .encode_wide(),
    );
    block.push(0);
    block.push(0);
    block
}

/// The attributes a start passes: its inherited handles, and its app container.
struct Attributes {
    /// Windows' list, held in words so that it stands aligned as a pointer is.
    buffer: Vec<usize>,
    handles: Vec<Handle>,
    capabilities: Option<Box<SecurityCapabilities>>,
}

impl Attributes {
    fn new(handles: &[Handle], container: Option<&Container>) -> Result<Self, i32> {
        let count = u32::from(!handles.is_empty()) + u32::from(container.is_some());
        let mut size = 0_usize;
        // SAFETY: the first call only measures the list, and fails by design.
        let _ = unsafe { InitializeProcThreadAttributeList(null_mut(), count, 0, &raw mut size) };
        let mut made = Self {
            buffer: vec![0; size.div_ceil(size_of::<usize>())],
            handles: handles.to_vec(),
            capabilities: container.map(|container| {
                Box::new(SecurityCapabilities {
                    container: container.0,
                    capabilities: null_mut(),
                    capability_count: 0,
                    reserved: 0,
                })
            }),
        };
        let list = made.list();
        // SAFETY: the buffer is at least the size Windows asked for.
        if unsafe { InitializeProcThreadAttributeList(list, count, 0, &raw mut size) } == 0 {
            let code = last_code();
            #[allow(
                clippy::mem_forget,
                reason = "`Drop` would delete a list Windows never made"
            )]
            std::mem::forget(made);
            return Err(code);
        }
        if !made.handles.is_empty() {
            let bytes = made.handles.len() * size_of::<Handle>();
            // SAFETY: the list is made; the handles it names live as long as it does.
            done(unsafe {
                UpdateProcThreadAttribute(
                    list,
                    0,
                    ATTRIBUTE_HANDLE_LIST,
                    made.handles.as_ptr().cast(),
                    bytes,
                    null_mut(),
                    null_mut(),
                )
            })?;
        }
        if let Some(capabilities) = &made.capabilities {
            // SAFETY: the list is made; the capabilities it names are boxed, and live as long as it
            // does.
            done(unsafe {
                UpdateProcThreadAttribute(
                    list,
                    0,
                    ATTRIBUTE_SECURITY_CAPABILITIES,
                    ptr::from_ref::<SecurityCapabilities>(capabilities).cast(),
                    size_of::<SecurityCapabilities>(),
                    null_mut(),
                    null_mut(),
                )
            })?;
        }
        Ok(made)
    }

    fn list(&mut self) -> *mut c_void {
        self.buffer.as_mut_ptr().cast()
    }
}

impl Drop for Attributes {
    fn drop(&mut self) {
        // SAFETY: made in `new`, and deleted once, here.
        unsafe { DeleteProcThreadAttributeList(self.list()) };
    }
}

/// A start of `program`.
struct Start<'a> {
    program: &'a Path,
    arguments: &'a [&'a OsStr],
    folder: Option<&'a Path>,
    flags: u32,
    inherited: &'a [Handle],
    standard: Option<(Handle, Handle)>,
    container: Option<&'a Container>,
    environment: Option<&'a [u16]>,
}

/// A started process and its first thread.
struct Started {
    process: OwnedHandle,
    thread: OwnedHandle,
    number: u32,
}

fn start(start: &Start<'_>) -> Result<Started, i32> {
    let mut line = quoted(start.program.as_os_str().encode_wide());
    for argument in start.arguments {
        line.push(u16::from(b' '));
        line.extend(quoted(argument.encode_wide()));
    }
    line.push(0);
    let program = wide(start.program.as_os_str());
    let folder = start.folder.map(|folder| wide(folder.as_os_str()));
    let mut attributes = if start.inherited.is_empty() && start.container.is_none() {
        None
    } else {
        Some(Attributes::new(start.inherited, start.container)?)
    };
    let (size, extended) = if attributes.is_some() {
        (size_of::<StartupInfoEx>(), EXTENDED_STARTUPINFO_PRESENT)
    } else {
        (size_of::<StartupInfo>(), 0)
    };
    let mut startup = StartupInfoEx {
        info: StartupInfo {
            size: u32::try_from(size).unwrap_or(u32::MAX),
            reserved: null_mut(),
            desktop: null_mut(),
            title: null_mut(),
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            columns: 0,
            rows: 0,
            fill: 0,
            flags: 0,
            show: 0,
            reserved_size: 0,
            reserved_bytes: null_mut(),
            input: null_mut(),
            output: null_mut(),
            error: null_mut(),
        },
        attributes: attributes.as_mut().map_or(null_mut(), Attributes::list),
    };
    if let Some((input, output)) = start.standard {
        startup.info.flags = STARTF_USESTDHANDLES;
        startup.info.input = input;
        startup.info.output = output;
    }
    let (environment, unicode) = start.environment.map_or((null(), 0), |block| {
        (block.as_ptr().cast(), CREATE_UNICODE_ENVIRONMENT)
    });
    let mut information = ProcessInformation {
        process: null_mut(),
        thread: null_mut(),
        process_id: 0,
        thread_id: 0,
    };
    // SAFETY: every pointer is live for the call: the line is its own, ends in a nul and may be
    // written by Windows; the environment block ends in two nuls; the startup structure is the one
    // its size names, and its list names only handles this process holds open and capabilities
    // that outlive the call.
    let made = unsafe {
        CreateProcessW(
            program.as_ptr(),
            line.as_mut_ptr(),
            null(),
            null(),
            i32::from(!start.inherited.is_empty()),
            start.flags | extended | unicode,
            environment,
            folder.as_ref().map_or(null(), Vec::as_ptr),
            &raw const startup,
            &raw mut information,
        )
    };
    drop(attributes);
    done(made)?;
    // SAFETY: both handles are Windows' own, just made for this start, and owned here alone.
    let (process, thread) = unsafe {
        (
            OwnedHandle::from_raw_handle(information.process),
            OwnedHandle::from_raw_handle(information.thread),
        )
    };
    Ok(Started {
        process,
        thread,
        number: information.process_id,
    })
}

/// A pipe's ends, neither inherited: what is read, and what is written.
fn pipe() -> Result<(OwnedHandle, OwnedHandle), i32> {
    let mut read = null_mut();
    let mut write = null_mut();
    // SAFETY: both out-pointers are live for the call.
    done(unsafe { CreatePipe(&raw mut read, &raw mut write, null(), 0) })?;
    // SAFETY: Windows' own handles, just made, each owned here alone.
    Ok(unsafe {
        (
            OwnedHandle::from_raw_handle(read),
            OwnedHandle::from_raw_handle(write),
        )
    })
}

/// Lets a start's handle list pass `handle` on, or no longer.
fn inheritable(handle: &OwnedHandle, passed: bool) -> Result<(), i32> {
    let flags = if passed { HANDLE_FLAG_INHERIT } else { 0 };
    // SAFETY: the handle is open.
    done(unsafe { SetHandleInformation(handle.as_raw_handle(), HANDLE_FLAG_INHERIT, flags) })
}

/// Waits at most `time` for `handle` to be signalled; whether it was. A failed wait is no end.
fn ended(handle: &OwnedHandle, time: Duration) -> bool {
    let milliseconds = if time == Duration::MAX {
        INFINITE
    } else {
        u32::try_from(time.as_millis()).map_or(INFINITE - 1, |ms| ms.min(INFINITE - 1))
    };
    // SAFETY: the handle is open.
    let waited = unsafe { WaitForSingleObject(handle.as_raw_handle(), milliseconds) };
    waited == WAIT_OBJECT_0
}

/// The exit code of `process`, once it has ended.
fn exit_code(process: &OwnedHandle) -> Option<u32> {
    let mut code = 0_u32;
    // SAFETY: the handle is open; the out-pointer is live for the call.
    let read = unsafe { GetExitCodeProcess(process.as_raw_handle(), &raw mut code) };
    (read != 0).then_some(code)
}

/// What the job heard through `port` told of its process, listened to until the job says it exited,
/// or nothing more comes within `wait`: whether it passed its memory, and whether it spent its work.
fn told(port: &OwnedHandle, wait: Duration) -> (bool, bool) {
    let (mut overran, mut out_of_work) = (false, false);
    let milliseconds = u32::try_from(wait.as_millis()).unwrap_or(INFINITE - 1);
    loop {
        let mut message = 0_u32;
        let mut key = 0_usize;
        let mut overlapped = null_mut();
        // SAFETY: the port is open; each out-pointer is live for the call.
        let got = unsafe {
            GetQueuedCompletionStatus(
                port.as_raw_handle(),
                &raw mut message,
                &raw mut key,
                &raw mut overlapped,
                milliseconds,
            )
        };
        if got == 0 {
            return (overran, out_of_work);
        }
        overran |= message == SAID_OVERRAN;
        out_of_work |= message == SAID_OUT_OF_WORK;
        if message == SAID_EXITED || message == SAID_EXITED_ABNORMALLY {
            return (overran, out_of_work);
        }
    }
}

/// Waits for what `thread` sends on `answered`, and where it has not within `GRACE`, cancels the
/// read or write it is blocked in and waits `GRACE` again; `None` where it still has not.
fn within_grace<T>(thread: &thread::JoinHandle<()>, answered: &mpsc::Receiver<T>) -> Option<T> {
    if let Ok(value) = answered.recv_timeout(GRACE) {
        return Some(value);
    }
    cancel(thread);
    answered.recv_timeout(GRACE).ok()
}

/// Ends the read or write `thread` is blocked in, if any: a pipe another process holds open ends
/// no other way.
fn cancel(thread: &thread::JoinHandle<()>) {
    // SAFETY: the thread's handle is open while its `JoinHandle` lives; cancelling its blocked
    // call only ends that call.
    let _ =
        unsafe { CancelSynchronousIo(std::os::windows::io::AsRawHandle::as_raw_handle(thread)) };
}

/// The limits of a bounded child's job: one process, its memory, no window of hers, ended with the
/// job; its work counted per process for one answer, or per job, set again for each pull.
fn limits(bounds: Bounds, pulled: bool) -> ExtendedLimits {
    let work = i64::try_from(bounds.work().as_nanos() / 100).unwrap_or(i64::MAX);
    let (time, per_process, per_job) = if pulled {
        (LIMIT_JOB_TIME, 0, work)
    } else {
        (LIMIT_PROCESS_TIME, work, 0)
    };
    ExtendedLimits {
        basic: BasicLimits {
            per_process_user_time: per_process,
            per_job_user_time: per_job,
            flags: LIMIT_KILL_ON_JOB_CLOSE
                | LIMIT_PROCESS_MEMORY
                | LIMIT_DIE_ON_UNHANDLED_EXCEPTION
                | LIMIT_ACTIVE_PROCESS
                | time,
            active_processes: 1,
            ..BasicLimits::default()
        },
        process_memory: bounds.memory(),
        ..ExtendedLimits::default()
    }
}

fn bounded_job(limits: &ExtendedLimits) -> Result<(OwnedHandle, OwnedHandle), Unanswered> {
    let unstarted = |code| Unanswered::Unstarted {
        step: StartStep::Job,
        code,
    };
    let job = job(limits).map_err(|(_, code)| unstarted(code))?;
    set(&job, UI_INFORMATION, &UiLimits { class: UI_LIMITS }).map_err(unstarted)?;
    // SAFETY: a port of its own, on no file.
    let port = owned(unsafe {
        CreateIoCompletionPort(ptr::without_provenance_mut(usize::MAX), null_mut(), 0, 1)
    })
    .map_err(unstarted)?;
    set(
        &job,
        PORT_INFORMATION,
        &CompletionPort {
            key: null_mut(),
            port: port.as_raw_handle(),
        },
    )
    .map_err(unstarted)?;
    Ok((job, port))
}

/// A bounded child started confined, in its job, and let run, with the program's ends of its two
/// pipes.
struct Launched {
    job: OwnedHandle,
    port: OwnedHandle,
    process: OwnedHandle,
    /// Where the program writes the child's input.
    input: File,
    /// Where the program reads the child's answers.
    answers: File,
}

/// Starts the child for `task` within `limits` in the container of the program's `slot`: confined,
/// suspended, joined to its job, then let run.
fn launch(task: &str, limits: &ExtendedLimits, slot: usize) -> Result<Launched, Unanswered> {
    let unstarted = |step| move |code| Unanswered::Unstarted { step, code };
    let program =
        std::env::current_exe().map_err(|error| unstarted(StartStep::Started)(io_code(&error)))?;
    // The path as the file system holds it, so that each spelling of one program's path names one
    // container.
    let named = std::fs::canonicalize(&program)
        .map_err(|error| unstarted(StartStep::Started)(io_code(&error)))?;
    let container = Container::sid(&named, slot).map_err(unstarted(StartStep::Confined))?;
    granted(&container, &program, slot);
    let (job, port) = bounded_job(limits)?;
    let (child_input, input_side) = pipe().map_err(unstarted(StartStep::Pipes))?;
    let (answer_side, child_answer) = pipe().map_err(unstarted(StartStep::Pipes))?;
    let environment = environment();
    // The child's two ends may be passed on only for the start itself: a start elsewhere in the
    // program meanwhile would take them too, and hold the child's pipes open.
    inheritable(&child_input, true).map_err(unstarted(StartStep::Pipes))?;
    inheritable(&child_answer, true).map_err(unstarted(StartStep::Pipes))?;
    let started = start(&Start {
        program: &program,
        arguments: &[OsStr::new(super::BOUNDED), OsStr::new(task)],
        folder: None,
        flags: CREATE_SUSPENDED | CREATE_NO_WINDOW,
        inherited: &[child_input.as_raw_handle(), child_answer.as_raw_handle()],
        standard: Some((child_input.as_raw_handle(), child_answer.as_raw_handle())),
        container: Some(&container),
        environment: Some(&environment),
    });
    let _ = inheritable(&child_input, false);
    let _ = inheritable(&child_answer, false);
    let started = started.map_err(unstarted(StartStep::Started))?;
    // SAFETY: the job and the suspended process are open.
    if let Err(code) = done(unsafe {
        AssignProcessToJobObject(job.as_raw_handle(), started.process.as_raw_handle())
    }) {
        // SAFETY: the process is open and was started suspended; nothing of it has run.
        let _ = unsafe { TerminateProcess(started.process.as_raw_handle(), 1) };
        return Err(unstarted(StartStep::Joined)(code));
    }
    // The child holds its own ends now; ours close, so that its answer ends when it does.
    drop(child_input);
    drop(child_answer);
    // SAFETY: the thread is open; the process is in its job before any of it runs.
    if unsafe { ResumeThread(started.thread.as_raw_handle()) } == u32::MAX {
        let code = last_code();
        // SAFETY: the job's handle is open.
        let _ = unsafe { TerminateJobObject(job.as_raw_handle(), 1) };
        return Err(unstarted(StartStep::Resumed)(code));
    }
    Ok(Launched {
        job,
        port,
        process: started.process,
        input: File::from(input_side),
        answers: File::from(answer_side),
    })
}

/// Lets a [`Stop`] go once the child it may end has ended, before its job's handle closes.
struct Held<'a>(&'a Stop);

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.0.finished();
    }
}

pub(super) fn run(
    task: &str,
    bounds: Bounds,
    input: &[u8],
    stop: &Stop,
    slot: usize,
) -> Result<Vec<u8>, Unanswered> {
    let launched = launch(task, &limits(bounds, false), slot)?;
    let Launched {
        job,
        port,
        process,
        input: mut writing,
        answers,
    } = launched;
    let ending = job.as_raw_handle().expose_provenance();
    let end = Box::new(move || {
        // SAFETY: the stop calls this only while it holds it, and `held` lets it go before the
        // job's handle closes, as it is dropped first.
        let _ = unsafe { TerminateJobObject(ptr::with_exposed_provenance_mut(ending), 1) };
    });
    if !stop.running(end) {
        // SAFETY: the job's handle is open.
        let _ = unsafe { TerminateJobObject(job.as_raw_handle(), 1) };
        return Err(Unanswered::Stopped);
    }
    let held = Held(stop);
    let (wrote, written) = mpsc::channel();
    let given = input.to_vec();
    let writer = thread::Builder::new()
        .name("pamba bounded child's input".to_owned())
        .spawn(move || {
            // A child that ends before reading all of it refuses the rest; its end says why.
            let _ = wrote.send(writing.write_all(&given).is_ok());
        });
    let (answered, answer) = mpsc::channel();
    let at_most = bounds.answer();
    let reader = thread::Builder::new()
        .name("pamba bounded child's answer".to_owned())
        .spawn(move || {
            let _ = answered.send(read_answer(answers, at_most));
        });
    let (Ok(writer), Ok(reader)) = (writer, reader) else {
        // SAFETY: the job's handle is open.
        let _ = unsafe { TerminateJobObject(job.as_raw_handle(), 1) };
        return Err(Unanswered::Unstarted {
            step: StartStep::Pipes,
            code: -1,
        });
    };
    let out_of_time = !ended(&process, bounds.wait());
    if out_of_time {
        // SAFETY: the job's handle is open.
        let _ = unsafe { TerminateJobObject(job.as_raw_handle(), 1) };
        let _ = ended(&process, GRACE);
    }
    let read = within_grace(&reader, &answer).unwrap_or(Err(Unanswered::Torn));
    let _ = within_grace(&writer, &written);
    let code = exit_code(&process);
    // Windows posts no exit message for a process it ended at the job's work, as for one the
    // program ended at its wait: the port holds all it will say.
    let job_ended = out_of_time || code == Some(QUOTA_EXCEEDED);
    let (overran, out_of_work) = told(&port, if job_ended { Duration::ZERO } else { HEARD });
    let end = End {
        overran,
        out_of_work: out_of_work || code == Some(QUOTA_EXCEEDED),
        ending: if out_of_time {
            Ending::WaitPassed
        } else {
            Ending::OfItself
        },
        code,
    };
    let stopped = stop.is_stopped();
    drop(held);
    if stopped {
        return Err(Unanswered::Stopped);
    }
    verdict(end, read)
}

/// A confined child kept over one source; its job ends it when this is dropped.
pub(super) struct Pulled {
    job: OwnedHandle,
    port: OwnedHandle,
    process: OwnedHandle,
    /// The child's pipes, worked on a thread of their own.
    exchange: Exchange,
    limits: ExtendedLimits,
    bounds: Bounds,
    /// Why the child ended, once it has: each pull after gives it.
    failed: Option<Unanswered>,
}

impl fmt::Debug for Pulled {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Pulled")
            .field("failed", &self.failed)
            .finish_non_exhaustive()
    }
}

pub(super) fn open(
    task: &str,
    bounds: Bounds,
    source: &[u8],
    slot: usize,
) -> Result<Pulled, Unanswered> {
    let limits = limits(bounds, true);
    let Launched {
        job,
        port,
        process,
        input,
        answers,
    } = launch(task, &limits, slot)?;
    // The source is written on the pipes' own thread: a child that does not take it holds the
    // first pull for its wait, and nothing else.
    let exchange = match Exchange::new(input, answers, source.to_vec(), bounds.answer()) {
        Ok(exchange) => exchange,
        Err(error) => {
            // SAFETY: the job's handle is open.
            let _ = unsafe { TerminateJobObject(job.as_raw_handle(), 1) };
            return Err(Unanswered::Unstarted {
                step: StartStep::Pipes,
                code: io_code(&error),
            });
        }
    };
    Ok(Pulled {
        job,
        port,
        process,
        exchange,
        limits,
        bounds,
        failed: None,
    })
}

impl Pulled {
    pub(super) fn pull(&mut self, request: &[u8]) -> Result<Option<Vec<u8>>, Unanswered> {
        if let Some(failed) = self.failed {
            return Err(failed);
        }
        // What the job told during earlier pulls is theirs.
        let _ = told(&self.port, Duration::ZERO);
        // The job's work counts from the time its child has spent so far, so each pull has its own.
        let read = match set(&self.job, LIMIT_INFORMATION, &self.limits) {
            Ok(()) => match self.exchange.ask(request.to_vec(), self.bounds.wait()) {
                Ok(Frame::Body(answer)) => return Ok(Some(answer)),
                Ok(Frame::Ended) => return Ok(None),
                Ok(Frame::Closed) => Unanswered::Torn,
                Err(unanswered) => unanswered,
            },
            Err(code) => Unanswered::Unstarted {
                step: StartStep::Job,
                code,
            },
        };
        let failed = self.ended(read);
        self.failed = Some(failed);
        Err(failed)
    }

    /// Ends the child after a pull that `read` failed, and says why: by what the job told and the
    /// code it ended with where it ended of itself, and by `read` where the program ended it.
    fn ended(&self, read: Unanswered) -> Unanswered {
        // A child whose answer closed or broke off is ending of itself; any other still lives.
        let ending = if read == Unanswered::Torn {
            GRACE
        } else {
            Duration::ZERO
        };
        let ended_here = !ended(&self.process, ending);
        if ended_here {
            // SAFETY: the job's handle is open.
            let _ = unsafe { TerminateJobObject(self.job.as_raw_handle(), 1) };
            let _ = ended(&self.process, GRACE);
            cancel(self.exchange.thread());
        }
        let code = exit_code(&self.process);
        let job_ended = ended_here || code == Some(QUOTA_EXCEEDED);
        let (overran, out_of_work) =
            told(&self.port, if job_ended { Duration::ZERO } else { HEARD });
        let end = End {
            overran,
            // A job whose work passed is ended by Windows with this code, and says nothing on its port.
            out_of_work: out_of_work || code == Some(QUOTA_EXCEEDED),
            ending: if ended_here {
                Ending::Here
            } else {
                Ending::OfItself
            },
            code,
        };
        verdict(end, Err(read)).err().unwrap_or(read)
    }
}

impl Drop for Pulled {
    fn drop(&mut self) {
        // SAFETY: the job's handle is open until this returns.
        let _ = unsafe { TerminateJobObject(self.job.as_raw_handle(), 0) };
        // The thread's requests end as the exchange drops after this, and its input with them.
        cancel(self.exchange.thread());
    }
}

pub(super) fn start_outside(
    program: &Path,
    arguments: &[&OsStr],
    folder: &Path,
    waits: Waits,
) -> Result<u32, Unstarted> {
    let unstarted = |step| move |code| Unstarted { step, code };
    let mine = match waits {
        Waits::OnThisProgram => Some(this_program().map_err(unstarted(StartStep::Handle))?),
        Waits::OnNothing => None,
    };
    let named = mine
        .as_ref()
        .map(|mine| waits_on_argument(mine.as_raw_handle() as usize, std::process::id()));
    let mut given: Vec<&OsStr> = arguments.to_vec();
    given.extend(named.as_deref());
    let inherited: Vec<Handle> = mine
        .iter()
        .map(std::os::windows::io::AsRawHandle::as_raw_handle)
        .collect();
    let started = start(&Start {
        program,
        arguments: &given,
        folder: Some(folder),
        flags: CREATE_BREAKAWAY_FROM_JOB,
        inherited: &inherited,
        standard: None,
        container: None,
        environment: None,
    })
    .map_err(unstarted(StartStep::Started))?;
    Ok(started.number)
}

/// A handle of this process, inheritable, able only to wait on it and say its number.
fn this_program() -> Result<OwnedHandle, i32> {
    let mut handle = null_mut();
    // SAFETY: the pseudo handles need no closing; the out-pointer is live for the call.
    done(unsafe {
        DuplicateHandle(
            GetCurrentProcess(),
            GetCurrentProcess(),
            GetCurrentProcess(),
            &raw mut handle,
            SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            1,
            0,
        )
    })?;
    owned(handle)
}

/// The starter's process, held by a handle of this process's own, able only to wait on it.
#[derive(Debug)]
pub(super) struct Starter(OwnedHandle);

impl Starter {
    pub(super) fn ended(&self, time: Duration) -> bool {
        ended(&self.0, time)
    }
}

pub(super) fn starter(handle: usize, number: u32) -> Option<Starter> {
    // This process's own number would let its pseudo handle pass for the starter's.
    if number == std::process::id() {
        return None;
    }
    let handle: Handle = ptr::without_provenance_mut(handle);
    // SAFETY: an answer other than the starter's number says the value is no handle of that
    // process here; the value is neither owned nor closed in any case.
    if unsafe { GetProcessId(handle) } != number {
        return None;
    }
    let mut own = null_mut();
    // SAFETY: the value answered the starter's number; a handle of this process's own, able only to
    // wait, is made from it, and the value itself is left as it is.
    done(unsafe {
        DuplicateHandle(
            GetCurrentProcess(),
            handle,
            GetCurrentProcess(),
            &raw mut own,
            SYNCHRONIZE,
            0,
            0,
        )
    })
    .ok()?;
    owned(own).ok().map(Starter)
}

/// Whether this process runs in an app container.
pub(super) fn confined() -> bool {
    let mut token = null_mut();
    // SAFETY: the process's own pseudo handle; the out-pointer is live for the call.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) } == 0 {
        return false;
    }
    let Ok(token) = owned(token) else {
        return false;
    };
    let mut is = 0_u32;
    let mut returned = 0_u32;
    // SAFETY: the token is open; the class answers one `DWORD`, written into `is`.
    let read = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            IS_APP_CONTAINER,
            (&raw mut is).cast(),
            u32::try_from(size_of::<u32>()).unwrap_or(0),
            &raw mut returned,
        )
    };
    read != 0 && is != 0
}

/// `winbase/mod.rs:2743`.
const SEM_FAILCRITICALERRORS: u32 = 1;
/// `libloaderapi/mod.rs:106`.
const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 2048;
/// `winerror/mod.rs:2730`: `OpenProcess`'s answer for a number no process stands at.
const ERROR_INVALID_PARAMETER: u32 = 87;

#[link(name = "kernel32")]
unsafe extern "system" {
    /// `synchapi/mod.rs:14`.
    fn CreateEventW(
        attributes: *const c_void,
        manual: i32,
        initial: i32,
        name: *const u16,
    ) -> Handle;
    /// `synchapi/mod.rs:84`.
    fn SetEvent(event: Handle) -> i32;
    /// `synchapi/mod.rs:104`.
    fn WaitForMultipleObjects(
        count: u32,
        handles: *const Handle,
        all: i32,
        milliseconds: u32,
    ) -> u32;
    /// `processenv/mod.rs:36`.
    fn SetEnvironmentVariableW(name: *const u16, value: *const u16) -> i32;
    /// `libloaderapi/mod.rs:64`.
    fn SetDefaultDllDirectories(flags: u32) -> i32;
    /// `errhandlingapi/mod.rs:24`.
    fn SetErrorMode(mode: u32) -> u32;
    /// `errhandlingapi/mod.rs:10`.
    fn GetErrorMode() -> u32;
    /// `processthreadsapi/mod.rs:102`.
    fn OpenProcess(access: u32, inherit: i32, number: u32) -> Handle;
    /// `handleapi/mod.rs:2`.
    fn CloseHandle(handle: Handle) -> i32;
}

/// `winuser/mod.rs:12`.
type AllowForeground = unsafe extern "system" fn(u32) -> i32;

/// Milliseconds as a wait takes them, short of the infinite wait.
fn milliseconds(time: Duration) -> u32 {
    u32::try_from(time.as_millis()).map_or(INFINITE - 1, |ms| ms.min(INFINITE - 1))
}

pub(super) fn answer(
    program: &Path,
    arguments: &[&OsStr],
    bound: Duration,
) -> Result<super::Answer, crate::Refused> {
    let started = start(&Start {
        program,
        arguments,
        folder: None,
        flags: CREATE_NO_WINDOW,
        inherited: &[],
        standard: None,
        container: None,
        environment: None,
    })
    .map_err(crate::refused::windows::refused)?;
    if ended(&started.process, bound) {
        return Ok(super::Answer::Exited(
            exit_code(&started.process).unwrap_or(u32::MAX),
        ));
    }
    // SAFETY: the process is open; ending it leaves nothing of the start standing.
    let _ = unsafe { TerminateProcess(started.process.as_raw_handle(), 1) };
    Ok(super::Answer::NoExit)
}

/// A started program and the event it sets at its first act.
#[derive(Debug)]
pub(super) struct Watched {
    event: OwnedHandle,
    process: OwnedHandle,
}

impl Watched {
    pub(super) fn first_act(&self, wait: Duration) -> super::FirstAct {
        let handles = [self.event.as_raw_handle(), self.process.as_raw_handle()];
        // SAFETY: both handles are open; the array lives for the call.
        let waited = unsafe {
            WaitForMultipleObjects(
                u32::try_from(handles.len()).unwrap_or(2),
                handles.as_ptr(),
                0,
                milliseconds(wait),
            )
        };
        match waited {
            WAIT_OBJECT_0 => super::FirstAct::Acted,
            1 => super::FirstAct::Exited(exit_code(&self.process).unwrap_or(u32::MAX)),
            _ => super::FirstAct::StillLoading,
        }
    }
}

pub(super) fn start_watched(
    program: &Path,
    arguments: &[&OsStr],
    folder: &Path,
    variable: &OsStr,
    also: &[(&OsStr, &OsStr)],
) -> Result<Watched, crate::Refused> {
    let refused = crate::refused::windows::refused;
    // SAFETY: no attributes and no name: an event no other process can open but by inheriting it.
    let event = owned(unsafe { CreateEventW(null(), 1, 0, null()) }).map_err(refused)?;
    let value = OsString::from(event.as_raw_handle().addr().to_string());
    let mut set: Vec<(&OsStr, &OsStr)> = vec![(variable, value.as_os_str())];
    set.extend_from_slice(also);
    let mut block: Vec<u16> = Vec::new();
    for (name, value) in super::watched_environment(std::env::vars_os(), &set) {
        block.extend(name.encode_wide());
        block.push(u16::from(b'='));
        block.extend(value.encode_wide());
        block.push(0);
    }
    block.push(0);
    if block.len() == 1 {
        block.push(0);
    }
    // The event is passed on only for the start itself.
    inheritable(&event, true).map_err(refused)?;
    let started = start(&Start {
        program,
        arguments,
        folder: Some(folder),
        flags: 0,
        inherited: &[event.as_raw_handle()],
        standard: None,
        container: None,
        environment: Some(&block),
    });
    let _ = inheritable(&event, false);
    let started = started.map_err(refused)?;
    Ok(Watched {
        event,
        process: started.process,
    })
}

/// The value `variable` held, taken out of this program's environment.
fn taken(variable: &OsStr) -> Option<OsString> {
    let value = std::env::var_os(variable)?;
    let name = wide(variable);
    // SAFETY: the name is nul-ended and lives for the call; a null value takes the variable out.
    // Windows serialises its environment's reads and writes, so no other thread's read races it.
    let _ = unsafe { SetEnvironmentVariableW(name.as_ptr(), null()) };
    Some(value)
}

pub(super) fn act_first(variable: &OsStr, also: &[&OsStr]) -> super::First {
    let taken_also = also.iter().map(|name| taken(name)).collect();
    let refused = super::First {
        acted: false,
        taken: taken_also,
    };
    let Some(handle) = taken(variable)
        .and_then(|value| value.into_string().ok())
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|value| *value != 0)
    else {
        return refused;
    };
    let event: Handle = ptr::without_provenance_mut(handle);
    // SAFETY: the value names the event the starter handed this program; a value that is no event
    // of this process's is refused by the call, and is then neither used again nor closed.
    if unsafe { SetEvent(event) } == 0 {
        return refused;
    }
    // SAFETY: the event this process inherited, used by nothing else, let go once.
    let _ = unsafe { CloseHandle(event) };
    super::First {
        acted: true,
        ..refused
    }
}

pub(super) fn load_from_system_folder() -> Result<(), crate::Refused> {
    // SAFETY: a flag value; no pointer is passed.
    if unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) } == 0 {
        return Err(crate::refused::windows::last());
    }
    Ok(())
}

pub(super) fn critical_errors_to_this_program() {
    // SAFETY: flag values alone; the modes Windows already held are kept.
    let _ = unsafe { SetErrorMode(GetErrorMode() | SEM_FAILCRITICALERRORS) };
}

pub(super) fn wait_for_end(number: u32, wait: Duration) -> bool {
    // SAFETY: a number and an access right; the handle answered is owned below.
    let process = unsafe { OpenProcess(SYNCHRONIZE, 0, number) };
    if process.is_null() {
        return io::Error::last_os_error().raw_os_error()
            == i32::try_from(ERROR_INVALID_PARAMETER).ok();
    }
    // SAFETY: Windows' own handle, just opened, owned here alone.
    let process = unsafe { OwnedHandle::from_raw_handle(process) };
    ended(&process, wait)
}

pub(super) fn hand_foreground(number: u32) -> Result<(), crate::Refused> {
    let user32 =
        crate::found::Library::system("user32.dll").ok_or_else(crate::refused::windows::last)?;
    let allow = user32
        .function(c"AllowSetForegroundWindow")
        // SAFETY: the function's declaration, cited at its type, states this type.
        .map(|function| unsafe {
            std::mem::transmute::<unsafe extern "system" fn(), AllowForeground>(function)
        })
        .ok_or_else(crate::refused::windows::last)?;
    // SAFETY: a number alone; Windows keeps nothing of it.
    if unsafe { allow(number) } == 0 {
        return Err(crate::refused::windows::last());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::profile_names;
    use crate::processes::ForgetStep;

    #[test]
    fn a_program_named_by_another_path_to_it_has_the_profiles_its_own_path_names() {
        let own = std::env::current_exe().unwrap();
        let folder = own.parent().unwrap();
        let roundabout = folder
            .join("..")
            .join(folder.file_name().unwrap())
            .join(own.file_name().unwrap());
        let names = profile_names(&own).unwrap();
        assert_eq!(names.len(), crate::processes::MOST_CHILDREN);
        assert_eq!(profile_names(&roundabout).unwrap(), names);
    }

    #[test]
    fn a_path_that_names_no_file_names_no_profile() {
        let refused = profile_names(Path::new(r"C:\no such folder\no such program.exe"));
        assert_eq!(
            refused.map_err(|refused| refused.step),
            Err(ForgetStep::Named)
        );
    }
}
