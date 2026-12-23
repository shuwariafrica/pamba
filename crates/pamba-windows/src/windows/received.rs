//! A file sent from outside, written on her press where her account alone reads it, marked as
//! from the internet, and opened by the program Windows gives its type.
//!
//! Windows' attachment services do the marking and the opening, as they do for a mail's
//! attachment: they scan the file, write its zone, warn her where the administrator's policy says
//! to, and refuse what that policy blocks.

#![allow(
    unsafe_code,
    reason = "Windows' attachment services and a folder's security are reached through COM and Win32, and nothing safe beneath this crate offers them"
)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{OsString, c_void};
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::logic::{SentName, Unhanded};
use windows_core::{GUID, HRESULT, HSTRING, IUnknown, PWSTR};

use self::bindings::{
    AttachmentServices, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    CloseHandle, CoCreateInstance, CoInitializeEx, CoUninitialize, ConvertSidToStringSidW,
    ConvertStringSecurityDescriptorToSecurityDescriptorW, CreateDirectoryW, GetCurrentProcess,
    GetTokenInformation, IAttachmentExecute, LocalFree, OpenProcessToken, SDDL_REVISION_1,
    SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use crate::windows::{WindowThread, beside};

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

/// Pamba's name to the virus scanners Windows' attachment services call, so that one of them can
/// tell the files Pamba hands it from those of other programs.
const PAMBA: GUID = GUID::from_u128(0x65de_97f8_cfe0_4a7f_8a2c_c359_a05b_be74);
/// The source that Windows maps to the internet zone, where the file's own source is not a page.
const INTERNET: &str = "about:internet";
/// What `Save` answers where a virus scanner found the file infected.
const E_FAIL: HRESULT = HRESULT(0x8000_4005_u32.cast_signed());
/// What `Save` answers where the zone's policy blocks the file.
const INET_E_SECURITY_PROBLEM: HRESULT = HRESULT(0x800C_000E_u32.cast_signed());
/// `ERROR_CANCELLED` as an `HRESULT`: she chose not to open it in Windows' warning.
const CANCELLED: HRESULT = HRESULT(0x8007_04C7_u32.cast_signed());
/// `ERROR_FILE_NOT_FOUND` as an `HRESULT`: the file was gone after Windows checked it, and Windows
/// said nothing of why.
const GONE: HRESULT = HRESULT(0x8007_0002_u32.cast_signed());
/// `ERROR_ALREADY_EXISTS`.
const ALREADY_EXISTS: i32 = 183;

/// What an ask is answered with, on the window's thread.
type Done = Box<dyn FnOnce(Result<(), Unhanded>)>;

thread_local! {
    /// The asks on this thread whose files are being written and opened, by their number.
    static ASKED: RefCell<HashMap<u64, Done>> = RefCell::new(HashMap::new());
    /// The number of the next ask on this thread.
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// Writes `bytes` as a file of the name its sender gave it, where her account alone reads it,
/// marked as from the internet, and opens it with the program Windows gives its type: what a
/// program's effect comes to where she presses a file a client sent.
///
/// Called while an effect is performed, on the window's thread, which neither the writing, nor
/// Windows' scan, nor its warning holds. `done` is called once, on that thread, with what came of
/// it; send that on as a message of the program's. Where the window goes first, `done` is dropped
/// uncalled.
///
/// Each call writes the file anew in a folder of its own, so a file of the same name, or one she
/// changed in the program it opened in, is never opened in its place. Windows' virus scanner reads
/// it before it opens, and where the administrator's policy asks for it, Windows warns her first,
/// over the program's window, in its own words. Her "Cancel" there is no failure.
///
/// The files stay until [`forget_received`] removes them.
///
/// # Errors
///
/// `done` is given [`Unhanded::NoWindow`] where no window of the program stands on this thread;
/// [`Unhanded::NotWritten`] where the file or its folder could not be made; [`Unhanded::Infected`]
/// or [`Unhanded::Blocked`] where Windows' scanner or its policy removed it; and
/// [`Unhanded::Refused`] with Windows' code and words where Windows did not mark it or open it.
pub fn open_received(
    bytes: impl AsRef<[u8]> + Send + 'static,
    name: &SentName,
    done: impl FnOnce(Result<(), Unhanded>) + 'static,
) {
    let Some(window) = beside::window() else {
        done(Err(Unhanded::NoWindow));
        return;
    };
    let owner = Owner(window as usize);
    let name = name.as_str().to_owned();
    let asked = NEXT.get();
    NEXT.set(asked.wrapping_add(1));
    ASKED.with_borrow_mut(|asks| asks.insert(asked, Box::new(done)));
    let thread = WindowThread::current();
    let started = thread::Builder::new()
        .name("pamba received file".to_owned())
        .spawn(move || {
            let answer = in_apartment(|| handed(owner, bytes.as_ref(), &name));
            // Where the window has gone, the answer is dropped with its ask.
            let _ = thread.run(move |_| answered(asked, answer));
        });
    if let Err(unmade) = started {
        answered(asked, Err(Unhanded::NotWritten(unmade.kind())));
    }
}

/// Removes every file the program's launches wrote for [`open_received`], and answers with each
/// folder that stays because a program she opened a file in still holds it. A later call removes
/// those once it lets go.
///
/// Call it where the person at the desk changes or signs out, and at the program's start, so that
/// whoever sits there next finds nothing of the last person's clients.
#[must_use]
pub fn forget_received() -> Vec<PathBuf> {
    let place = place();
    let Ok(folders) = fs::read_dir(&place) else {
        return Vec::new();
    };
    folders
        .filter_map(Result::ok)
        .map(|folder| folder.path())
        .filter(|folder| fs::remove_dir_all(folder).is_err())
        .collect()
}

/// Gives the ask numbered `asked` its answer, where it is still kept.
fn answered(asked: u64, answer: Result<(), Unhanded>) {
    if let Some(done) = ASKED.with_borrow_mut(|asks| asks.remove(&asked)) {
        done(answer);
    }
}

/// The program's window, as the owner of Windows' warning, carried to the ask's thread.
///
/// A window's handle names it to Windows from any thread; the warning asks nothing of it but to be
/// its owner.
#[derive(Clone, Copy)]
struct Owner(usize);

/// Runs `work` in a single-threaded apartment, which Windows' attachment services and their
/// warning need, on this thread that is the ask's alone.
fn in_apartment<T>(work: impl FnOnce() -> T) -> T {
    // SAFETY: called once on a thread made for the ask, before any other COM call on it.
    let joined = unsafe {
        CoInitializeEx(
            None,
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).cast_unsigned(),
        )
    };
    let answer = work();
    if joined.is_ok() {
        // SAFETY: balances the `CoInitializeEx` that succeeded above, after every interface
        // `work` made has been dropped with it.
        unsafe { CoUninitialize() };
    }
    answer
}

/// Where this program's launches write the files sent to it: a folder of the program's own in the
/// user's temporary folder.
fn place() -> PathBuf {
    let mut name = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.file_name().map(ToOwned::to_owned))
        .unwrap_or_else(|| OsString::from("pamba"));
    name.push(".Received");
    std::env::temp_dir().join(name)
}

/// Writes the file, has Windows mark and scan it, and opens it over `owner`.
fn handed(owner: Owner, bytes: &[u8], name: &str) -> Result<(), Unhanded> {
    let hers = Hers::new().map_err(refused)?;
    let place = place();
    hers.folder(&place, true)
        .map_err(|error| not_written(&error))?;
    let folder = own_folder(&hers, &place).map_err(|error| not_written(&error))?;
    let path = folder.join(name);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut file| file.write_all(bytes))
        .map_err(|error| not_written(&error))?;
    // SAFETY: on the ask's own apartment thread; the class and interface are Windows' own.
    let services: IAttachmentExecute = unsafe {
        CoCreateInstance(
            &AttachmentServices,
            None::<&IUnknown>,
            CLSCTX_INPROC_SERVER.cast_unsigned(),
        )
    }
    .map_err(|error| refused(error.code()))?;
    let local = HSTRING::from(path.as_os_str());
    // SAFETY: each string is copied by the services before the call returns; `PAMBA` is a static.
    unsafe {
        services
            .SetClientGuid(&PAMBA)
            .ok()
            .map_err(|error| refused(error.code()))?;
        services
            .SetLocalPath(&local)
            .ok()
            .map_err(|error| refused(error.code()))?;
        services
            .SetSource(&HSTRING::from(INTERNET))
            .ok()
            .map_err(|error| refused(error.code()))?;
    }
    if bytes.is_empty() {
        // Windows' services can delete an empty file as they save it, and no scanner reads
        // nothing, so its zone is written here.
        zoned(&path).map_err(|error| refused(code_of(&error)))?;
    } else {
        // SAFETY: the services hold the path set above.
        let saved = unsafe { services.Save() };
        if !path.exists() {
            return Err(match saved {
                E_FAIL => Unhanded::Infected,
                INET_E_SECURITY_PROBLEM => Unhanded::Blocked,
                code if code.is_err() => refused(code),
                _ => refused(GONE),
            });
        }
    }
    let mut process = null_mut();
    // SAFETY: `owner` names the program's window, which the warning only takes as its owner;
    // `process` is written by the call, and closed below where it is.
    let opened = unsafe {
        services.Execute(
            owner.0 as bindings::HWND,
            windows_core::PCWSTR::null(),
            Some(&raw mut process),
        )
    };
    if !process.is_null() {
        // SAFETY: Windows gave this handle for this call alone, and it is closed once.
        let _ = unsafe { CloseHandle(process) };
    }
    match opened {
        CANCELLED => Ok(()),
        code if code.is_err() => Err(refused(code)),
        _ => Ok(()),
    }
}

/// Makes in `place` a folder no other ask holds, for one file.
fn own_folder(hers: &Hers, place: &Path) -> io::Result<PathBuf> {
    let process = std::process::id();
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    let mut again = 0_u32;
    loop {
        let folder = place.join(format!("{process}-{at}-{again}"));
        match hers.folder(&folder, false) {
            Ok(()) => return Ok(folder),
            Err(error) if error.raw_os_error() == Some(ALREADY_EXISTS) => {
                again = again.wrapping_add(1);
            }
            Err(error) => return Err(error),
        }
    }
}

/// Marks the file at `path` as from the internet, as Windows' services do.
fn zoned(path: &Path) -> io::Result<()> {
    let mut stream = path.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    fs::write(
        stream,
        format!("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl={INTERNET}\r\n"),
    )
}

/// The security of a folder her account alone reads: a DACL naming her account and no other,
/// protected from what its parent would pass on.
struct Hers(*mut c_void);

impl Hers {
    fn new() -> Result<Self, HRESULT> {
        let sid = her_sid()?;
        let sddl = HSTRING::from(format!("D:P(A;OICI;FA;;;{sid})"));
        let mut descriptor = null_mut();
        // SAFETY: `descriptor` is written by the call; Windows allocates it, and `Drop` frees it.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &sddl,
                SDDL_REVISION_1.cast_unsigned(),
                &raw mut descriptor,
                None,
            )
        }
        .ok()
        .map_err(|error| error.code())?;
        Ok(Self(descriptor))
    }

    /// Makes the folder `path` with this security. Where `may_stand`, a folder already there is
    /// taken as it is.
    fn folder(&self, path: &Path, may_stand: bool) -> io::Result<()> {
        let mut attributes = SECURITY_ATTRIBUTES {
            nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(u32::MAX),
            lpSecurityDescriptor: self.0,
            bInheritHandle: false.into(),
        };
        // SAFETY: the path is copied, and the descriptor read, before the call returns.
        let made = unsafe {
            CreateDirectoryW(&HSTRING::from(path.as_os_str()), Some(&raw mut attributes))
        };
        if made.as_bool() {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if may_stand && error.raw_os_error() == Some(ALREADY_EXISTS) {
            return Ok(());
        }
        Err(error)
    }
}

impl Drop for Hers {
    fn drop(&mut self) {
        // SAFETY: Windows allocated the descriptor for this value alone; it is freed once.
        unsafe { LocalFree(self.0) };
    }
}

/// Her account's SID, as a string of SDDL.
fn her_sid() -> Result<String, HRESULT> {
    let mut token = null_mut();
    // SAFETY: the current process's pseudo-handle needs no closing; `token` is written by the call
    // and closed below.
    unsafe {
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_QUERY.cast_unsigned(),
            &raw mut token,
        )
    }
    .ok()
    .map_err(|error| error.code())?;
    let sid = token_sid(token);
    // SAFETY: the token was opened above for this call alone, and is closed once.
    let _ = unsafe { CloseHandle(token) };
    sid
}

/// The SID of the user `token` names, as a string of SDDL.
fn token_sid(token: *mut c_void) -> Result<String, HRESULT> {
    let mut length = 0_u32;
    // SAFETY: asked with no buffer, the call writes only the length it needs; its refusal for want
    // of room is expected.
    let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &raw mut length) };
    // Held as words of eight bytes, so that the SID's pointer inside it is aligned.
    let mut held = vec![0_u64; usize::try_from(length).unwrap_or(0).div_ceil(8)];
    // SAFETY: `held` holds `length` bytes or more, which the call fills.
    unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(held.as_mut_ptr().cast()),
            length,
            &raw mut length,
        )
    }
    .ok()
    .map_err(|error| error.code())?;
    // SAFETY: the call wrote a `TOKEN_USER` at the start of `held`, aligned as it needs, whose SID
    // points inside `held`, which outlives this read.
    let user = unsafe { &*held.as_ptr().cast::<TOKEN_USER>() };
    let mut text = PWSTR::null();
    // SAFETY: `text` is written by the call; Windows allocates it, and it is freed below.
    unsafe { ConvertSidToStringSidW(user.User.Sid, &raw mut text) }
        .ok()
        .map_err(|error| error.code())?;
    // SAFETY: Windows wrote a string ended by a zero, which stands until it is freed below.
    let sid = unsafe { text.to_string() }.map_err(|_| GONE);
    // SAFETY: `text` was allocated by Windows' local allocator for this call, and is freed once.
    unsafe { LocalFree(text.as_ptr().cast()) };
    sid
}

/// Windows' code for a refusal, with its words for it.
fn refused(code: HRESULT) -> Unhanded {
    Unhanded::Refused {
        code: code.0,
        words: code.message(),
    }
}

/// The file or folder could not be written.
fn not_written(error: &io::Error) -> Unhanded {
    Unhanded::NotWritten(error.kind())
}

/// An I/O error as Windows' code.
fn code_of(error: &io::Error) -> HRESULT {
    error
        .raw_os_error()
        .filter(|&code| code > 0)
        .map_or(GONE, |code| {
            HRESULT(((code.cast_unsigned() & 0xFFFF) | 0x8007_0000).cast_signed())
        })
}
