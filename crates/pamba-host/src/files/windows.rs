//! Files replaced by handle, and folders kept to her, on Windows.
//!
//! Each declaration below cites the line of Microsoft's `windows-sys` it was read from: at the
//! commit of `windows-rs` that `Cargo.lock` names, `crates/libs/sys/src/Windows/Win32/`.

#![allow(
    unsafe_code,
    reason = "Windows renames by handle and sets access lists through its C interface alone, and nothing safe beneath this crate offers them"
)]

use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::fs::OpenOptionsExt as _;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::path::Path;
use std::ptr::{null, null_mut};

use super::{Identity, Standing};
use crate::Refused;
use crate::refused::windows::{hresult, last, refused};

type Handle = *mut c_void;

/// `winnt/mod.rs:1472`.
const DELETE: u32 = 65536;
/// `winnt/mod.rs:12243`.
const SYNCHRONIZE: u32 = 1_048_576;
/// `winnt/mod.rs:2386`.
const SHARE_READ: u32 = 1;
/// `winnt/mod.rs:2387`.
const SHARE_WRITE: u32 = 2;
/// `winnt/mod.rs:2385`.
const SHARE_DELETE: u32 = 4;
/// `fileapi/mod.rs:276`.
const OPEN_EXISTING: u32 = 3;
/// `shared/mod.rs:418`.
const INVALID_HANDLE: Handle = std::ptr::without_provenance_mut(usize::MAX);
/// `minwinbase/mod.rs:140`.
const RENAME_INFO_EX: i32 = 22;
/// `winbase/mod.rs:1826`.
const REPLACE_IF_EXISTS: u32 = 1;
/// `winbase/mod.rs:1825`: the name moves as POSIX moves it, so a reader holding the replaced file
/// open, with delete sharing, keeps it and does not hold the move off.
const POSIX_SEMANTICS: u32 = 2;
/// `sddl/mod.rs:163`.
const SDDL_REVISION: u32 = 1;
/// `accctrl/mod.rs:419`.
const FILE_OBJECT: i32 = 1;
/// `winnt/mod.rs:1468`.
const DACL: u32 = 4;
/// `winnt/mod.rs:9790`.
const PROTECTED_DACL: u32 = 0x8000_0000;
/// `winnt/mod.rs:13087`.
const TOKEN_QUERY: u32 = 8;
/// `TokenUser`, `winnt/mod.rs:13438`.
const TOKEN_USER: i32 = 1;
/// `winerror/mod.rs:2721`.
const INVALID_NAME: u32 = 123;
/// `winnt/mod.rs:2366`.
const READ_ATTRIBUTES: u32 = 128;
/// `winbase/mod.rs:1613`: the open asks no cloud provider to fetch the file.
const OPEN_NO_RECALL: u32 = 1_048_576;

/// What `GetFileInformationByHandleEx` reads into, by the class that reads it.
trait Information: Copy {
    const CLASS: i32;
}

/// `FILE_BASIC_INFO`, `winbase/mod.rs:1536`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Basic {
    created: i64,
    accessed: i64,
    written: i64,
    changed: i64,
    attributes: u32,
}

/// `FileBasicInfo`, `minwinbase/mod.rs:121`.
impl Information for Basic {
    const CLASS: i32 = 0;
}

/// `FILE_STANDARD_INFO`, `winbase/mod.rs:1862`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Standard {
    allocated: i64,
    end: i64,
    links: u32,
    deleting: u8,
    directory: u8,
}

/// `FileStandardInfo`, `minwinbase/mod.rs:141`.
impl Information for Standard {
    const CLASS: i32 = 1;
}

/// `FILE_ID_INFO`, `winbase/mod.rs:1732`, its `FILE_ID_128` (`winnt/mod.rs:2246`) as its bytes.
#[repr(C)]
#[derive(Clone, Copy)]
struct Id {
    volume: u64,
    file: [u8; 16],
}

/// `FileIdInfo`, `minwinbase/mod.rs:134`.
impl Information for Id {
    const CLASS: i32 = 18;
}

/// `FILE_RENAME_INFO` (`winbase/mod.rs:1831`), its union (`FILE_RENAME_INFO_0`) given as the flags
/// it holds for `FileRenameInfoEx`; the name runs on past its first unit.
#[repr(C)]
struct Rename {
    flags: u32,
    root: Handle,
    name_length: u32,
    name: [u16; 1],
}

#[link(name = "kernel32")]
unsafe extern "system" {
    /// `fileapi/mod.rs:21`.
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        attributes: *const c_void,
        disposition: u32,
        flags: u32,
        template: Handle,
    ) -> Handle;
    /// `fileapi/mod.rs:178`.
    fn SetFileInformationByHandle(
        file: Handle,
        class: i32,
        information: *const c_void,
        size: u32,
    ) -> i32;
    /// `winbase/mod.rs:347`.
    fn GetFileInformationByHandleEx(
        file: Handle,
        class: i32,
        information: *mut c_void,
        size: u32,
    ) -> i32;
    /// `processthreadsapi/mod.rs:24`.
    fn GetCurrentProcess() -> Handle;
    /// `winbase/mod.rs:569`.
    fn LocalFree(memory: *mut c_void) -> *mut c_void;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    /// `processthreadsapi/mod.rs:104`.
    fn OpenProcessToken(process: Handle, access: u32, token: *mut Handle) -> i32;
    /// `securitybaseapi/mod.rs:134`.
    fn GetTokenInformation(
        token: Handle,
        class: i32,
        information: *mut c_void,
        size: u32,
        returned: *mut u32,
    ) -> i32;
    /// `sddl/mod.rs:8`.
    fn ConvertSidToStringSidW(sid: *mut c_void, text: *mut *mut u16) -> i32;
    /// `sddl/mod.rs:12`.
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        text: *const u16,
        revision: u32,
        descriptor: *mut *mut c_void,
        size: *mut u32,
    ) -> i32;
    /// `sddl/mod.rs:4`.
    fn ConvertSecurityDescriptorToStringSecurityDescriptorW(
        descriptor: *mut c_void,
        revision: u32,
        information: u32,
        text: *mut *mut u16,
        length: *mut u32,
    ) -> i32;
    /// `securitybaseapi/mod.rs:114`.
    fn GetSecurityDescriptorDacl(
        descriptor: *mut c_void,
        present: *mut i32,
        dacl: *mut *mut c_void,
        defaulted: *mut i32,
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

/// `path`'s UTF-16 units, where it holds no nul of its own.
fn units(path: &Path) -> Result<Vec<u16>, Refused> {
    let units: Vec<u16> = path.as_os_str().encode_wide().collect();
    if units.contains(&0) {
        return Err(refused(hresult(INVALID_NAME)));
    }
    Ok(units)
}

/// `path` as Windows takes it, ending in a nul.
fn wide(path: &Path) -> Result<Vec<u16>, Refused> {
    Ok(units(path)?.into_iter().chain(std::iter::once(0)).collect())
}

pub(crate) fn replace(new: &Path, over: &Path) -> Result<(), Refused> {
    let name = wide(new)?;
    // The rename takes the full path of the name it moves to.
    let target = units(&std::path::absolute(over).map_err(|error| io_refused(&error))?)?;
    // SAFETY: the name is nul-ended and lives for the call; no attributes, no template.
    let file = unsafe {
        CreateFileW(
            name.as_ptr(),
            DELETE | SYNCHRONIZE,
            SHARE_READ | SHARE_WRITE | SHARE_DELETE,
            null(),
            OPEN_EXISTING,
            0,
            null_mut(),
        )
    };
    if file == INVALID_HANDLE {
        return Err(last());
    }
    // SAFETY: Windows' own handle, just opened, owned here alone.
    let file = unsafe { OwnedHandle::from_raw_handle(file) };
    let at = std::mem::offset_of!(Rename, name);
    let name_bytes = target.len() * size_of::<u16>();
    let Ok(name_length) = u32::try_from(name_bytes) else {
        return Err(refused(hresult(INVALID_NAME)));
    };
    // The structure with its name from the name field's place, and a nul after it.
    let bytes = (at + name_bytes + size_of::<u16>()).max(size_of::<Rename>());
    let mut buffer = vec![0_u64; bytes.div_ceil(size_of::<u64>())];
    let information = buffer.as_mut_ptr();
    // SAFETY: the buffer is aligned for the structure and holds it, the name from its field's
    // place and a nul after it; the name's place is two-byte aligned, as the field is.
    unsafe {
        information.cast::<Rename>().write(Rename {
            flags: REPLACE_IF_EXISTS | POSIX_SEMANTICS,
            root: null_mut(),
            name_length,
            name: [0],
        });
        information
            .cast::<u16>()
            .add(at / size_of::<u16>())
            .copy_from_nonoverlapping(target.as_ptr(), target.len());
    }
    let size = u32::try_from(bytes).unwrap_or(0);
    // SAFETY: the handle is open; the buffer holds the structure and its name for the call.
    if unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            RENAME_INFO_EX,
            information.cast_const().cast(),
            size,
        )
    } == 0
    {
        return Err(last());
    }
    Ok(())
}

pub(crate) fn standing(file: &Path) -> io::Result<Standing> {
    let opened = OpenOptions::new()
        .access_mode(READ_ATTRIBUTES)
        .share_mode(SHARE_READ | SHARE_WRITE | SHARE_DELETE)
        .custom_flags(OPEN_NO_RECALL)
        .open(file)?;
    let basic = information::<Basic>(&opened)?;
    let standard = information::<Standard>(&opened)?;
    // FAT32 and some network shares number no file 128 bits wide, and refuse the class.
    let (volume, number) =
        information::<Id>(&opened).map_or((0, 0), |id| (id.volume, u128::from_le_bytes(id.file)));
    Ok(Standing {
        identity: Identity {
            volume,
            file: number,
            written: basic.written,
        },
        size: u64::try_from(standard.end).unwrap_or(0),
    })
}

/// What Windows reads of `file` into `T`.
fn information<T: Information>(file: &File) -> io::Result<T> {
    let mut read = std::mem::MaybeUninit::<T>::zeroed();
    let size =
        u32::try_from(size_of::<T>()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    // SAFETY: `file`'s handle is open for as long as the borrow, and `read` is `size` writable
    // bytes laid out as the class's structure.
    let done = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            T::CLASS,
            read.as_mut_ptr().cast(),
            size,
        )
    };
    if done == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the call succeeded, so Windows wrote the structure whole; its fields are integers,
    // for which every bit pattern is a value, and it began zeroed.
    Ok(unsafe { read.assume_init() })
}

pub(crate) fn open_shared(file: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ | SHARE_DELETE)
        .open(file)
}

fn io_refused(error: &io::Error) -> Refused {
    refused(
        error
            .raw_os_error()
            .map_or(-1, |code| hresult(code.cast_unsigned())),
    )
}

pub(crate) fn keep_to_her(folder: &Path) -> Result<(), Refused> {
    let wanted = Descriptor::of(&format!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;{})", user_sid()?))?;
    let name = wide(folder)?;
    let standing = Descriptor::on(&name)?;
    if same_list(&wanted.text()?, &standing.text()?) {
        return Ok(());
    }
    let dacl = wanted.dacl()?;
    // SAFETY: the name is nul-ended and lives for the call; the list lives with its descriptor.
    let set = unsafe {
        SetNamedSecurityInfoW(
            name.as_ptr(),
            FILE_OBJECT,
            DACL | PROTECTED_DACL,
            null(),
            null(),
            dacl,
            null(),
        )
    };
    if set != 0 {
        return Err(refused(hresult(set)));
    }
    Ok(())
}

/// Whether two lists' texts grant the same: the marks Windows adds to a list it has applied,
/// that its entries were inherited (`AI`) or asked to be (`AR`), are left out.
fn same_list(one: &str, other: &str) -> bool {
    normal(one) == normal(other)
}

fn normal(list: &str) -> String {
    match list.split_once('(') {
        Some((head, entries)) => format!("{}({entries}", head.replace("AI", "").replace("AR", "")),
        None => list.replace("AI", "").replace("AR", ""),
    }
}

/// A security descriptor Windows allocated, freed on drop.
pub(crate) struct Descriptor(*mut c_void);

impl Descriptor {
    /// The descriptor `sddl` states.
    pub(crate) fn of(sddl: &str) -> Result<Self, Refused> {
        let text: Vec<u16> = sddl.encode_utf16().chain(std::iter::once(0)).collect();
        let mut descriptor = null_mut();
        // SAFETY: the text is nul-ended and lives for the call, which writes a descriptor it
        // allocated, freed on drop.
        if unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                SDDL_REVISION,
                &raw mut descriptor,
                null_mut(),
            )
        } == 0
        {
            return Err(last());
        }
        Ok(Self(descriptor))
    }

    /// The descriptor holding the access list the file `name` stands under.
    fn on(name: &[u16]) -> Result<Self, Refused> {
        let mut descriptor = null_mut();
        // SAFETY: the name is nul-ended and lives for the call, which writes a descriptor it
        // allocated, freed on drop; the list's pointer is not kept.
        let read = unsafe {
            GetNamedSecurityInfoW(
                name.as_ptr(),
                FILE_OBJECT,
                DACL,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
                &raw mut descriptor,
            )
        };
        if read != 0 {
            return Err(refused(hresult(read)));
        }
        Ok(Self(descriptor))
    }

    /// The descriptor, for a call that takes one.
    pub(crate) fn as_ptr(&self) -> *mut c_void {
        self.0
    }

    /// The access list as text.
    fn text(&self) -> Result<String, Refused> {
        let mut text = null_mut();
        // SAFETY: the descriptor is live; the call writes a string it allocated, freed below.
        if unsafe {
            ConvertSecurityDescriptorToStringSecurityDescriptorW(
                self.0,
                SDDL_REVISION,
                DACL,
                &raw mut text,
                null_mut(),
            )
        } == 0
        {
            return Err(last());
        }
        // SAFETY: Windows answered a nul-ended string, live until freed below.
        let owned = unsafe { nul_ended(text) };
        // SAFETY: allocated by the call above for this string alone, and freed once.
        let _ = unsafe { LocalFree(text.cast()) };
        Ok(owned)
    }

    /// The access list it holds, which must be there: an absent or null list admits everyone.
    fn dacl(&self) -> Result<*const c_void, Refused> {
        let (mut present, mut defaulted) = (0_i32, 0_i32);
        let mut dacl = null_mut();
        // SAFETY: the descriptor is live; the list's pointer lives with it.
        if unsafe {
            GetSecurityDescriptorDacl(self.0, &raw mut present, &raw mut dacl, &raw mut defaulted)
        } == 0
        {
            return Err(last());
        }
        if present == 0 || dacl.is_null() {
            return Err(refused(hresult(INVALID_NAME)));
        }
        Ok(dacl.cast_const())
    }
}

impl Drop for Descriptor {
    fn drop(&mut self) {
        // SAFETY: allocated by Windows for this descriptor alone, and freed once.
        let _ = unsafe { LocalFree(self.0) };
    }
}

/// The text Windows answered at `text`, to its nul.
///
/// # Safety
///
/// `text` is a live, nul-ended string.
unsafe fn nul_ended(text: *const u16) -> String {
    let mut length = 0;
    // SAFETY: the string is nul-ended; it is read to its nul and no further.
    while unsafe { *text.add(length) } != 0 {
        length += 1;
    }
    // SAFETY: the `length` units before the nul are the string's.
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, length) })
}

/// The calling user's SID as text.
pub(crate) fn user_sid() -> Result<String, Refused> {
    let mut token = null_mut();
    // SAFETY: the process's own pseudo handle; the out-pointer is live for the call.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) } == 0 {
        return Err(last());
    }
    // SAFETY: Windows' own handle, just opened, owned here alone.
    let token = unsafe { OwnedHandle::from_raw_handle(token) };
    let mut needed = 0_u32;
    // SAFETY: the first call asks the size alone.
    let _ = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TOKEN_USER,
            null_mut(),
            0,
            &raw mut needed,
        )
    };
    // A `TOKEN_USER` begins with the SID's pointer; the buffer is aligned for it.
    let mut buffer = vec![0_u64; usize::try_from(needed).unwrap_or(0).div_ceil(8)];
    // SAFETY: the buffer holds the size the first call stated.
    if unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TOKEN_USER,
            buffer.as_mut_ptr().cast(),
            needed,
            &raw mut needed,
        )
    } == 0
    {
        return Err(last());
    }
    if buffer.is_empty() {
        return Err(refused(hresult(INVALID_NAME)));
    }
    // SAFETY: the buffer holds a `TOKEN_USER`, aligned for its first field, the SID's pointer,
    // which points into the buffer and lives with it past its use below.
    let sid = unsafe { buffer.as_ptr().cast::<*mut c_void>().read() };
    let mut text = null_mut();
    // SAFETY: the SID lives in the buffer; the call writes a string it allocated, freed below.
    if unsafe { ConvertSidToStringSidW(sid, &raw mut text) } == 0 {
        return Err(last());
    }
    // SAFETY: Windows answered a nul-ended string, live until freed below.
    let owned = unsafe { nul_ended(text) };
    // SAFETY: allocated by the call above for this string alone, and freed once.
    let _ = unsafe { LocalFree(text.cast()) };
    Ok(owned)
}
