//! Her known folders and her volume's free room, on Windows.
//!
//! Each declaration below cites the line of Microsoft's `windows-sys` it was read from: at the
//! commit of `windows-rs` that `Cargo.lock` names, `crates/libs/sys/src/Windows/Win32/`.

#![allow(
    unsafe_code,
    reason = "Windows names her known folders and her free room through its C interface alone"
)]

use std::ffi::{OsString, c_void};
use std::os::windows::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use crate::Refused;
use crate::found::Library;
use crate::refused::windows::{hresult, last, refused};

/// `shlobj_core/mod.rs:960`.
const CREATE: u32 = 32_768;
/// `winerror/mod.rs:3581`.
const PROC_NOT_FOUND: u32 = 127;

/// A GUID as Windows lays one out.
#[repr(C)]
pub(crate) struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

impl Guid {
    pub(crate) const fn of(value: u128) -> Self {
        let b = value.to_be_bytes();
        Self {
            data1: u32::from_be_bytes([b[0], b[1], b[2], b[3]]),
            data2: u16::from_be_bytes([b[4], b[5]]),
            data3: u16::from_be_bytes([b[6], b[7]]),
            data4: [b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]],
        }
    }
}

/// The known folders asked for, each by its identifier in `windows` 0.62.2's
/// `Win32/UI/Shell/mod.rs`, which `windows-sys` holds no constants for.
#[derive(Clone, Copy)]
pub(super) enum Known {
    /// `FOLDERID_UserProgramFiles`, `:8797`.
    Programs,
    /// `FOLDERID_Programs`, `:8741`.
    StartMenu,
    /// `FOLDERID_LocalAppData`, `:8711`.
    LocalData,
}

impl Known {
    const fn id(self) -> Guid {
        match self {
            Self::Programs => Guid::of(0x5cd7_aee2_2219_4a67_b85d_6c9c_e156_60cb),
            Self::StartMenu => Guid::of(0xa77f_5d77_2e2b_44c3_a6a2_aba6_0105_4a51),
            Self::LocalData => Guid::of(0xf1b3_2785_6fba_4fcf_9d55_7b8e_7f15_7091),
        }
    }
}

/// `shlobj_core/mod.rs:179`.
type KnownFolderPath =
    unsafe extern "system" fn(*const Guid, u32, *mut c_void, *mut *mut u16) -> i32;
/// `combaseapi/mod.rs:118`.
type TaskMemFree = unsafe extern "system" fn(*mut c_void);

#[link(name = "kernel32")]
unsafe extern "system" {
    /// `fileapi/mod.rs:80`.
    fn GetDiskFreeSpaceExW(
        folder: *const u16,
        free: *mut u64,
        total: *mut u64,
        all_free: *mut u64,
    ) -> i32;
}

/// The function `name` of `library`, given the type its declaration states.
macro_rules! found {
    ($library:expr, $name:literal, $kind:ty) => {
        $library
            .function($name)
            // SAFETY: the function's declaration, cited at its type, states this type.
            .map(|function| unsafe { std::mem::transmute::<unsafe extern "system" fn(), $kind>(function) })
            .ok_or_else(|| refused(hresult(PROC_NOT_FOUND)))
    };
}

pub(super) fn known(folder: Known) -> Result<PathBuf, Refused> {
    let shell32 = Library::system("shell32.dll").ok_or_else(last)?;
    let ole32 = Library::system("ole32.dll").ok_or_else(last)?;
    let path_of = found!(shell32, c"SHGetKnownFolderPath", KnownFolderPath)?;
    let free = found!(ole32, c"CoTaskMemFree", TaskMemFree)?;
    let id = folder.id();
    let mut path = null_mut();
    // SAFETY: the identifier lives for the call, which writes a path it allocated, freed below.
    let answer = unsafe { path_of(&raw const id, CREATE, null_mut(), &raw mut path) };
    if answer < 0 {
        return Err(refused(answer));
    }
    let mut length = 0;
    // SAFETY: Windows answered a nul-ended string; it is read to its nul and no further.
    while unsafe { *path.add(length) } != 0 {
        length += 1;
    }
    // SAFETY: the `length` units before the nul are the path's.
    let owned = OsString::from_wide(unsafe { std::slice::from_raw_parts(path, length) });
    // SAFETY: allocated by the call above with the COM allocator, and freed once.
    unsafe { free(path.cast()) };
    Ok(PathBuf::from(owned))
}

pub(super) fn free_room(folder: &Path) -> Result<u64, Refused> {
    let name: Vec<u16> = folder
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free = 0_u64;
    // SAFETY: the name is nul-ended and lives for the call; the totals not asked for are null.
    if unsafe { GetDiskFreeSpaceExW(name.as_ptr(), &raw mut free, null_mut(), null_mut()) } == 0 {
        return Err(last());
    }
    Ok(free)
}

/// `combaseapi/mod.rs:71`.
type InitializeEx = unsafe extern "system" fn(*mut c_void, u32) -> i32;
/// `combaseapi/mod.rs:122`.
type Uninitialize = unsafe extern "system" fn();
/// `combaseapi/mod.rs:16`.
type CreateInstance =
    unsafe extern "system" fn(*const Guid, *mut c_void, u32, *const Guid, *mut *mut c_void) -> i32;
/// `combaseapi/mod.rs:116`.
type TaskMemAlloc = unsafe extern "system" fn(usize) -> *mut c_void;
/// `shared/mod.rs:253`.
type VariantClear = unsafe extern "system" fn(*mut PropVariant) -> i32;

/// `objbase/mod.rs:86`.
const APARTMENT_THREADED: u32 = 2;
/// `wtypesbase/mod.rs:60`.
const INPROC_SERVER: u32 = 1;
/// `wtypes/mod.rs:327`.
const LPWSTR: u16 = 31;
/// `coml2api/mod.rs:61`.
const READ: u32 = 0;
/// `winerror/mod.rs:6146`: COM stands on this thread already, in another mode, and is used as it
/// stands.
const CHANGED_MODE: i32 = 0x8001_0106_u32.cast_signed();
/// The longest path read from an entry.
const LONGEST_PATH: usize = 32_768;
/// `ShellLink`, `windows` 0.62.2 `Win32/UI/Shell/mod.rs:56159`.
static SHELL_LINK: Guid = Guid::of(0x0002_1401_0000_0000_c000_0000_0000_0046);
/// `IShellLinkW`, `Win32/UI/Shell/mod.rs:39947`.
static ISHELL_LINK: Guid = Guid::of(0x0002_14f9_0000_0000_c000_0000_0000_0046);
/// `IPropertyStore`, `Win32/UI/Shell/PropertiesSystem/mod.rs:2443`.
const IPROPERTY_STORE: Guid = Guid::of(0x886d_8eeb_8cf2_4446_8d02_cdba_1dbd_cf99);
/// `IPersistFile`, `Win32/System/Com/mod.rs:7169`.
const IPERSIST_FILE: Guid = Guid::of(0x0000_010b_0000_0000_c000_0000_0000_0046);

/// `PROPERTYKEY`.
#[repr(C)]
struct PropertyKey {
    format: Guid,
    id: u32,
}

/// `PKEY_AppUserModel_ID`, `windows` 0.62.2 `Win32/Storage/EnhancedStorage/mod.rs:863`.
static APP_USER_MODEL_ID: PropertyKey = PropertyKey {
    format: Guid::of(0x9f4c_2855_9f79_4b39_a8d0_e1d4_2de1_d5f3),
    id: 5,
};

/// `PKEY_AppUserModel_RelaunchCommand`, beside it: what starts the program from a window's button.
static RELAUNCH_COMMAND: PropertyKey = PropertyKey {
    format: Guid::of(0x9f4c_2855_9f79_4b39_a8d0_e1d4_2de1_d5f3),
    id: 2,
};
/// `PKEY_AppUserModel_RelaunchDisplayNameResource`, beside it: what the program is called there.
static RELAUNCH_NAME: PropertyKey = PropertyKey {
    format: Guid::of(0x9f4c_2855_9f79_4b39_a8d0_e1d4_2de1_d5f3),
    id: 4,
};

/// `shellapi/mod.rs`, `SHGetPropertyStoreForWindow`.
type PropertyStoreForWindow =
    unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32;

/// `PROPVARIANT`: its kind, three reserved words, and its value, here a text's pointer.
#[repr(C)]
struct PropVariant {
    kind: u16,
    reserved: [u16; 3],
    text: *mut u16,
    rest: usize,
}

type QueryInterface = unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32;
type Release = unsafe extern "system" fn(*mut c_void) -> u32;
type SetText = unsafe extern "system" fn(*mut c_void, *const u16) -> i32;

/// `IUnknown`'s three calls, which every interface's table begins with.
#[repr(C)]
struct Unknown {
    query_interface: QueryInterface,
    add_ref: usize,
    release: Release,
}

/// `IShellLinkW`'s table, `windows` 0.62.2 `Win32/UI/Shell/mod.rs:40039`, in its order; the calls not
/// made are held as words.
#[repr(C)]
struct ShellLinkTable {
    unknown: Unknown,
    get_path: unsafe extern "system" fn(*mut c_void, *mut u16, i32, *mut c_void, u32) -> i32,
    get_id_list: usize,
    set_id_list: usize,
    get_description: usize,
    set_description: SetText,
    get_working_directory: usize,
    set_working_directory: SetText,
    get_arguments: usize,
    set_arguments: SetText,
    get_hotkey: usize,
    set_hotkey: usize,
    get_show_cmd: usize,
    set_show_cmd: usize,
    get_icon_location: usize,
    set_icon_location: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32,
    set_relative_path: usize,
    resolve: usize,
    set_path: SetText,
}

/// `IPropertyStore`'s table, `Win32/UI/Shell/PropertiesSystem/mod.rs:2472`.
#[repr(C)]
struct PropertyStoreTable {
    unknown: Unknown,
    get_count: usize,
    get_at: usize,
    get_value: unsafe extern "system" fn(*mut c_void, *const PropertyKey, *mut PropVariant) -> i32,
    set_value:
        unsafe extern "system" fn(*mut c_void, *const PropertyKey, *const PropVariant) -> i32,
    commit: unsafe extern "system" fn(*mut c_void) -> i32,
}

/// `IPersistFile`'s table, `Win32/System/Com/mod.rs:7208`, after `IPersist`'s (`:7141`).
#[repr(C)]
struct PersistFileTable {
    unknown: Unknown,
    get_class_id: usize,
    is_dirty: usize,
    load: unsafe extern "system" fn(*mut c_void, *const u16, u32) -> i32,
    save: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32,
}

/// A COM object's interface, released on drop.
struct Interface<T>(*mut *const T);

impl<T> Interface<T> {
    /// The interface's table.
    fn table(&self) -> &T {
        // SAFETY: the object is live while this holds its reference; its first word is its table.
        unsafe { &**self.0 }
    }

    fn this(&self) -> *mut c_void {
        self.0.cast()
    }

    fn unknown(&self) -> &Unknown {
        // SAFETY: every interface's table begins with `IUnknown`'s.
        unsafe { &*(*self.0).cast::<Unknown>() }
    }

    /// The object's interface `id`, given its table's type.
    fn query<U>(&self, id: &Guid) -> Result<Interface<U>, Refused> {
        let mut other = null_mut();
        // SAFETY: the object is live; the call writes an interface it added a reference to.
        let answer = unsafe { (self.unknown().query_interface)(self.this(), id, &raw mut other) };
        if answer < 0 || other.is_null() {
            return Err(refused(answer));
        }
        Ok(Interface(other.cast()))
    }
}

impl<T> Drop for Interface<T> {
    fn drop(&mut self) {
        // SAFETY: the reference this holds, let go once.
        let _ = unsafe { (self.unknown().release)(self.this()) };
    }
}

/// ole32's calls a Start entry needs, with COM started on this thread while they are held.
struct Com {
    create: CreateInstance,
    alloc: TaskMemAlloc,
    clear: VariantClear,
    uninitialize: Option<Uninitialize>,
    _ole32: Library,
}

impl Com {
    fn started() -> Result<Self, Refused> {
        let ole32 = Library::system("ole32.dll").ok_or_else(last)?;
        let initialize = found!(ole32, c"CoInitializeEx", InitializeEx)?;
        // Its type is the found function's own: it takes nothing and answers nothing.
        let uninitialize: Uninitialize = ole32
            .function(c"CoUninitialize")
            .ok_or_else(|| refused(hresult(PROC_NOT_FOUND)))?;
        // SAFETY: no reserved pointer; COM is stopped on drop only where this call started it.
        let started = unsafe { initialize(null_mut(), APARTMENT_THREADED) };
        if started < 0 && started != CHANGED_MODE {
            return Err(refused(started));
        }
        Ok(Self {
            create: found!(ole32, c"CoCreateInstance", CreateInstance)?,
            alloc: found!(ole32, c"CoTaskMemAlloc", TaskMemAlloc)?,
            clear: found!(ole32, c"PropVariantClear", VariantClear)?,
            uninitialize: (started >= 0).then_some(uninitialize),
            _ole32: ole32,
        })
    }

    fn shell_link(&self) -> Result<Interface<ShellLinkTable>, Refused> {
        self.made(&SHELL_LINK, &ISHELL_LINK)
    }

    /// An object of `class`, by its interface `id`, given that interface's table's type.
    fn made<T>(&self, class: &Guid, id: &Guid) -> Result<Interface<T>, Refused> {
        let mut made = null_mut();
        // SAFETY: the identifiers live for the call, which writes an interface it made.
        let answer = unsafe { (self.create)(class, null_mut(), INPROC_SERVER, id, &raw mut made) };
        if answer < 0 || made.is_null() {
            return Err(refused(answer));
        }
        Ok(Interface(made.cast()))
    }

    /// Sets `key` of `store` to `text`.
    fn set_text(
        &self,
        store: &Interface<PropertyStoreTable>,
        key: &PropertyKey,
        text: &str,
    ) -> Result<(), Refused> {
        let text = text_of(text);
        let bytes = text.len() * size_of::<u16>();
        // SAFETY: the allocator's own memory, freed by `PropVariantClear` below, as the value's owner.
        let copy = unsafe { (self.alloc)(bytes) }.cast::<u16>();
        if copy.is_null() {
            return Err(last());
        }
        // SAFETY: the copy holds the text's units, its nul included.
        unsafe { copy.copy_from_nonoverlapping(text.as_ptr(), text.len()) };
        let mut value = PropVariant {
            kind: LPWSTR,
            reserved: [0; 3],
            text: copy,
            rest: 0,
        };
        // SAFETY: the store is live; the key and the value live for the call, which copies the value.
        let set = unsafe { (store.table().set_value)(store.this(), key, &raw const value) };
        // SAFETY: the value holds the text the allocator gave, freed once.
        let _ = unsafe { (self.clear)(&raw mut value) };
        done(set)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if let Some(uninitialize) = self.uninitialize {
            // SAFETY: COM was started on this thread by `started`, and is stopped once.
            unsafe { uninitialize() };
        }
    }
}

fn nul_ended(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn text_of(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn done(answer: i32) -> Result<(), Refused> {
    if answer < 0 {
        Err(refused(answer))
    } else {
        Ok(())
    }
}

pub(super) fn write_start_entry(at: &Path, entry: &super::StartEntry) -> Result<(), Refused> {
    let com = Com::started()?;
    let link = com.shell_link()?;
    let (program, folder) = (nul_ended(&entry.program), nul_ended(&entry.folder));
    let description = text_of(&entry.description);
    let table = link.table();
    // SAFETY: the link is live; each text is nul-ended and lives for its call.
    unsafe {
        done((table.set_path)(link.this(), program.as_ptr()))?;
        done((table.set_working_directory)(link.this(), folder.as_ptr()))?;
        done((table.set_description)(link.this(), description.as_ptr()))?;
    }
    let store = link.query::<PropertyStoreTable>(&IPROPERTY_STORE)?;
    com.set_text(&store, &APP_USER_MODEL_ID, &entry.identity)?;
    // SAFETY: the store is live.
    done(unsafe { (store.table().commit)(store.this()) })?;
    let file = link.query::<PersistFileTable>(&IPERSIST_FILE)?;
    let at = nul_ended(at);
    // SAFETY: the file interface is live; the path is nul-ended and lives for the call.
    done(unsafe { (file.table().save)(file.this(), at.as_ptr(), 1) })?;
    drop((file, store, link));
    drop(com);
    Ok(())
}

/// `DestinationList`, `windows` 0.62.2 `Win32/UI/Shell/mod.rs`.
static DESTINATION_LIST: Guid = Guid::of(0x77f1_0cf0_3db5_4966_b520_b7c5_4fd3_5ed6);
/// `ICustomDestinationList`.
static ICUSTOM_DESTINATION_LIST: Guid = Guid::of(0x6332_debf_87b5_4670_90c0_5e57_b408_a49e);
/// `EnumerableObjectCollection`.
static OBJECT_COLLECTION: Guid = Guid::of(0x2d34_68c1_36a7_43b6_ac24_d3f0_2fd9_607a);
/// `IObjectCollection`.
static IOBJECT_COLLECTION: Guid = Guid::of(0x5632_b1a4_e38a_400a_928a_d4cd_6323_0295);
/// `IObjectArray`.
static IOBJECT_ARRAY: Guid = Guid::of(0x92ca_9dcd_5622_4bba_a805_5e9f_541b_d8c9);

/// `PKEY_Title`, `Win32/Storage/EnhancedStorage/mod.rs`: what a task is called in the list.
static TITLE: PropertyKey = PropertyKey {
    format: Guid::of(0xf29f_85e0_4ff9_1068_ab91_0800_2b27_b3d9),
    id: 2,
};

/// `ICustomDestinationList`'s table, in its order; the calls not made are held as words.
#[repr(C)]
struct DestinationListTable {
    unknown: Unknown,
    set_app_id: SetText,
    begin_list:
        unsafe extern "system" fn(*mut c_void, *mut u32, *const Guid, *mut *mut c_void) -> i32,
    append_category: usize,
    append_known_category: usize,
    add_user_tasks: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32,
    commit_list: unsafe extern "system" fn(*mut c_void) -> i32,
    get_removed_destinations: usize,
    delete_list: SetText,
    abort_list: usize,
}

/// `IObjectCollection`'s table, after `IObjectArray`'s two calls.
#[repr(C)]
struct ObjectCollectionTable {
    unknown: Unknown,
    get_count: usize,
    get_at: usize,
    add_object: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32,
    add_from_array: usize,
    remove_object_at: usize,
    clear: usize,
}

/// A table of which only `IUnknown`'s calls are made.
#[repr(C)]
struct UnknownTable {
    unknown: Unknown,
}

pub(super) fn write_tasks(
    identity: &str,
    program: &Path,
    tasks: &[super::Task],
) -> Result<(), Refused> {
    let com = Com::started()?;
    let list = com.made::<DestinationListTable>(&DESTINATION_LIST, &ICUSTOM_DESTINATION_LIST)?;
    let identity = text_of(identity);
    // SAFETY: the list is live; the identity is nul-ended and lives for the call.
    done(unsafe { (list.table().set_app_id)(list.this(), identity.as_ptr()) })?;
    if tasks.is_empty() {
        // SAFETY: as above. A program with no list has none to take away, which is no refusal.
        let _ = unsafe { (list.table().delete_list)(list.this(), identity.as_ptr()) };
        return Ok(());
    }
    let (mut slots, mut removed) = (0_u32, null_mut());
    // SAFETY: the list is live; the call writes how many it shows and what she removed from it.
    done(unsafe {
        (list.table().begin_list)(
            list.this(),
            &raw mut slots,
            &raw const IOBJECT_ARRAY,
            &raw mut removed,
        )
    })?;
    if !removed.is_null() {
        drop(Interface::<UnknownTable>(removed.cast()));
    }
    let collection = com.made::<ObjectCollectionTable>(&OBJECT_COLLECTION, &IOBJECT_COLLECTION)?;
    let program = nul_ended(program);
    for task in tasks {
        let link = com.shell_link()?;
        let argument = text_of(&task.argument);
        // SAFETY: the link is live; each text is nul-ended and lives for its call.
        unsafe {
            done((link.table().set_path)(link.this(), program.as_ptr()))?;
            done((link.table().set_arguments)(link.this(), argument.as_ptr()))?;
            done((link.table().set_icon_location)(
                link.this(),
                program.as_ptr(),
                0,
            ))?;
        }
        let store = link.query::<PropertyStoreTable>(&IPROPERTY_STORE)?;
        com.set_text(&store, &TITLE, &task.words)?;
        // SAFETY: the store is live.
        done(unsafe { (store.table().commit)(store.this()) })?;
        // SAFETY: both are live; the collection adds a reference to the link it is given.
        done(unsafe { (collection.table().add_object)(collection.this(), link.this()) })?;
    }
    // SAFETY: both are live for the calls; an object collection is an object array.
    unsafe {
        done((list.table().add_user_tasks)(
            list.this(),
            collection.this(),
        ))?;
        done((list.table().commit_list)(list.this()))?;
    }
    drop((collection, list));
    drop(com);
    Ok(())
}

pub(super) fn name_window(
    window: isize,
    identity: &str,
    program: &Path,
    name: &str,
) -> Result<(), Refused> {
    let shell32 = Library::system("shell32.dll").ok_or_else(last)?;
    let store_of = found!(
        shell32,
        c"SHGetPropertyStoreForWindow",
        PropertyStoreForWindow
    )?;
    let com = Com::started()?;
    let mut store = null_mut();
    // SAFETY: the identifier lives for the call, which writes an interface it added a reference
    // to; a window that has gone is refused.
    let answer = unsafe {
        store_of(
            std::ptr::with_exposed_provenance_mut(window.cast_unsigned()),
            &IPROPERTY_STORE,
            &raw mut store,
        )
    };
    if answer < 0 || store.is_null() {
        return Err(refused(answer));
    }
    let store = Interface::<PropertyStoreTable>(store.cast());
    let command = format!("\"{}\"", program.display());
    com.set_text(&store, &RELAUNCH_COMMAND, &command)?;
    com.set_text(&store, &RELAUNCH_NAME, name)?;
    // Windows reads the other two as the identity is set.
    com.set_text(&store, &APP_USER_MODEL_ID, identity)?;
    drop(store);
    drop(com);
    Ok(())
}

pub(super) fn read_start_entry(at: &Path) -> Result<super::StartTarget, Refused> {
    let com = Com::started()?;
    let link = com.shell_link()?;
    let file = link.query::<PersistFileTable>(&IPERSIST_FILE)?;
    let at = nul_ended(at);
    // SAFETY: the file interface is live; the path is nul-ended and lives for the call.
    done(unsafe { (file.table().load)(file.this(), at.as_ptr(), READ) })?;
    let mut path = vec![0_u16; LONGEST_PATH];
    // SAFETY: the link is live; the buffer holds the length given; no find data is asked for.
    done(unsafe {
        (link.table().get_path)(
            link.this(),
            path.as_mut_ptr(),
            i32::try_from(path.len()).unwrap_or(i32::MAX),
            null_mut(),
            0,
        )
    })?;
    let length = path
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(path.len());
    let program = PathBuf::from(OsString::from_wide(path.get(..length).unwrap_or_default()));
    let store = link.query::<PropertyStoreTable>(&IPROPERTY_STORE)?;
    let mut value = PropVariant {
        kind: 0,
        reserved: [0; 3],
        text: null_mut(),
        rest: 0,
    };
    // SAFETY: the store is live; the call writes a value this owns, cleared below.
    let read = unsafe {
        (store.table().get_value)(store.this(), &raw const APP_USER_MODEL_ID, &raw mut value)
    };
    let identity = (read >= 0 && value.kind == LPWSTR && !value.text.is_null()).then(|| {
        let mut units = 0;
        // SAFETY: a text value is nul-ended; it is read to its nul and no further.
        while unsafe { *value.text.add(units) } != 0 {
            units += 1;
        }
        // SAFETY: the `units` before the nul are the text's.
        String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(value.text, units) })
    });
    // SAFETY: the value Windows wrote, cleared once.
    let _ = unsafe { (com.clear)(&raw mut value) };
    drop((store, file, link));
    drop(com);
    Ok(super::StartTarget { program, identity })
}
