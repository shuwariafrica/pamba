//! The dialog drawn from Windows' own controls: a static text for each run of words, a button for
//! each press, Common Controls 6's link and bar, in a modal dialog of user32's, so that a screen
//! reader and Voice Access read and press each as what it is. It loads Windows' own libraries
//! alone, from the system folder, so it stands when the program's own interface is what ended.
//!
//! Each declaration below cites the line of Microsoft's `windows-sys` it was read from: at the
//! commit of `windows-rs` that `Cargo.lock` names, `crates/libs/sys/src/Windows/Win32/`.

#![allow(
    unsafe_code,
    reason = "Windows draws its own controls through its C interface alone, and nothing safe beneath this crate offers it"
)]

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::atomic::Ordering;

use super::{Choice, Chosen, Progress, Set, Told, Tone, UNCHANGED, Working, copied, footer_markup};
use crate::Refused;
use crate::found::Library;
use crate::refused::windows::{hresult, last, refused};

type Window = *mut c_void;
type Handle = *mut c_void;

/// `winuser/mod.rs:6850`.
const WS_POPUP: u32 = 0x8000_0000;
/// `winuser/mod.rs:6807`.
const WS_CAPTION: u32 = 0x00C0_0000;
/// `winuser/mod.rs:6853`.
const WS_SYSMENU: u32 = 0x0008_0000;
/// `winuser/mod.rs:6808`.
const WS_CHILD: u32 = 0x4000_0000;
/// `winuser/mod.rs:6858`.
const WS_VISIBLE: u32 = 0x1000_0000;
/// `winuser/mod.rs:6854`.
const WS_TABSTOP: u32 = 0x0001_0000;
/// `winuser/mod.rs:2250`: the dialog comes to the front, as it has no owner to stand over.
const DS_SETFOREGROUND: u32 = 512;
/// `winuser/mod.rs:6815`: a button on the taskbar, as it has no owner.
const WS_EX_APPWINDOW: u32 = 0x0004_0000;
/// `winuser/mod.rs:1672`.
const BS_PUSHBUTTON: u32 = 0;
/// `winuser/mod.rs:1662`.
const BS_DEFPUSHBUTTON: u32 = 1;
/// `winuser/mod.rs:5732`: `&` shows as written.
const SS_NOPREFIX: u32 = 128;
/// `winuser/mod.rs:5720`: a long word breaks where it must, as in an edit control.
const SS_EDITCONTROL: u32 = 8192;
/// `winuser/mod.rs:6560`.
const WM_INITDIALOG: u32 = 272;
/// `winuser/mod.rs:6483`.
const WM_COMMAND: u32 = 273;
/// `winuser/mod.rs:6634`.
const WM_NOTIFY: u32 = 78;
/// `winuser/mod.rs:6705`.
const WM_TIMER: u32 = 275;
/// `winuser/mod.rs:6482`: Alt+F4 and the close box.
const WM_CLOSE: u32 = 16;
/// `winuser/mod.rs:6506`.
const WM_DPICHANGED: u32 = 736;
/// `winuser/mod.rs:6695`.
const WM_SYSCOLORCHANGE: u32 = 21;
/// `winuser/mod.rs:4981`.
const RDW_INVALIDATE: u32 = 1;
/// `winuser/mod.rs:4977`.
const RDW_ERASE: u32 = 4;
/// `winuser/mod.rs:4976`.
const RDW_ALLCHILDREN: u32 = 128;
/// `winuser/mod.rs:4979`.
const RDW_FRAME: u32 = 1024;
/// `winuser/mod.rs:6568`.
const WM_KEYDOWN: u32 = 256;
/// `winuser/mod.rs:6373`: what the modal dialog's own loop hears before it dispatches.
const WH_MSGFILTER: i32 = -1;
/// `winuser/mod.rs:4121`.
const MSGF_DIALOGBOX: i32 = 0;
/// `winuser/mod.rs:6140`.
const VK_CONTROL: i32 = 17;
/// `winuser/mod.rs:6311`, as a key message's parameter carries it.
const VK_TAB: usize = 9;
/// `winuser/mod.rs:1807`.
const CF_UNICODETEXT: u32 = 13;
/// `winbase/mod.rs:1954`.
const GMEM_MOVEABLE: u32 = 2;
/// `winuser/mod.rs:6679`.
const WM_SETFONT: u32 = 48;
/// `winuser/mod.rs:6681`.
const WM_SETICON: u32 = 128;
/// `winuser/mod.rs:2180`.
const DM_SETDEFID: u32 = 1025;
/// `winuser/mod.rs:6637`.
const WM_PAINT: u32 = 15;
/// `winuser/mod.rs:6464`.
const WM_ACTIVATE: u32 = 6;
/// `winuser/mod.rs:6678`.
const WM_SETFOCUS: u32 = 7;
/// `winuser/mod.rs:6501`.
const WM_DESTROY: u32 = 2;
/// `winuser/mod.rs:6346`.
const WA_INACTIVE: usize = 0;
/// `winuser/mod.rs:2138`.
const DI_NORMAL: u32 = 3;
/// `winuser/mod.rs:2437`.
const EVENT_OBJECT_LIVEREGIONCHANGED: u32 = 32793;
/// `winuser/mod.rs:4290`.
const OBJID_CLIENT: i32 = -4;
/// `winuser/mod.rs:1816`.
const CHILDID_SELF: i32 = 0;
/// `objbase/mod.rs:86`.
const COINIT_APARTMENTTHREADED: u32 = 2;
/// `wtypesbase/mod.rs:60`.
const CLSCTX_INPROC_SERVER: u32 = 1;
/// `winerror/mod.rs:6146`: COM already started on this thread in another apartment, which serves.
const RPC_E_CHANGED_MODE: i32 = 0x8001_0106_u32.cast_signed();
/// `wtypes/mod.rs:320`.
const VT_I4: u16 = 3;
/// `uiautomationcore/mod.rs:107`: a change said once the reader is free, never cutting it off.
const POLITE: u32 = 1;
/// `CLSID_AccPropServices`, `oleacc/mod.rs:44`.
static PROPERTY_SERVICES: Guid = Guid::of(0xb5f8_350b_0548_48b1_a6ee_88bd_00b4_a5e7);
/// `IID_IAccPropServices`, `oleacc/mod.rs:67`.
static IPROPERTY_SERVICES: Guid = Guid::of(0x6e26_e776_04f0_495d_80e4_3330_352e_3169);
/// `LiveSetting_Property_GUID`, `uiautomationcoreapi/mod.rs:383`.
static LIVE_SETTING: Guid = Guid::of(0xc12b_cd8e_2a8e_4950_8ae7_3625_111d_58eb);
/// `winuser/mod.rs:5535`.
const SPI_GETNONCLIENTMETRICS: u32 = 41;
/// `winuser/mod.rs:2718`.
const GWL_STYLE: i32 = -16;
/// `winuser/mod.rs:2710`.
const GWLP_USERDATA: i32 = -21;
/// `winuser/mod.rs:5816`.
const SWP_NOZORDER: u32 = 4;
/// `winuser/mod.rs:5807`.
const SWP_NOACTIVATE: u32 = 16;
/// `winuser/mod.rs:5820`.
const SW_HIDE: i32 = 0;
/// `winuser/mod.rs:5832`.
const SW_SHOW: i32 = 5;
/// `winuser/mod.rs:3998`.
const MONITOR_DEFAULTTONEAREST: u32 = 2;
/// `winuser/mod.rs:5335`.
const SM_CXSMICON: i32 = 49;
/// `winuser/mod.rs:5321`.
const SM_CXICON: i32 = 11;
/// `winuser/mod.rs:3065`: Escape's command, which the dialog also takes from its close box.
const IDCANCEL: usize = 2;
/// `winuser/mod.rs:3060`.
const ICON_SMALL: usize = 0;
/// `winuser/mod.rs:3059`.
const ICON_BIG: usize = 1;
/// `winuser/mod.rs:2254`.
const DT_CALCRECT: u32 = 1024;
/// `winuser/mod.rs:2275`.
const DT_WORDBREAK: u32 = 16;
/// `winuser/mod.rs:2266`.
const DT_NOPREFIX: u32 = 2048;
/// `winuser/mod.rs:2256`.
const DT_EDITCONTROL: u32 = 8192;
/// `winuser/mod.rs:2258`.
const DT_EXPANDTABS: u32 = 64;
/// `winuser/mod.rs:2036`: the dialog lays itself out again at a new scale, not Windows.
const DDC_DISABLE_ALL: i32 = 1;
/// `winuser/mod.rs:3098`.
const IDI_ERROR: usize = 32513;
/// `winuser/mod.rs:3104`.
const IDI_WARNING: usize = 32515;
/// `winuser/mod.rs:3101`.
const IDI_INFORMATION: usize = 32516;
/// `windef/mod.rs:18`.
const PER_MONITOR_AWARE_V2: isize = -4;
/// `commctrl/mod.rs:3019`.
const NM_CLICK: u32 = 0xFFFF_FFFE;
/// `commctrl/mod.rs:3037`.
const NM_RETURN: u32 = 0xFFFF_FFFC;
/// `commctrl/mod.rs:3058`.
const PBM_SETRANGE32: u32 = 1030;
/// `commctrl/mod.rs:3056`.
const PBM_SETPOS: u32 = 1026;
/// `commctrl/mod.rs:3055`.
const PBM_SETMARQUEE: u32 = 1034;
/// `commctrl/mod.rs:3071`.
const PBS_MARQUEE: isize = 8;
/// `commctrl/mod.rs:930`.
const LM_GETIDEALHEIGHT: u32 = 1793;
/// `commctrl/mod.rs:772`.
const ICC_LINK_CLASS: u32 = 32768;
/// `commctrl/mod.rs:776`.
const ICC_PROGRESS_CLASS: u32 = 32;
/// `commctrl/mod.rs:777`.
const ICC_STANDARD_CLASSES: u32 = 16384;
/// `winerror/mod.rs:3581`.
const PROC_NOT_FOUND: u32 = 127;

/// The link's control.
const LINK: usize = 900;
/// The timer that brings a progress dialog to its work.
const KEEPING: usize = 1;

/// `RECT` (`windef/mod.rs:206`).
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

/// `LOGFONTW` (`wingdi/mod.rs:4010`).
#[repr(C)]
#[derive(Clone, Copy)]
struct LogFont {
    height: i32,
    width: i32,
    escapement: i32,
    orientation: i32,
    weight: i32,
    italic: u8,
    underline: u8,
    strike_out: u8,
    char_set: u8,
    out_precision: u8,
    clip_precision: u8,
    quality: u8,
    pitch_and_family: u8,
    face: [u16; 32],
}

/// `NONCLIENTMETRICSW` (`winuser/mod.rs:4241`).
#[repr(C)]
#[derive(Clone, Copy)]
struct NonClientMetrics {
    size: u32,
    border_width: i32,
    scroll_width: i32,
    scroll_height: i32,
    caption_width: i32,
    caption_height: i32,
    caption_font: LogFont,
    small_caption_width: i32,
    small_caption_height: i32,
    small_caption_font: LogFont,
    menu_width: i32,
    menu_height: i32,
    menu_font: LogFont,
    status_font: LogFont,
    message_font: LogFont,
    padded_border_width: i32,
}

/// `MONITORINFO` (`winuser/mod.rs:3963`).
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct MonitorInfo {
    size: u32,
    monitor: Rect,
    work: Rect,
    flags: u32,
}

/// `INITCOMMONCONTROLSEX` (`commctrl/mod.rs:872`).
#[repr(C)]
struct InitControls {
    size: u32,
    classes: u32,
}

/// `NMHDR` (`winuser/mod.rs:4210`).
#[repr(C)]
struct Notified {
    from: Window,
    id: usize,
    code: u32,
}

/// `DLGTEMPLATE` (`winuser/mod.rs:2167`), packed as Windows packs it.
#[repr(C, packed(2))]
struct Template {
    style: u32,
    extended: u32,
    items: u16,
    x: i16,
    y: i16,
    cx: i16,
    cy: i16,
}

/// `PAINTSTRUCT` (`winuser/mod.rs:4342`).
#[repr(C)]
struct Paint {
    context: Handle,
    erase: i32,
    area: Rect,
    restore: i32,
    including: i32,
    reserved: [u8; 32],
}

/// A GUID as Windows lays one out.
#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

impl Guid {
    const fn of(value: u128) -> Self {
        let b = value.to_be_bytes();
        Self {
            data1: u32::from_be_bytes([b[0], b[1], b[2], b[3]]),
            data2: u16::from_be_bytes([b[4], b[5]]),
            data3: u16::from_be_bytes([b[6], b[7]]),
            data4: [b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]],
        }
    }
}

/// `VARIANT` (`oaidl/mod.rs`) holding a `VT_I4`: its type, three reserved words, then the union,
/// whose first four bytes are the number, sized and aligned as the 64-bit union is.
#[repr(C)]
struct Variant {
    kind: u16,
    reserved: [u16; 3],
    value: u64,
    rest: u64,
}

/// `IAccPropServices`' table (`windows`' `oleacc/mod.rs:304`), after `IUnknown`'s; a method this
/// dialog never calls is a word.
#[repr(C)]
struct PropertyServicesTable {
    query_interface: usize,
    add_ref: usize,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    set_prop_value: usize,
    set_prop_server: usize,
    clear_props: usize,
    set_hwnd_prop: unsafe extern "system" fn(*mut c_void, Window, u32, u32, Guid, Variant) -> i32,
    set_hwnd_prop_str: usize,
    set_hwnd_prop_server: usize,
    clear_hwnd_props:
        unsafe extern "system" fn(*mut c_void, Window, u32, u32, *const Guid, i32) -> i32,
}

/// `CoInitializeEx` (`combaseapi/mod.rs:71`).
type InitializeEx = unsafe extern "system" fn(*mut c_void, u32) -> i32;
/// `CoCreateInstance` (`combaseapi/mod.rs:16`).
type CreateInstance =
    unsafe extern "system" fn(*const Guid, *mut c_void, u32, *const Guid, *mut *mut c_void) -> i32;
/// `CoUninitialize` (`combaseapi/mod.rs:122`).
type Uninitialize = unsafe extern "system" fn();

/// Windows' accessibility service, which marks the progress dialog's words as a polite live
/// region, with COM started on the dialog's thread while it is held. A dialog shown where the
/// service cannot be had is shown all the same, its changes unsaid.
struct Annotations {
    services: *mut *const PropertyServicesTable,
    uninitialize: Option<Uninitialize>,
    _ole32: Library,
}

impl Annotations {
    fn started() -> Option<Self> {
        let ole32 = Library::system("ole32.dll")?;
        // SAFETY: each type is the one its declaration, cited at the type, states.
        let (initialize, create, uninitialize) = unsafe {
            (
                found::<InitializeEx>(&ole32, c"CoInitializeEx").ok()?,
                found::<CreateInstance>(&ole32, c"CoCreateInstance").ok()?,
                found::<Uninitialize>(&ole32, c"CoUninitialize").ok()?,
            )
        };
        // SAFETY: no reserved pointer; COM is stopped on drop only where this call started it.
        let started = unsafe { initialize(null_mut(), COINIT_APARTMENTTHREADED) };
        if started < 0 && started != RPC_E_CHANGED_MODE {
            return None;
        }
        let uninitialize = (started >= 0).then_some(uninitialize);
        let mut services = null_mut();
        // SAFETY: the identifiers live for the call, which writes an interface it made.
        let made = unsafe {
            create(
                &raw const PROPERTY_SERVICES,
                null_mut(),
                CLSCTX_INPROC_SERVER,
                &raw const IPROPERTY_SERVICES,
                &raw mut services,
            )
        };
        let annotations = Self {
            services: services.cast(),
            uninitialize,
            _ole32: ole32,
        };
        (made >= 0 && !services.is_null()).then_some(annotations)
    }

    fn table(&self) -> &PropertyServicesTable {
        // SAFETY: the object is live while this holds its reference; its first word is its table.
        unsafe { &**self.services }
    }

    /// Marks `words` as a polite live region, whose changes a screen reader says once it is free.
    fn live(&self, words: Window) {
        let polite = Variant {
            kind: VT_I4,
            reserved: [0; 3],
            value: u64::from(POLITE),
            rest: 0,
        };
        // SAFETY: a live window of this dialog; the identifier and the value are passed by value.
        unsafe {
            (self.table().set_hwnd_prop)(
                self.services.cast(),
                words,
                OBJID_CLIENT.cast_unsigned(),
                CHILDID_SELF.cast_unsigned(),
                LIVE_SETTING,
                polite,
            )
        };
    }

    /// Takes the mark off `words` before its window goes, as the service asks of its callers.
    fn cleared(&self, words: Window) {
        // SAFETY: the window is still live; one identifier, living for the call.
        unsafe {
            (self.table().clear_hwnd_props)(
                self.services.cast(),
                words,
                OBJID_CLIENT.cast_unsigned(),
                CHILDID_SELF.cast_unsigned(),
                &raw const LIVE_SETTING,
                1,
            )
        };
    }
}

impl Drop for Annotations {
    fn drop(&mut self) {
        // SAFETY: the reference `started` was given, let go once.
        unsafe { (self.table().release)(self.services.cast()) };
        if let Some(uninitialize) = self.uninitialize {
            // SAFETY: COM was started on this thread by `started`, and is stopped once.
            unsafe { uninitialize() };
        }
    }
}

/// `DLGPROC` (`winuser/mod.rs:2163`).
type DialogProc = unsafe extern "system" fn(Window, u32, usize, isize) -> isize;

/// The calls the dialog makes, each found in the system's own library, which is held while they
/// may be called.
struct Calls {
    _user: Library,
    _gdi: Library,
    _controls: Library,
    /// `libloaderapi/mod.rs:43`.
    module_handle: unsafe extern "system" fn(*const u16) -> Handle,
    /// `winuser/mod.rs:242`.
    dialog_box: unsafe extern "system" fn(
        Handle,
        *const c_void,
        Window,
        Option<DialogProc>,
        isize,
    ) -> isize,
    /// `winuser/mod.rs:316`.
    end_dialog: unsafe extern "system" fn(Window, isize) -> i32,
    /// `winuser/mod.rs:198`.
    create_window: unsafe extern "system" fn(
        u32,
        *const u16,
        *const u16,
        u32,
        i32,
        i32,
        i32,
        i32,
        Window,
        Handle,
        Handle,
        *const c_void,
    ) -> Window,
    /// `winuser/mod.rs:1132`.
    send: unsafe extern "system" fn(Window, u32, usize, isize) -> isize,
    /// `winuser/mod.rs:1296`.
    set_text: unsafe extern "system" fn(Window, *const u16) -> i32,
    /// `winuser/mod.rs:1290`.
    set_position: unsafe extern "system" fn(Window, Window, i32, i32, i32, i32, u32) -> i32,
    /// `winuser/mod.rs:1315`.
    show_window: unsafe extern "system" fn(Window, i32) -> i32,
    /// `winuser/mod.rs:496`.
    dpi_for_window: unsafe extern "system" fn(Window) -> u32,
    /// `winuser/mod.rs:1337`.
    parameters_for_dpi: unsafe extern "system" fn(u32, u32, *mut c_void, u32, u32) -> i32,
    /// `winuser/mod.rs:1256`.
    set_timer: unsafe extern "system" fn(Window, usize, u32, *const c_void) -> usize,
    /// `winuser/mod.rs:883`.
    kill_timer: unsafe extern "system" fn(Window, usize) -> i32,
    /// `winuser/mod.rs:466`.
    get_dc: unsafe extern "system" fn(Window) -> Handle,
    /// `winuser/mod.rs:1094`.
    release_dc: unsafe extern "system" fn(Window, Handle) -> i32,
    /// `winuser/mod.rs:303`.
    draw_text: unsafe extern "system" fn(Handle, *const u16, i32, *mut Rect, u32) -> i32,
    /// `winuser/mod.rs:1191`.
    set_focus: unsafe extern "system" fn(Window) -> Window,
    /// `winuser/mod.rs:502`.
    foreground: unsafe extern "system" fn() -> Window,
    /// `winuser/mod.rs:41`.
    begin_paint: unsafe extern "system" fn(Window, *mut Paint) -> Handle,
    /// `winuser/mod.rs:319`.
    end_paint: unsafe extern "system" fn(Window, *const Paint) -> i32,
    /// `winuser/mod.rs:289`.
    draw_icon:
        unsafe extern "system" fn(Handle, i32, i32, Handle, i32, i32, u32, Handle, u32) -> i32,
    /// `winuser/mod.rs:978`.
    notify_event: unsafe extern "system" fn(u32, Window, i32, i32),
    /// `winuser/mod.rs:1252`.
    thread_dpi_awareness: unsafe extern "system" fn(isize) -> isize,
    /// `winuser/mod.rs:10`.
    adjust_for_dpi: unsafe extern "system" fn(*mut Rect, u32, i32, u32, u32) -> i32,
    /// `winuser/mod.rs:695`.
    metrics_for_dpi: unsafe extern "system" fn(i32, u32) -> i32,
    /// `winuser/mod.rs:1178`.
    dialog_dpi_behavior: unsafe extern "system" fn(Window, i32, i32) -> i32,
    /// `winuser/mod.rs:313`.
    enable: unsafe extern "system" fn(Window, i32) -> i32,
    /// `winuser/mod.rs:1281`, as the 64-bit user32 exports it.
    set_long: unsafe extern "system" fn(Window, i32, isize) -> isize,
    /// `winuser/mod.rs:752`, as the 64-bit user32 exports it.
    get_long: unsafe extern "system" fn(Window, i32) -> isize,
    /// `winuser/mod.rs:233`.
    destroy_icon: unsafe extern "system" fn(Handle) -> i32,
    /// `winuser/mod.rs:970`.
    monitor_from_window: unsafe extern "system" fn(Window, u32) -> Handle,
    /// `winuser/mod.rs:586`.
    monitor_info: unsafe extern "system" fn(Handle, *mut MonitorInfo) -> i32,
    /// `winuser/mod.rs:765`.
    window_rect: unsafe extern "system" fn(Window, *mut Rect) -> i32,
    /// `wingdi/mod.rs:102`.
    create_font: unsafe extern "system" fn(*const LogFont) -> Handle,
    /// `wingdi/mod.rs:152`.
    delete_object: unsafe extern "system" fn(Handle) -> i32,
    /// `wingdi/mod.rs:555`.
    select_object: unsafe extern "system" fn(Handle, Handle) -> Handle,
    /// `commctrl/mod.rs:115`.
    init_controls: unsafe extern "system" fn(*const InitControls) -> i32,
    /// `commctrl/mod.rs:125`.
    load_icon: unsafe extern "system" fn(Handle, *const u16, i32, i32, *mut Handle) -> i32,
    /// `winuser/mod.rs:1044`.
    redraw: unsafe extern "system" fn(Window, *const Rect, Handle, u32) -> i32,
    /// `winuser/mod.rs:1304`.
    set_hook: unsafe extern "system" fn(i32, Option<Filter>, Handle, u32) -> Handle,
    /// `winuser/mod.rs:1373`.
    unhook: unsafe extern "system" fn(Handle) -> i32,
    /// `winuser/mod.rs:60`.
    next_hook: unsafe extern "system" fn(Handle, i32, usize, isize) -> isize,
    /// `winuser/mod.rs:527`.
    key_state: unsafe extern "system" fn(i32) -> i16,
    /// `winuser/mod.rs:993`.
    open_clipboard: unsafe extern "system" fn(Window) -> i32,
    /// `winuser/mod.rs:304`.
    empty_clipboard: unsafe extern "system" fn() -> i32,
    /// `winuser/mod.rs:1165`.
    set_clipboard: unsafe extern "system" fn(u32, Handle) -> Handle,
    /// `winuser/mod.rs:128`.
    close_clipboard: unsafe extern "system" fn() -> i32,
    /// `processthreadsapi/mod.rs:34`.
    thread_id: unsafe extern "system" fn() -> u32,
    /// `winbase/mod.rs:494`.
    global_alloc: unsafe extern "system" fn(u32, usize) -> Handle,
    /// `winbase/mod.rs:516`.
    global_lock: unsafe extern "system" fn(Handle) -> *mut c_void,
    /// `winbase/mod.rs:528`.
    global_unlock: unsafe extern "system" fn(Handle) -> i32,
    /// `winbase/mod.rs:508`.
    global_free: unsafe extern "system" fn(Handle) -> Handle,
}

/// `HOOKPROC`, `winuser/mod.rs:2903`.
type Filter = unsafe extern "system" fn(i32, usize, isize) -> isize;

/// The head of `MSG` (`winuser/mod.rs:4070`), all a filter reads of it.
#[repr(C)]
struct Message {
    window: Window,
    kind: u32,
    w: usize,
}

/// The function `name` of `library`, given the type its declaration states.
///
/// # Safety
///
/// `F` is the function's declared type, a function pointer.
unsafe fn found<F: Copy>(library: &Library, name: &CStr) -> Result<F, Refused> {
    let function = library
        .function(name)
        .ok_or_else(|| refused(hresult(PROC_NOT_FOUND)))?;
    assert_eq!(size_of::<F>(), size_of::<unsafe extern "system" fn()>());
    // SAFETY: the caller names the function's declared type, a function pointer of this size.
    Ok(unsafe { std::mem::transmute_copy::<unsafe extern "system" fn(), F>(&function) })
}

impl Calls {
    fn found() -> Result<Self, Refused> {
        let kernel = Library::system("kernel32.dll").ok_or_else(last)?;
        let user = Library::system("user32.dll").ok_or_else(last)?;
        let gdi = Library::system("gdi32.dll").ok_or_else(last)?;
        let controls = Library::as_manifested("comctl32.dll").ok_or_else(last)?;
        // SAFETY: each type below is the one its declaration, cited at its field, states; kernel32
        // stays loaded for the program's life.
        unsafe {
            Ok(Self {
                module_handle: found(&kernel, c"GetModuleHandleW")?,
                dialog_box: found(&user, c"DialogBoxIndirectParamW")?,
                end_dialog: found(&user, c"EndDialog")?,
                create_window: found(&user, c"CreateWindowExW")?,
                send: found(&user, c"SendMessageW")?,
                set_text: found(&user, c"SetWindowTextW")?,
                set_position: found(&user, c"SetWindowPos")?,
                show_window: found(&user, c"ShowWindow")?,
                dpi_for_window: found(&user, c"GetDpiForWindow")?,
                parameters_for_dpi: found(&user, c"SystemParametersInfoForDpi")?,
                set_timer: found(&user, c"SetTimer")?,
                kill_timer: found(&user, c"KillTimer")?,
                get_dc: found(&user, c"GetDC")?,
                release_dc: found(&user, c"ReleaseDC")?,
                draw_text: found(&user, c"DrawTextW")?,
                set_focus: found(&user, c"SetFocus")?,
                foreground: found(&user, c"GetForegroundWindow")?,
                begin_paint: found(&user, c"BeginPaint")?,
                end_paint: found(&user, c"EndPaint")?,
                draw_icon: found(&user, c"DrawIconEx")?,
                notify_event: found(&user, c"NotifyWinEvent")?,
                thread_dpi_awareness: found(&user, c"SetThreadDpiAwarenessContext")?,
                adjust_for_dpi: found(&user, c"AdjustWindowRectExForDpi")?,
                metrics_for_dpi: found(&user, c"GetSystemMetricsForDpi")?,
                dialog_dpi_behavior: found(&user, c"SetDialogDpiChangeBehavior")?,
                enable: found(&user, c"EnableWindow")?,
                set_long: found(&user, c"SetWindowLongPtrW")?,
                get_long: found(&user, c"GetWindowLongPtrW")?,
                destroy_icon: found(&user, c"DestroyIcon")?,
                monitor_from_window: found(&user, c"MonitorFromWindow")?,
                monitor_info: found(&user, c"GetMonitorInfoW")?,
                window_rect: found(&user, c"GetWindowRect")?,
                create_font: found(&gdi, c"CreateFontIndirectW")?,
                delete_object: found(&gdi, c"DeleteObject")?,
                select_object: found(&gdi, c"SelectObject")?,
                init_controls: found(&controls, c"InitCommonControlsEx")?,
                load_icon: found(&controls, c"LoadIconWithScaleDown")?,
                redraw: found(&user, c"RedrawWindow")?,
                set_hook: found(&user, c"SetWindowsHookExW")?,
                unhook: found(&user, c"UnhookWindowsHookEx")?,
                next_hook: found(&user, c"CallNextHookEx")?,
                key_state: found(&user, c"GetKeyState")?,
                open_clipboard: found(&user, c"OpenClipboard")?,
                empty_clipboard: found(&user, c"EmptyClipboard")?,
                set_clipboard: found(&user, c"SetClipboardData")?,
                close_clipboard: found(&user, c"CloseClipboard")?,
                thread_id: found(&kernel, c"GetCurrentThreadId")?,
                global_alloc: found(&kernel, c"GlobalAlloc")?,
                global_lock: found(&kernel, c"GlobalLock")?,
                global_unlock: found(&kernel, c"GlobalUnlock")?,
                global_free: found(&kernel, c"GlobalFree")?,
                _user: user,
                _gdi: gdi,
                _controls: controls,
            })
        }
    }
}

fn text(words: &str) -> Vec<u16> {
    words.encode_utf16().chain(std::iter::once(0)).collect()
}

/// A press's words as a button shows them: `&`, which a button reads as its access key's mark,
/// shown as written.
fn button_text(words: &str) -> Vec<u16> {
    text(&words.replace('&', "&&"))
}

/// A handle as a message's parameter.
fn handle_parameter(handle: Handle) -> isize {
    handle.expose_provenance().cast_signed()
}

/// What the dialog shows.
struct Shown<'a> {
    title: Vec<u16>,
    heading: RefCell<Vec<u16>>,
    words: RefCell<Vec<u16>>,
    tone: Tone,
    /// Each press's answer and words, in order, the press that changes nothing answering
    /// [`IDCANCEL`].
    presses: Vec<(usize, Vec<u16>)>,
    foremost: usize,
    footer: Option<FooterShown<'a>>,
    progress: Option<&'a Progress>,
}

struct FooterShown<'a> {
    tone: Tone,
    markup: Vec<u16>,
    /// Its words and its link's words, as a copy of the dialog gives them.
    words: &'a str,
    link: &'a str,
    act: RefCell<&'a mut (dyn FnMut() + 'a)>,
}

/// A sign the dialog paints itself, at its place and size: no window, so no screen reader meets it
/// apart from the words beside it, and the keyboard never rests on it.
#[derive(Clone, Copy)]
struct Sign {
    at: (i32, i32),
    size: i32,
    icon: Handle,
}

/// The dialog's controls, and what they are drawn with at its present scale.
struct Drawn {
    heading: Window,
    words: Window,
    bar: Window,
    presses: Vec<Window>,
    stop: Window,
    link: Window,
    /// The heading's sign, then the footer's, where their tones show one.
    signs: Vec<Sign>,
    fonts: Vec<Handle>,
    icons: Vec<Handle>,
    /// The stop press's words now shown, and whether the bar moves without a measure.
    stop_words: Option<String>,
    moving: bool,
    /// Whether the stop press stands to be answered: shown, and not yet asked.
    standing: bool,
}

impl Default for Drawn {
    fn default() -> Self {
        Self {
            heading: null_mut(),
            words: null_mut(),
            bar: null_mut(),
            presses: Vec::new(),
            stop: null_mut(),
            link: null_mut(),
            signs: Vec::new(),
            fonts: Vec::new(),
            icons: Vec::new(),
            stop_words: None,
            moving: false,
            standing: false,
        }
    }
}

/// What the dialog procedure reaches through its window.
struct Live<'a, 's> {
    calls: &'a Calls,
    shown: &'a Shown<'s>,
    /// A progress dialog's, where Windows' accessibility service could be had.
    annotations: Option<Annotations>,
    drawn: RefCell<Drawn>,
    /// The dialog's window, from its first message.
    dialog: Cell<Window>,
    placed: Cell<bool>,
    panicked: Cell<Option<Box<dyn Any + Send>>>,
}

impl Live<'_, '_> {
    fn scaled(dpi: u32, pixels: i32) -> i32 {
        i32::try_from(i64::from(pixels) * i64::from(dpi) / 96).unwrap_or(pixels)
    }

    /// Windows' own sign for `tone` at `size` pixels, added to `icons` to be let go.
    fn icon(&self, icons: &mut Vec<Handle>, tone: Tone, size: i32) -> Handle {
        let id = match tone {
            Tone::Plain => return null_mut(),
            Tone::Information => IDI_INFORMATION,
            Tone::Error => IDI_ERROR,
            Tone::Warning => IDI_WARNING,
        };
        let mut icon = null_mut();
        // SAFETY: a system icon named by its number; the icon is written where asked.
        let answer = unsafe {
            (self.calls.load_icon)(
                null_mut(),
                std::ptr::without_provenance(id),
                size,
                size,
                &raw mut icon,
            )
        };
        if answer < 0 || icon.is_null() {
            return null_mut();
        }
        icons.push(icon);
        icon
    }

    fn let_go(&self, fonts: Vec<Handle>, icons: Vec<Handle>) {
        for font in fonts {
            // SAFETY: a font this dialog made, no longer set on any control.
            unsafe { (self.calls.delete_object)(font) };
        }
        for icon in icons {
            // SAFETY: an icon this dialog loaded, no longer set on any control.
            unsafe { (self.calls.destroy_icon)(icon) };
        }
    }

    fn child(&self, dialog: Window, class: &str, words: &[u16], style: u32, id: usize) -> Window {
        let class = text(class);
        // SAFETY: Windows' own class and the words live for the call; the dialog is live.
        unsafe {
            (self.calls.create_window)(
                0,
                class.as_ptr(),
                words.as_ptr(),
                WS_CHILD | style,
                0,
                0,
                0,
                0,
                dialog,
                std::ptr::without_provenance_mut(id),
                null_mut(),
                null(),
            )
        }
    }

    fn send(&self, window: Window, message: u32, w: usize, l: isize) -> isize {
        if window.is_null() {
            return 0;
        }
        // SAFETY: a live window of this dialog.
        unsafe { (self.calls.send)(window, message, w, l) }
    }

    /// Makes every control, in the order Tab reaches them: the presses, then the link.
    fn made(&self, dialog: Window) {
        let mut drawn = self.drawn.borrow_mut();
        let empty = text("");
        let words = SS_NOPREFIX | SS_EDITCONTROL | WS_VISIBLE;
        drawn.heading = self.child(dialog, "STATIC", &empty, words, 0);
        drawn.words = self.child(dialog, "STATIC", &empty, words, 0);
        if let Some(annotations) = &self.annotations {
            annotations.live(drawn.words);
        }
        if self.shown.progress.is_some() {
            drawn.bar = self.child(dialog, "msctls_progress32", &empty, WS_VISIBLE, 0);
            self.send(drawn.bar, PBM_SETRANGE32, 0, 1000);
            // Shown once the work names it.
            drawn.stop = self.child(
                dialog,
                "BUTTON",
                &empty,
                WS_TABSTOP | BS_PUSHBUTTON,
                IDCANCEL,
            );
        }
        for (answer, words) in &self.shown.presses {
            let kind = if *answer == self.shown.foremost {
                BS_DEFPUSHBUTTON
            } else {
                BS_PUSHBUTTON
            };
            let style = WS_TABSTOP | WS_VISIBLE | kind;
            let press = self.child(dialog, "BUTTON", words, style, *answer);
            drawn.presses.push(press);
        }
        if let Some(footer) = &self.shown.footer {
            let style = WS_TABSTOP | WS_VISIBLE;
            drawn.link = self.child(dialog, "SysLink", &footer.markup, style, LINK);
        }
        drop(drawn);
        self.write_words();
    }

    fn write_words(&self) {
        let drawn = self.drawn.borrow();
        for (window, words) in [
            (drawn.heading, self.shown.heading.borrow()),
            (drawn.words, self.shown.words.borrow()),
        ] {
            // SAFETY: a live static of this dialog; the words are nul-ended and live for the call.
            unsafe { (self.calls.set_text)(window, words.as_ptr()) };
        }
    }

    /// The size `words` take in `font`, wrapped at `width` pixels where `width` is given, else on
    /// one line.
    fn measured(&self, dialog: Window, font: Handle, words: &[u16], width: Option<i32>) -> Rect {
        let mut area = Rect {
            right: width.unwrap_or(0),
            ..Rect::default()
        };
        let lines = if width.is_some() {
            DT_WORDBREAK | DT_EDITCONTROL | DT_EXPANDTABS
        } else {
            0
        };
        // SAFETY: the dialog's own context, let go at the end; the words are nul-ended.
        unsafe {
            let context = (self.calls.get_dc)(dialog);
            let was = (self.calls.select_object)(context, font);
            (self.calls.draw_text)(
                context,
                words.as_ptr(),
                -1,
                &raw mut area,
                DT_CALCRECT | DT_NOPREFIX | lines,
            );
            (self.calls.select_object)(context, was);
            (self.calls.release_dc)(dialog, context);
        }
        area
    }

    /// The message font at `dpi`, and the heading's, a third larger, as Windows' own dialogs set
    /// their main instruction.
    fn fonts(&self, dpi: u32) -> (Handle, Handle) {
        // SAFETY: zero is a valid value of every field; the size is set before the call.
        let mut metrics: NonClientMetrics = unsafe { std::mem::zeroed() };
        metrics.size = u32::try_from(size_of::<NonClientMetrics>()).unwrap_or(0);
        // SAFETY: the metrics live for the call, their size given.
        unsafe {
            (self.calls.parameters_for_dpi)(
                SPI_GETNONCLIENTMETRICS,
                metrics.size,
                (&raw mut metrics).cast(),
                0,
                dpi,
            );
        }
        let message = metrics.message_font;
        let mut heading = message;
        heading.height = message.height.saturating_mul(4) / 3;
        // SAFETY: each description lives for its call.
        unsafe {
            (
                (self.calls.create_font)(&raw const message),
                (self.calls.create_font)(&raw const heading),
            )
        }
    }

    fn place(&self, window: Window, at: (i32, i32), size: (i32, i32), font: Handle) {
        if window.is_null() {
            return;
        }
        self.send(window, WM_SETFONT, font.expose_provenance(), 1);
        // SAFETY: a live child of the dialog.
        unsafe {
            (self.calls.set_position)(
                window,
                null_mut(),
                at.0,
                at.1,
                size.0,
                size.1,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
    }

    /// Sizes and places every control for the dialog's present scale and words, and the dialog
    /// round them: centred on its monitor the first time, else where `at` puts it, else where it
    /// stands.
    fn lay_out(&self, dialog: Window, at: Option<Rect>) {
        // SAFETY: the dialog is live.
        let dpi = unsafe { (self.calls.dpi_for_window)(dialog) }.max(96);
        let s = |pixels| Self::scaled(dpi, pixels);
        let (message, heading_font) = self.fonts(dpi);
        // SAFETY: metrics for a scale.
        let (big, small) = unsafe {
            (
                (self.calls.metrics_for_dpi)(SM_CXICON, dpi),
                (self.calls.metrics_for_dpi)(SM_CXSMICON, dpi),
            )
        };
        let mut icons = Vec::new();
        let sign = self.icon(&mut icons, self.shown.tone, big);
        let title_sign = self.icon(&mut icons, self.shown.tone, small);
        let footer_tone = self
            .shown
            .footer
            .as_ref()
            .map_or(Tone::Plain, |footer| footer.tone);
        let footer_sign = self.icon(&mut icons, footer_tone, small);
        let pad = s(16);
        let gap = s(10);
        let text_width = s(380);
        let text_x = if sign.is_null() {
            pad
        } else {
            pad + big + s(12)
        };
        let heading = self.shown.heading.borrow().clone();
        let words = self.shown.words.borrow().clone();
        let tall = |font, words: &[u16]| {
            if words.len() <= 1 {
                0
            } else {
                let area = self.measured(dialog, font, words, Some(text_width));
                area.bottom - area.top
            }
        };
        let heading_height = tall(heading_font, &heading);
        let words_height = tall(message, &words);
        let drawn = self.drawn.borrow();
        let mut y = pad;
        self.place(
            drawn.heading,
            (text_x, y),
            (text_width, heading_height),
            heading_font,
        );
        if heading_height > 0 {
            y += heading_height + gap;
        }
        self.place(
            drawn.words,
            (text_x, y),
            (text_width, words_height),
            message,
        );
        if words_height > 0 {
            y += words_height + gap;
        }
        if !drawn.bar.is_null() {
            self.place(drawn.bar, (text_x, y), (text_width, s(16)), message);
            y += s(16) + gap;
        }
        if !sign.is_null() {
            y = y.max(pad + big + gap);
        }
        let line = {
            let area = self.measured(dialog, message, &text("Ag"), None);
            area.bottom - area.top
        };
        let (client_width, row_bottom) =
            self.place_row(dialog, &drawn, message, dpi, y, text_x + text_width + pad);
        y = row_bottom;
        let footer_at = (pad, y);
        if !drawn.link.is_null() {
            y = self.place_footer(&drawn, message, dpi, (small, line), (client_width, y));
        }
        let client_height = y + pad - gap;
        self.send(dialog, WM_SETICON, ICON_SMALL, handle_parameter(title_sign));
        self.send(dialog, WM_SETICON, ICON_BIG, handle_parameter(sign));
        drop(drawn);
        // What the controls were drawn with before is let go once they hold what replaces it.
        let mut drawn = self.drawn.borrow_mut();
        let old_fonts = std::mem::replace(&mut drawn.fonts, vec![message, heading_font]);
        let old_icons = std::mem::replace(&mut drawn.icons, icons);
        drawn.signs = [(sign, (pad, pad), big), (footer_sign, footer_at, small)]
            .into_iter()
            .filter(|(icon, _, _)| !icon.is_null())
            .map(|(icon, at, size)| Sign { at, size, icon })
            .collect();
        drop(drawn);
        self.let_go(old_fonts, old_icons);
        self.placed_at(dialog, dpi, (client_width, client_height), at);
        // A static moved and resized keeps what it drew at its old size where its new paint does
        // not reach: every control is erased and drawn again whole.
        // SAFETY: the dialog is live; no rectangle or region, so the whole of it.
        unsafe {
            (self.calls.redraw)(
                dialog,
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_FRAME,
            )
        };
    }

    /// Places the presses in a row at the right, beneath `top`, in a client at least `least`
    /// wide; gives the client's width and the row's bottom with its gap.
    fn place_row(
        &self,
        dialog: Window,
        drawn: &Drawn,
        message: Handle,
        dpi: u32,
        top: i32,
        least: i32,
    ) -> (i32, i32) {
        let s = |pixels| Self::scaled(dpi, pixels);
        let (pad, gap) = (s(16), s(10));
        let line = {
            let area = self.measured(dialog, message, &text("Ag"), None);
            area.bottom - area.top
        };
        let press_height = line + s(12);
        let press_width = |words: &[u16]| {
            let area = self.measured(dialog, message, words, None);
            (area.right - area.left + s(24)).max(s(88))
        };
        let mut row: Vec<(Window, i32)> = Vec::new();
        if let Some(words) = &drawn.stop_words {
            row.push((drawn.stop, press_width(&button_text(words))));
        }
        for (window, (_, words)) in drawn.presses.iter().zip(&self.shown.presses) {
            row.push((*window, press_width(words)));
        }
        let gaps = i32::try_from(row.len().saturating_sub(1)).unwrap_or(0);
        let row_width: i32 = row.iter().map(|(_, width)| width).sum::<i32>() + gap * gaps;
        let client_width = least.max(row_width + 2 * pad);
        if row.is_empty() {
            return (client_width, top);
        }
        let y = top + s(6);
        let mut x = client_width - pad - row_width;
        for (window, width) in &row {
            self.place(*window, (x, y), (*width, press_height), message);
            x += width + gap;
        }
        (client_width, y + press_height + gap)
    }

    /// Places the footer's link at `at`'s height in a client `at.0` wide, beside room for its sign;
    /// gives the footer's bottom with its gap. `footer` is the sign's size and a line's height.
    fn place_footer(
        &self,
        drawn: &Drawn,
        message: Handle,
        dpi: u32,
        footer: (i32, i32),
        at: (i32, i32),
    ) -> i32 {
        let s = |pixels| Self::scaled(dpi, pixels);
        let (pad, gap) = (s(16), s(10));
        let (small, line) = footer;
        let (client_width, y) = at;
        let link_x = pad + small + s(8);
        let link_width = client_width - link_x - pad;
        let ideal = self.send(
            drawn.link,
            LM_GETIDEALHEIGHT,
            usize::try_from(link_width).unwrap_or(0),
            0,
        );
        let link_height = i32::try_from(ideal).unwrap_or(line).max(line);
        self.place(drawn.link, (link_x, y), (link_width, link_height), message);
        y + link_height.max(small) + gap
    }

    /// Puts the dialog, its client `size` at `dpi`, at `at`, else centred on its monitor the first
    /// time, else where it stands.
    fn placed_at(&self, dialog: Window, dpi: u32, size: (i32, i32), at: Option<Rect>) {
        let style = WS_POPUP | WS_CAPTION | WS_SYSMENU | DS_SETFOREGROUND;
        let mut frame = Rect {
            right: size.0,
            bottom: size.1,
            ..Rect::default()
        };
        // SAFETY: the rectangle lives for the call.
        unsafe { (self.calls.adjust_for_dpi)(&raw mut frame, style, 0, WS_EX_APPWINDOW, dpi) };
        let (width, height) = (frame.right - frame.left, frame.bottom - frame.top);
        let (x, y) = if let Some(at) = at {
            (at.left, at.top)
        } else if self.placed.get() {
            let mut stands = Rect::default();
            // SAFETY: the dialog is live.
            unsafe { (self.calls.window_rect)(dialog, &raw mut stands) };
            (stands.left, stands.top)
        } else {
            let mut info = MonitorInfo {
                size: u32::try_from(size_of::<MonitorInfo>()).unwrap_or(0),
                ..MonitorInfo::default()
            };
            // SAFETY: the dialog is live; the information lives for the call.
            unsafe {
                let monitor = (self.calls.monitor_from_window)(dialog, MONITOR_DEFAULTTONEAREST);
                (self.calls.monitor_info)(monitor, &raw mut info);
            }
            let work = info.work;
            (
                work.left + (work.right - work.left - width) / 2,
                work.top + (work.bottom - work.top - height) / 3,
            )
        };
        self.placed.set(true);
        // SAFETY: the dialog is live.
        unsafe {
            (self.calls.set_position)(
                dialog,
                null_mut(),
                x,
                y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
    }

    /// Brings a progress dialog to what its work last told it; gives whether the work has ended.
    fn keep(&self, dialog: Window) -> bool {
        let Some(progress) = self.shown.progress else {
            return false;
        };
        let mut again = false;
        let words = match progress.words.lock() {
            Ok(mut held) => held.take(),
            Err(poisoned) => poisoned.into_inner().take(),
        };
        let worded = words.is_some();
        if let Some((heading, words)) = words {
            *self.shown.heading.borrow_mut() = text(&heading);
            *self.shown.words.borrow_mut() = text(&words);
            self.write_words();
            again = true;
        }
        let stop = match progress.stop.lock() {
            Ok(held) => held.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        };
        let measured = progress.measured.load(Ordering::Relaxed);
        let stoppable = stop.is_some() && !progress.asked_to_stop.load(Ordering::Relaxed);
        // Hiding or disabling the press that holds the keyboard sends the dialog its messages
        // before the call returns, and each of them reads what is drawn: the state is written,
        // and let go, before any call is made.
        let (press, bar, words, shifted, flipped, moved) = {
            let mut drawn = self.drawn.borrow_mut();
            let shifted = stop != drawn.stop_words;
            if shifted {
                drawn.stop_words.clone_from(&stop);
            }
            let flipped = measured == drawn.moving;
            drawn.moving = !measured;
            let moved = stoppable != drawn.standing;
            drawn.standing = stoppable;
            (drawn.stop, drawn.bar, drawn.words, shifted, flipped, moved)
        };
        // SAFETY: a call that takes nothing.
        let foreground = unsafe { (self.calls.foreground)() } == dialog;
        // The keyboard leaves a press before the press goes, so it never rests on one hidden or
        // dead. Behind another window, it is placed when she comes back to the dialog.
        if moved && !stoppable && foreground {
            self.hold(dialog);
        }
        if shifted {
            if let Some(words) = &stop {
                let words = button_text(words);
                // SAFETY: the stop press is live; the words are nul-ended and live for the call.
                unsafe { (self.calls.set_text)(press, words.as_ptr()) };
            }
            let show = if stop.is_some() { SW_SHOW } else { SW_HIDE };
            // SAFETY: the stop press is live: it stands only while she may ask the work to stop.
            unsafe { (self.calls.show_window)(press, show) };
            again = true;
        }
        // SAFETY: the stop press is live.
        unsafe { (self.calls.enable)(press, i32::from(stoppable)) };
        if flipped {
            // SAFETY: the bar is live.
            let style = unsafe { (self.calls.get_long)(bar, GWL_STYLE) };
            if measured {
                self.send(bar, PBM_SETMARQUEE, 0, 0);
                // SAFETY: as above.
                unsafe { (self.calls.set_long)(bar, GWL_STYLE, style & !PBS_MARQUEE) };
                self.send(bar, PBM_SETRANGE32, 0, 1000);
            } else {
                // SAFETY: as above.
                unsafe { (self.calls.set_long)(bar, GWL_STYLE, style | PBS_MARQUEE) };
                self.send(bar, PBM_SETMARQUEE, 1, 30);
            }
        }
        if measured {
            let thousandths = progress.thousandths.load(Ordering::Relaxed);
            self.send(
                bar,
                PBM_SETPOS,
                usize::try_from(thousandths).unwrap_or(0),
                0,
            );
        }
        if again {
            self.lay_out(dialog, None);
        }
        if moved && stoppable && foreground {
            self.hold(dialog);
        }
        if worded && self.annotations.is_some() {
            // SAFETY: the words' static is live, and marked as a live region.
            unsafe {
                (self.calls.notify_event)(
                    EVENT_OBJECT_LIVEREGIONCHANGED,
                    words,
                    OBJID_CLIENT,
                    CHILDID_SELF,
                );
            }
        }
        progress.ended.load(Ordering::Acquire)
    }

    /// Where the keyboard rests in a progress dialog: on its stop press while one stands, which
    /// Enter and Escape both answer, else on the dialog itself; never on its words, its bar, or
    /// outside it.
    fn hold(&self, dialog: Window) {
        if self.shown.progress.is_none() {
            return;
        }
        let (stop, standing) = {
            let drawn = self.drawn.borrow();
            (drawn.stop, drawn.standing)
        };
        if standing {
            self.send(dialog, DM_SETDEFID, IDCANCEL, 0);
            // SAFETY: the stop press is live, shown and enabled.
            unsafe { (self.calls.set_focus)(stop) };
        } else {
            // SAFETY: the dialog is live.
            unsafe { (self.calls.set_focus)(dialog) };
        }
    }

    /// Draws the signs at their places.
    fn painted(&self, dialog: Window) {
        // SAFETY: zero is a valid value of every field; the call fills it.
        let mut paint: Paint = unsafe { std::mem::zeroed() };
        // SAFETY: the dialog is live and asks to be painted; the structure lives for both calls.
        unsafe {
            let context = (self.calls.begin_paint)(dialog, &raw mut paint);
            if !context.is_null() {
                for sign in &self.drawn.borrow().signs {
                    (self.calls.draw_icon)(
                        context,
                        sign.at.0,
                        sign.at.1,
                        sign.icon,
                        sign.size,
                        sign.size,
                        0,
                        null_mut(),
                        DI_NORMAL,
                    );
                }
            }
            (self.calls.end_paint)(dialog, &raw const paint);
        }
    }

    /// Her stop press, Escape or the close box, in a progress dialog: the work is asked to stop
    /// where it may be, and the dialog stays until the work ends.
    fn asked_to_stop(&self, dialog: Window) {
        let Some(progress) = self.shown.progress else {
            return;
        };
        let (press, shown) = {
            let mut drawn = self.drawn.borrow_mut();
            let shown = drawn.stop_words.is_some();
            if shown {
                drawn.standing = false;
            }
            (drawn.stop, shown)
        };
        if shown {
            progress.asked_to_stop.store(true, Ordering::Relaxed);
            // The press she answered no longer stands: the keyboard goes to the dialog first.
            // SAFETY: a call that takes nothing.
            if unsafe { (self.calls.foreground)() } == dialog {
                self.hold(dialog);
            }
            // SAFETY: the stop press is live.
            unsafe { (self.calls.enable)(press, 0) };
        }
    }

    fn end(&self, dialog: Window, answer: usize) {
        // SAFETY: the dialog is live.
        unsafe { (self.calls.end_dialog)(dialog, isize::try_from(answer).unwrap_or(0)) };
    }

    /// Puts the dialog's words on the clipboard as plain text, `owner` holding it while they are
    /// put. A clipboard another program holds takes nothing, as Windows' own dialogs do.
    fn copy(&self, owner: Window) {
        let decoded =
            |words: &[u16]| String::from_utf16_lossy(words.strip_suffix(&[0]).unwrap_or(words));
        let words = copied(
            &decoded(&self.shown.title),
            &decoded(&self.shown.heading.borrow()),
            &decoded(&self.shown.words.borrow()),
            self.shown
                .footer
                .as_ref()
                .map(|footer| (footer.words, footer.link)),
        );
        let units = text(&words);
        let calls = self.calls;
        // SAFETY: the clipboard is opened for this thread's window and closed before return; the
        // memory is written within the bytes asked for, and is the clipboard's once it takes it,
        // else freed here.
        unsafe {
            if (calls.open_clipboard)(owner) == 0 {
                return;
            }
            (calls.empty_clipboard)();
            let memory = (calls.global_alloc)(GMEM_MOVEABLE, units.len() * size_of::<u16>());
            if !memory.is_null() {
                let at = (calls.global_lock)(memory).cast::<u16>();
                if at.is_null() {
                    (calls.global_free)(memory);
                } else {
                    std::ptr::copy_nonoverlapping(units.as_ptr(), at, units.len());
                    (calls.global_unlock)(memory);
                    if (calls.set_clipboard)(CF_UNICODETEXT, memory).is_null() {
                        (calls.global_free)(memory);
                    }
                }
            }
            (calls.close_clipboard)();
        }
    }

    fn linked(&self, dialog: Window) {
        let Some(footer) = &self.shown.footer else {
            return;
        };
        // A link pressed again while its act still runs, as from a window the act opened, does
        // nothing more.
        if let Ok(mut act) = footer.act.try_borrow_mut()
            && let Err(panic) = catch_unwind(AssertUnwindSafe(|| (*act)()))
        {
            self.panicked.set(Some(panic));
            self.end(dialog, IDCANCEL);
        }
    }

    /// What `message` does to the dialog, given whether it was handled.
    fn heard(&self, dialog: Window, message: u32, w: usize, l: isize) -> bool {
        match message {
            WM_COMMAND => {
                let answer = w & 0xFFFF;
                if self.shown.progress.is_some() {
                    if answer == IDCANCEL {
                        self.asked_to_stop(dialog);
                    }
                } else if answer == IDCANCEL
                    || self.shown.presses.iter().any(|(each, _)| *each == answer)
                {
                    self.end(dialog, answer);
                }
                true
            }
            WM_CLOSE => {
                if self.shown.progress.is_some() {
                    self.asked_to_stop(dialog);
                } else {
                    self.end(dialog, IDCANCEL);
                }
                true
            }
            WM_NOTIFY => {
                // SAFETY: a notification's parameter is its header, live for the message.
                let notified = unsafe {
                    std::ptr::with_exposed_provenance::<Notified>(l.cast_unsigned()).as_ref()
                };
                if let Some(notified) = notified
                    && notified.id == LINK
                    && (notified.code == NM_CLICK || notified.code == NM_RETURN)
                {
                    self.linked(dialog);
                }
                false
            }
            WM_TIMER if w == KEEPING => {
                if self.keep(dialog) {
                    // SAFETY: the dialog is live.
                    unsafe { (self.calls.kill_timer)(dialog, KEEPING) };
                    self.end(dialog, 0);
                }
                true
            }
            WM_DPICHANGED => {
                // SAFETY: the change's parameter is the rectangle Windows suggests, live for the
                // message.
                let at = unsafe {
                    std::ptr::with_exposed_provenance::<Rect>(l.cast_unsigned()).as_ref()
                };
                self.lay_out(dialog, at.copied());
                true
            }
            WM_SYSCOLORCHANGE => {
                // Windows tells top-level windows alone: the common controls take new colours, a
                // contrast theme's among them, only from the window that holds them.
                let controls: Vec<Window> = {
                    let drawn = self.drawn.borrow();
                    [
                        drawn.heading,
                        drawn.words,
                        drawn.bar,
                        drawn.stop,
                        drawn.link,
                    ]
                    .into_iter()
                    .chain(drawn.presses.iter().copied())
                    .collect()
                };
                for control in controls {
                    self.send(control, WM_SYSCOLORCHANGE, w, l);
                }
                false
            }
            WM_PAINT => {
                self.painted(dialog);
                true
            }
            // The dialog manager would give the keyboard back to where it last stood or to the
            // first control, a hidden press or the words among them: a progress dialog places it.
            WM_ACTIVATE if self.shown.progress.is_some() => {
                let shown = w & 0xFFFF != WA_INACTIVE && w >> 16 == 0;
                if shown {
                    self.hold(dialog);
                }
                shown
            }
            WM_SETFOCUS if self.shown.progress.is_some() => {
                let (stop, standing) = {
                    let drawn = self.drawn.borrow();
                    (drawn.stop, drawn.standing)
                };
                if standing {
                    // SAFETY: the stop press is live, shown and enabled.
                    unsafe { (self.calls.set_focus)(stop) };
                }
                true
            }
            WM_DESTROY => {
                if let Some(annotations) = &self.annotations {
                    annotations.cleared(self.drawn.borrow().words);
                }
                false
            }
            _ => false,
        }
    }

    fn started(&self, dialog: Window, l: isize) {
        self.dialog.set(dialog);
        // SAFETY: the dialog is live; the pointer is kept for its later messages.
        unsafe {
            (self.calls.set_long)(dialog, GWLP_USERDATA, l);
            (self.calls.dialog_dpi_behavior)(dialog, DDC_DISABLE_ALL, DDC_DISABLE_ALL);
            (self.calls.set_text)(dialog, self.shown.title.as_ptr());
        }
        self.made(dialog);
        if self.shown.progress.is_some() {
            self.keep(dialog);
            // SAFETY: the dialog is live.
            unsafe { (self.calls.set_timer)(dialog, KEEPING, 100, null()) };
        }
        self.lay_out(dialog, None);
        let foremost = self
            .shown
            .presses
            .iter()
            .position(|(answer, _)| *answer == self.shown.foremost)
            .and_then(|at| self.drawn.borrow().presses.get(at).copied());
        if let Some(foremost) = foremost {
            self.send(dialog, DM_SETDEFID, self.shown.foremost, 0);
            // SAFETY: the press is live.
            unsafe { (self.calls.set_focus)(foremost) };
        }
        self.hold(dialog);
    }
}

/// `GetWindowLongPtrW`, for the procedure to find its `Live` from its window.
static GET_LONG: OnceLock<unsafe extern "system" fn(Window, i32) -> isize> = OnceLock::new();

thread_local! {
    /// The `Live` of the dialog this thread shows, for its filter: set for `show`'s call alone.
    static SHOWING: Cell<*const c_void> = const { Cell::new(null()) };
}

/// The filter on the dialog's own loop: Ctrl+C copies the dialog's words wherever the keyboard
/// stands in it, before a press or the link takes the key; in a progress dialog, Tab and
/// Shift+Tab keep the keyboard where it rests, since the loop would move it to the next control
/// in turn, the words among them when no press stands, without telling the dialog.
unsafe extern "system" fn filtered(code: i32, w: usize, l: isize) -> isize {
    let live = SHOWING.with(Cell::get).cast::<Live<'_, '_>>();
    // SAFETY: the pointer is set only while its `Live` lives, for `show`'s call on this thread.
    let Some(live) = (unsafe { live.as_ref() }) else {
        return 0;
    };
    if code == MSGF_DIALOGBOX {
        // SAFETY: for this code the parameter is the message the loop is about to dispatch.
        let message =
            unsafe { std::ptr::with_exposed_provenance::<Message>(l.cast_unsigned()).as_ref() };
        // SAFETY: a key's state is read from this thread's input.
        if let Some(message) = message
            && message.kind == WM_KEYDOWN
            && message.w == usize::from(b'C')
            && unsafe { (live.calls.key_state)(VK_CONTROL) } < 0
        {
            live.copy(message.window);
            return 1;
        }
        let dialog = live.dialog.get();
        if let Some(message) = message
            && message.kind == WM_KEYDOWN
            && message.w == VK_TAB
            && live.shown.progress.is_some()
            && !dialog.is_null()
        {
            live.hold(dialog);
            return 1;
        }
    }
    // SAFETY: the filter hands on what it does not take, as every filter must.
    unsafe { (live.calls.next_hook)(null_mut(), code, w, l) }
}

/// The dialog's procedure: what each press, key and change of scale does.
unsafe extern "system" fn procedure(dialog: Window, message: u32, w: usize, l: isize) -> isize {
    let live = if message == WM_INITDIALOG {
        l
    } else {
        let Some(get) = GET_LONG.get() else {
            return 0;
        };
        // SAFETY: the dialog is live.
        unsafe { get(dialog, GWLP_USERDATA) }
    };
    // SAFETY: the first message's parameter is the `Live` the dialog was shown with, kept in the
    // window for its later messages, and it outlives the dialog; before the first, nothing.
    let Some(live) = (unsafe {
        std::ptr::with_exposed_provenance::<Live<'_, '_>>(live.cast_unsigned()).as_ref()
    }) else {
        return 0;
    };
    if message == WM_INITDIALOG {
        live.started(dialog, l);
        // The keyboard was given its place: Windows is not to give it its own.
        return 0;
    }
    isize::from(live.heard(dialog, message, w, l))
}

/// Shows `shown` until its press, or its work's end; gives the press's answer.
fn show(calls: &Calls, shown: &Shown<'_>) -> Result<usize, Refused> {
    let _ = GET_LONG.set(calls.get_long);
    let classes = InitControls {
        size: u32::try_from(size_of::<InitControls>()).unwrap_or(0),
        classes: ICC_LINK_CLASS | ICC_PROGRESS_CLASS | ICC_STANDARD_CLASSES,
    };
    // SAFETY: the description lives for the call.
    if unsafe { (calls.init_controls)(&raw const classes) } == 0 {
        return Err(last());
    }
    let template = Template {
        style: WS_POPUP | WS_CAPTION | WS_SYSMENU | DS_SETFOREGROUND,
        extended: WS_EX_APPWINDOW,
        items: 0,
        x: 0,
        y: 0,
        cx: 0,
        cy: 0,
    };
    // The template, then no menu, Windows' own dialog class and an empty title, each one word of
    // nothing, the whole aligned to four bytes.
    let mut memory = [0_u32; 8];
    // SAFETY: the template is 18 bytes, the memory 32, zeroed for the three words after it.
    unsafe {
        std::ptr::copy_nonoverlapping(
            (&raw const template).cast::<u8>(),
            memory.as_mut_ptr().cast::<u8>(),
            size_of::<Template>(),
        );
    }
    let live = Live {
        calls,
        shown,
        annotations: shown.progress.and_then(|_| Annotations::started()),
        drawn: RefCell::new(Drawn::default()),
        dialog: Cell::new(null_mut()),
        placed: Cell::new(false),
        panicked: Cell::new(None),
    };
    SHOWING.with(|showing| showing.set(std::ptr::from_ref(&live).cast()));
    // A filter Windows refuses leaves the dialog without Ctrl+C, and a progress dialog's Tab to
    // the loop, and nothing else.
    // SAFETY: the filter is this thread's, on a function that lives for the program.
    let filter = unsafe {
        (calls.set_hook)(
            WH_MSGFILTER,
            Some(filtered),
            null_mut(),
            (calls.thread_id)(),
        )
    };
    // SAFETY: the thread's scale awareness is set for the dialog and put back after it; the
    // module, template and `Live` live for the call, which returns once the dialog has ended.
    let answer = unsafe {
        let module = (calls.module_handle)(null());
        let was = (calls.thread_dpi_awareness)(PER_MONITOR_AWARE_V2);
        let answer = (calls.dialog_box)(
            module,
            memory.as_ptr().cast(),
            null_mut(),
            Some(procedure),
            std::ptr::from_ref(&live).expose_provenance().cast_signed(),
        );
        if was != 0 {
            (calls.thread_dpi_awareness)(was);
        }
        answer
    };
    if !filter.is_null() {
        // SAFETY: the filter was set above and is taken away once.
        unsafe { (calls.unhook)(filter) };
    }
    SHOWING.with(|showing| showing.set(null()));
    let drawn = live.drawn.take();
    live.let_go(drawn.fonts, drawn.icons);
    if let Some(panic) = live.panicked.take() {
        resume_unwind(panic);
    }
    usize::try_from(answer).map_err(|_| last())
}

pub(super) fn tell(told: &Told<'_>) -> Result<(), Refused> {
    let calls = Calls::found()?;
    let display = Shown {
        title: text(told.title),
        heading: RefCell::new(text(told.instruction.unwrap_or(""))),
        words: RefCell::new(text(told.words)),
        tone: told.tone,
        presses: vec![(IDCANCEL, button_text(told.press.as_str()))],
        foremost: IDCANCEL,
        footer: None,
        progress: None,
    };
    show(&calls, &display).map(|_| ())
}

pub(super) fn choose<T>(mut choice: Choice<'_, T, Set>) -> Chosen<T> {
    let answered = Calls::found().and_then(|calls| {
        let as_answer = |answer: i32| usize::try_from(answer).unwrap_or(IDCANCEL);
        let presses = choice
            .presses()
            .into_iter()
            .map(|(answer, words)| (as_answer(answer), button_text(words)))
            .collect();
        let foremost = as_answer(choice.foremost_answer());
        let footer = choice.footer.as_mut().map(|footer| FooterShown {
            tone: footer.tone,
            markup: text(&footer_markup(footer.words, footer.link)),
            words: footer.words,
            link: footer.link,
            act: RefCell::new(&mut *footer.act),
        });
        let display = Shown {
            title: text(choice.title),
            heading: RefCell::new(text(choice.instruction.unwrap_or(""))),
            // Static text shows her words as written: only the link reads markup.
            words: RefCell::new(text(choice.words)),
            tone: choice.tone,
            presses,
            foremost,
            footer,
            progress: None,
        };
        show(&calls, &display)
    });
    match answered {
        Ok(answer) => Chosen {
            value: choice.answered(i32::try_from(answer).unwrap_or(UNCHANGED)),
            unshown: None,
        },
        Err(refused) => Chosen {
            value: choice.answered(UNCHANGED),
            unshown: Some(refused),
        },
    }
}

pub(super) fn progress(working: &Working<'_>, progress: &Progress) -> Result<(), Refused> {
    let calls = Calls::found()?;
    let display = Shown {
        title: text(working.title),
        heading: RefCell::new(text(working.instruction.unwrap_or(""))),
        words: RefCell::new(text(working.words)),
        tone: working.tone,
        presses: Vec::new(),
        foremost: IDCANCEL,
        footer: None,
        progress: Some(progress),
    };
    show(&calls, &display).map(|_| ())
}
