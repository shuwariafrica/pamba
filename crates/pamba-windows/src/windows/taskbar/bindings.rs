#[inline]
pub unsafe fn AppendMenuW<P3>(
    hmenu: HMENU,
    uflags: UINT,
    uidnewitem: UINT_PTR,
    lpnewitem: P3,
) -> windows_core::BOOL
where
    P3: windows_core::Param<windows_core::PCWSTR>,
{
    windows_core::link!("user32.dll" "system" fn AppendMenuW(hmenu : HMENU, uflags : UINT, uidnewitem : UINT_PTR, lpnewitem : windows_core::PCWSTR) -> windows_core::BOOL);
    unsafe { AppendMenuW(hmenu, uflags, uidnewitem, lpnewitem.param().abi()) }
}
#[inline]
pub unsafe fn CoCreateInstance<P1, T>(
    rclsid: *const IID,
    punkouter: P1,
    dwclscontext: DWORD,
) -> windows_core::Result<T>
where
    P1: windows_core::Param<LPUNKNOWN>,
    T: windows_core::Interface,
{
    windows_core::link!("ole32.dll" "system" fn CoCreateInstance(rclsid : *const IID, punkouter : *mut core::ffi::c_void, dwclscontext : DWORD, riid : *const IID, ppv : *mut LPVOID) -> windows_core::HRESULT);
    let mut result__ = core::ptr::null_mut();
    unsafe {
        CoCreateInstance(
            rclsid,
            punkouter.param().abi(),
            dwclscontext,
            &T::IID,
            &mut result__,
        )
        .and_then(|| windows_core::imp::from_abi(result__))
    }
}
#[inline]
pub unsafe fn CreateBitmap(
    nwidth: i32,
    nheight: i32,
    nplanes: UINT,
    nbitcount: UINT,
    lpbits: Option<*const core::ffi::c_void>,
) -> HBITMAP {
    windows_core::link!("gdi32.dll" "system" fn CreateBitmap(nwidth : i32, nheight : i32, nplanes : UINT, nbitcount : UINT, lpbits : *const core::ffi::c_void) -> HBITMAP);
    unsafe {
        CreateBitmap(
            nwidth,
            nheight,
            nplanes,
            nbitcount,
            lpbits.unwrap_or(core::mem::zeroed()) as _,
        )
    }
}
#[inline]
pub unsafe fn CreateCompatibleDC(hdc: Option<HDC>) -> HDC {
    windows_core::link!("gdi32.dll" "system" fn CreateCompatibleDC(hdc : HDC) -> HDC);
    unsafe { CreateCompatibleDC(hdc.unwrap_or(core::mem::zeroed()) as _) }
}
#[inline]
pub unsafe fn CreateDIBSection(
    hdc: Option<HDC>,
    pbmi: *const BITMAPINFO,
    usage: UINT,
    ppvbits: *mut *mut core::ffi::c_void,
    hsection: Option<HANDLE>,
    offset: DWORD,
) -> HBITMAP {
    windows_core::link!("gdi32.dll" "system" fn CreateDIBSection(hdc : HDC, pbmi : *const BITMAPINFO, usage : UINT, ppvbits : *mut *mut core::ffi::c_void, hsection : HANDLE, offset : DWORD) -> HBITMAP);
    unsafe {
        CreateDIBSection(
            hdc.unwrap_or(core::mem::zeroed()) as _,
            pbmi,
            usage,
            ppvbits as _,
            hsection.unwrap_or(core::mem::zeroed()) as _,
            offset,
        )
    }
}
#[inline]
pub unsafe fn CreateFontW<P13>(
    cheight: i32,
    cwidth: i32,
    cescapement: i32,
    corientation: i32,
    cweight: i32,
    bitalic: DWORD,
    bunderline: DWORD,
    bstrikeout: DWORD,
    icharset: DWORD,
    ioutprecision: DWORD,
    iclipprecision: DWORD,
    iquality: DWORD,
    ipitchandfamily: DWORD,
    pszfacename: P13,
) -> HFONT
where
    P13: windows_core::Param<windows_core::PCWSTR>,
{
    windows_core::link!("gdi32.dll" "system" fn CreateFontW(cheight : i32, cwidth : i32, cescapement : i32, corientation : i32, cweight : i32, bitalic : DWORD, bunderline : DWORD, bstrikeout : DWORD, icharset : DWORD, ioutprecision : DWORD, iclipprecision : DWORD, iquality : DWORD, ipitchandfamily : DWORD, pszfacename : windows_core::PCWSTR) -> HFONT);
    unsafe {
        CreateFontW(
            cheight,
            cwidth,
            cescapement,
            corientation,
            cweight,
            bitalic,
            bunderline,
            bstrikeout,
            icharset,
            ioutprecision,
            iclipprecision,
            iquality,
            ipitchandfamily,
            pszfacename.param().abi(),
        )
    }
}
#[inline]
pub unsafe fn CreateIconIndirect(piconinfo: PICONINFO) -> HICON {
    windows_core::link!("user32.dll" "system" fn CreateIconIndirect(piconinfo : PICONINFO) -> HICON);
    unsafe { CreateIconIndirect(piconinfo) }
}
#[inline]
pub unsafe fn CreatePopupMenu() -> HMENU {
    windows_core::link!("user32.dll" "system" fn CreatePopupMenu() -> HMENU);
    unsafe { CreatePopupMenu() }
}
#[inline]
pub unsafe fn DefSubclassProc(hwnd: HWND, umsg: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    windows_core::link!("comctl32.dll" "system" fn DefSubclassProc(hwnd : HWND, umsg : UINT, wparam : WPARAM, lparam : LPARAM) -> LRESULT);
    unsafe { DefSubclassProc(hwnd as _, umsg, wparam, lparam) }
}
#[inline]
pub unsafe fn DeleteDC(hdc: HDC) -> windows_core::BOOL {
    windows_core::link!("gdi32.dll" "system" fn DeleteDC(hdc : HDC) -> windows_core::BOOL);
    unsafe { DeleteDC(hdc) }
}
#[inline]
pub unsafe fn DeleteObject(ho: HGDIOBJ) -> windows_core::BOOL {
    windows_core::link!("gdi32.dll" "system" fn DeleteObject(ho : HGDIOBJ) -> windows_core::BOOL);
    unsafe { DeleteObject(ho) }
}
#[inline]
pub unsafe fn DestroyIcon(hicon: HICON) -> windows_core::BOOL {
    windows_core::link!("user32.dll" "system" fn DestroyIcon(hicon : HICON) -> windows_core::BOOL);
    unsafe { DestroyIcon(hicon) }
}
#[inline]
pub unsafe fn DestroyMenu(hmenu: HMENU) -> windows_core::BOOL {
    windows_core::link!("user32.dll" "system" fn DestroyMenu(hmenu : HMENU) -> windows_core::BOOL);
    unsafe { DestroyMenu(hmenu) }
}
#[inline]
pub unsafe fn DrawTextW(
    hdc: HDC,
    lpchtext: windows_core::PCWSTR,
    cchtext: i32,
    lprc: LPRECT,
    format: UINT,
) -> i32 {
    windows_core::link!("user32.dll" "system" fn DrawTextW(hdc : HDC, lpchtext : windows_core::PCWSTR, cchtext : i32, lprc : LPRECT, format : UINT) -> i32);
    unsafe { DrawTextW(hdc, lpchtext, cchtext, lprc as _, format) }
}
#[inline]
pub unsafe fn FlashWindowEx(pfwi: PFLASHWINFO) -> windows_core::BOOL {
    windows_core::link!("user32.dll" "system" fn FlashWindowEx(pfwi : PFLASHWINFO) -> windows_core::BOOL);
    unsafe { FlashWindowEx(pfwi) }
}
#[inline]
pub unsafe fn GdiFlush() -> windows_core::BOOL {
    windows_core::link!("gdi32.dll" "system" fn GdiFlush() -> windows_core::BOOL);
    unsafe { GdiFlush() }
}
#[cfg(target_arch = "x86")]
#[inline]
pub unsafe fn GetClassLongPtrW(hwnd: HWND, nindex: i32) -> DWORD {
    windows_core::link!("user32.dll" "system" "GetClassLongW" fn GetClassLongPtrW(hwnd : HWND, nindex : i32) -> DWORD);
    unsafe { GetClassLongPtrW(hwnd, nindex) }
}
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "arm64ec",
    target_arch = "x86_64"
))]
#[inline]
pub unsafe fn GetClassLongPtrW(hwnd: HWND, nindex: i32) -> ULONG_PTR {
    windows_core::link!("user32.dll" "system" fn GetClassLongPtrW(hwnd : HWND, nindex : i32) -> ULONG_PTR);
    unsafe { GetClassLongPtrW(hwnd, nindex) }
}
#[inline]
pub unsafe fn GetCursorPos(lppoint: LPPOINT) -> windows_core::BOOL {
    windows_core::link!("user32.dll" "system" fn GetCursorPos(lppoint : LPPOINT) -> windows_core::BOOL);
    unsafe { GetCursorPos(lppoint as _) }
}
#[inline]
pub unsafe fn GetDpiForWindow(hwnd: HWND) -> UINT {
    windows_core::link!("user32.dll" "system" fn GetDpiForWindow(hwnd : HWND) -> UINT);
    unsafe { GetDpiForWindow(hwnd) }
}
#[inline]
pub unsafe fn GetForegroundWindow() -> HWND {
    windows_core::link!("user32.dll" "system" fn GetForegroundWindow() -> HWND);
    unsafe { GetForegroundWindow() }
}
#[inline]
pub unsafe fn GetSysColor(nindex: i32) -> DWORD {
    windows_core::link!("user32.dll" "system" fn GetSysColor(nindex : i32) -> DWORD);
    unsafe { GetSysColor(nindex) }
}
#[inline]
pub unsafe fn GetSystemMetricsForDpi(nindex: i32, dpi: UINT) -> i32 {
    windows_core::link!("user32.dll" "system" fn GetSystemMetricsForDpi(nindex : i32, dpi : UINT) -> i32);
    unsafe { GetSystemMetricsForDpi(nindex, dpi) }
}
#[inline]
pub unsafe fn IsIconic(hwnd: HWND) -> windows_core::BOOL {
    windows_core::link!("user32.dll" "system" fn IsIconic(hwnd : HWND) -> windows_core::BOOL);
    unsafe { IsIconic(hwnd) }
}
#[inline]
pub unsafe fn LoadIconW<P1>(hinstance: Option<HINSTANCE>, lpiconname: P1) -> HICON
where
    P1: windows_core::Param<windows_core::PCWSTR>,
{
    windows_core::link!("user32.dll" "system" fn LoadIconW(hinstance : HINSTANCE, lpiconname : windows_core::PCWSTR) -> HICON);
    unsafe {
        LoadIconW(
            hinstance.unwrap_or(core::mem::zeroed()) as _,
            lpiconname.param().abi(),
        )
    }
}
#[inline]
pub unsafe fn MessageBeep(utype: UINT) -> windows_core::BOOL {
    windows_core::link!("user32.dll" "system" fn MessageBeep(utype : UINT) -> windows_core::BOOL);
    unsafe { MessageBeep(utype) }
}
#[inline]
pub unsafe fn PostMessageW(
    hwnd: Option<HWND>,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> windows_core::BOOL {
    windows_core::link!("user32.dll" "system" fn PostMessageW(hwnd : HWND, msg : UINT, wparam : WPARAM, lparam : LPARAM) -> windows_core::BOOL);
    unsafe {
        PostMessageW(
            hwnd.unwrap_or(core::mem::zeroed()) as _,
            msg,
            wparam,
            lparam,
        )
    }
}
#[inline]
pub unsafe fn RegisterWindowMessageW<P0>(lpstring: P0) -> UINT
where
    P0: windows_core::Param<windows_core::PCWSTR>,
{
    windows_core::link!("user32.dll" "system" fn RegisterWindowMessageW(lpstring : windows_core::PCWSTR) -> UINT);
    unsafe { RegisterWindowMessageW(lpstring.param().abi()) }
}
#[inline]
pub unsafe fn RemoveWindowSubclass(
    hwnd: HWND,
    pfnsubclass: SUBCLASSPROC,
    uidsubclass: UINT_PTR,
) -> windows_core::BOOL {
    windows_core::link!("comctl32.dll" "system" fn RemoveWindowSubclass(hwnd : HWND, pfnsubclass : SUBCLASSPROC, uidsubclass : UINT_PTR) -> windows_core::BOOL);
    unsafe { RemoveWindowSubclass(hwnd, pfnsubclass, uidsubclass) }
}
#[inline]
pub unsafe fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ {
    windows_core::link!("gdi32.dll" "system" fn SelectObject(hdc : HDC, h : HGDIOBJ) -> HGDIOBJ);
    unsafe { SelectObject(hdc, h) }
}
#[inline]
pub unsafe fn SetBkMode(hdc: HDC, mode: i32) -> i32 {
    windows_core::link!("gdi32.dll" "system" fn SetBkMode(hdc : HDC, mode : i32) -> i32);
    unsafe { SetBkMode(hdc, mode) }
}
#[inline]
pub unsafe fn SetCurrentProcessExplicitAppUserModelID<P0>(appid: P0) -> windows_core::HRESULT
where
    P0: windows_core::Param<windows_core::PCWSTR>,
{
    windows_core::link!("shell32.dll" "system" fn SetCurrentProcessExplicitAppUserModelID(appid : windows_core::PCWSTR) -> windows_core::HRESULT);
    unsafe { SetCurrentProcessExplicitAppUserModelID(appid.param().abi()) }
}
#[inline]
pub unsafe fn SetForegroundWindow(hwnd: HWND) -> windows_core::BOOL {
    windows_core::link!("user32.dll" "system" fn SetForegroundWindow(hwnd : HWND) -> windows_core::BOOL);
    unsafe { SetForegroundWindow(hwnd) }
}
#[inline]
pub unsafe fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF {
    windows_core::link!("gdi32.dll" "system" fn SetTextColor(hdc : HDC, color : COLORREF) -> COLORREF);
    unsafe { SetTextColor(hdc, color) }
}
#[inline]
pub unsafe fn SetWindowSubclass(
    hwnd: HWND,
    pfnsubclass: SUBCLASSPROC,
    uidsubclass: UINT_PTR,
    dwrefdata: DWORD_PTR,
) -> windows_core::BOOL {
    windows_core::link!("comctl32.dll" "system" fn SetWindowSubclass(hwnd : HWND, pfnsubclass : SUBCLASSPROC, uidsubclass : UINT_PTR, dwrefdata : DWORD_PTR) -> windows_core::BOOL);
    unsafe { SetWindowSubclass(hwnd, pfnsubclass, uidsubclass, dwrefdata) }
}
#[inline]
pub unsafe fn Shell_NotifyIconW(dwmessage: DWORD, lpdata: PNOTIFYICONDATAW) -> windows_core::BOOL {
    windows_core::link!("shell32.dll" "system" fn Shell_NotifyIconW(dwmessage : DWORD, lpdata : PNOTIFYICONDATAW) -> windows_core::BOOL);
    unsafe { Shell_NotifyIconW(dwmessage, lpdata) }
}
#[inline]
pub unsafe fn ShowWindow(hwnd: HWND, ncmdshow: i32) -> windows_core::BOOL {
    windows_core::link!("user32.dll" "system" fn ShowWindow(hwnd : HWND, ncmdshow : i32) -> windows_core::BOOL);
    unsafe { ShowWindow(hwnd, ncmdshow) }
}
#[inline]
pub unsafe fn TrackPopupMenu(
    hmenu: HMENU,
    uflags: UINT,
    x: i32,
    y: i32,
    nreserved: Option<i32>,
    hwnd: HWND,
    prcrect: Option<*const RECT>,
) -> windows_core::BOOL {
    windows_core::link!("user32.dll" "system" fn TrackPopupMenu(hmenu : HMENU, uflags : UINT, x : i32, y : i32, nreserved : i32, hwnd : HWND, prcrect : *const RECT) -> windows_core::BOOL);
    unsafe {
        TrackPopupMenu(
            hmenu,
            uflags,
            x,
            y,
            nreserved.unwrap_or(core::mem::zeroed()) as _,
            hwnd,
            prcrect.unwrap_or(core::mem::zeroed()) as _,
        )
    }
}
pub const ANTIALIASED_QUALITY: i32 = 4;
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BITMAPINFO {
    pub bmiHeader: BITMAPINFOHEADER,
    pub bmiColors: [RGBQUAD; 1],
}
impl Default for BITMAPINFO {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BITMAPINFOHEADER {
    pub biSize: DWORD,
    pub biWidth: LONG,
    pub biHeight: LONG,
    pub biPlanes: WORD,
    pub biBitCount: WORD,
    pub biCompression: DWORD,
    pub biSizeImage: DWORD,
    pub biXPelsPerMeter: LONG,
    pub biYPelsPerMeter: LONG,
    pub biClrUsed: DWORD,
    pub biClrImportant: DWORD,
}
pub const BI_RGB: i32 = 0;
pub type BYTE = u8;
pub const CLIP_DEFAULT_PRECIS: i32 = 0;
pub type CLSCTX = i32;
pub const CLSCTX_ACTIVATE_32_BIT_SERVER: CLSCTX = 262144;
pub const CLSCTX_ACTIVATE_64_BIT_SERVER: CLSCTX = 524288;
pub const CLSCTX_ACTIVATE_AAA_AS_IU: CLSCTX = 8388608;
pub const CLSCTX_ACTIVATE_ARM32_SERVER: CLSCTX = 33554432;
pub const CLSCTX_ACTIVATE_X86_SERVER: CLSCTX = 262144;
pub const CLSCTX_ALLOW_LOWER_TRUST_REGISTRATION: CLSCTX = 67108864;
pub const CLSCTX_APPCONTAINER: CLSCTX = 4194304;
pub const CLSCTX_DISABLE_AAA: CLSCTX = 32768;
pub const CLSCTX_DO_NOT_ELEVATE_SERVER: CLSCTX = 268435456;
pub const CLSCTX_ENABLE_AAA: CLSCTX = 65536;
pub const CLSCTX_ENABLE_CLOAKING: CLSCTX = 1048576;
pub const CLSCTX_ENABLE_CODE_DOWNLOAD: CLSCTX = 8192;
pub const CLSCTX_FROM_DEFAULT_CONTEXT: CLSCTX = 131072;
pub const CLSCTX_INPROC_HANDLER: CLSCTX = 2;
pub const CLSCTX_INPROC_HANDLER16: CLSCTX = 32;
pub const CLSCTX_INPROC_SERVER: CLSCTX = 1;
pub const CLSCTX_INPROC_SERVER16: CLSCTX = 8;
pub const CLSCTX_LOCAL_SERVER: CLSCTX = 4;
pub const CLSCTX_NO_CODE_DOWNLOAD: CLSCTX = 1024;
pub const CLSCTX_NO_CUSTOM_MARSHAL: CLSCTX = 4096;
pub const CLSCTX_NO_FAILURE_LOG: CLSCTX = 16384;
pub const CLSCTX_PS_DLL: CLSCTX = -2147483648;
pub const CLSCTX_REMOTE_SERVER: CLSCTX = 16;
pub const CLSCTX_RESERVED1: CLSCTX = 64;
pub const CLSCTX_RESERVED2: CLSCTX = 128;
pub const CLSCTX_RESERVED3: CLSCTX = 256;
pub const CLSCTX_RESERVED4: CLSCTX = 512;
pub const CLSCTX_RESERVED5: CLSCTX = 2048;
pub const CLSCTX_RESERVED6: CLSCTX = 16777216;
pub const CLSCTX_SERVER_MUST_BE_EQUAL_OR_GREATER_PRIVILEGE: CLSCTX = 134217728;
pub type COLORREF = u32;
pub const COLOR_HIGHLIGHT: i32 = 13;
pub const COLOR_HIGHLIGHTTEXT: i32 = 14;
pub const DEFAULT_CHARSET: i32 = 1;
pub const DEFAULT_PITCH: i32 = 0;
pub const DIB_RGB_COLORS: i32 = 0;
pub const DT_CENTER: i32 = 1;
pub const DT_NOPREFIX: i32 = 2048;
pub const DT_SINGLELINE: i32 = 32;
pub const DT_VCENTER: i32 = 4;
pub type DWORD = u32;
pub type DWORD_PTR = usize;
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FLASHWINFO {
    pub cbSize: UINT,
    pub hwnd: HWND,
    pub dwFlags: DWORD,
    pub uCount: UINT,
    pub dwTimeout: DWORD,
}
impl Default for FLASHWINFO {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub const FLASHW_STOP: i32 = 0;
pub const FLASHW_TRAY: i32 = 2;
pub const FW_SEMIBOLD: i32 = 600;
pub const GCLP_HICONSM: i32 = -34;
pub type HANDLE = *mut core::ffi::c_void;
pub type HBITMAP = *mut HBITMAP__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HBITMAP__ {
    pub unused: i32,
}
pub type HDC = *mut HDC__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HDC__ {
    pub unused: i32,
}
pub type HFONT = *mut HFONT__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HFONT__ {
    pub unused: i32,
}
pub type HGDIOBJ = *mut core::ffi::c_void;
pub type HICON = *mut HICON__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HICON__ {
    pub unused: i32,
}
pub type HIMAGELIST = *mut _IMAGELIST;
pub type HINSTANCE = *mut HINSTANCE__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HINSTANCE__ {
    pub unused: i32,
}
pub type HMENU = *mut HMENU__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HMENU__ {
    pub unused: i32,
}
pub type HWND = *mut HWND__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HWND__ {
    pub unused: i32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ICONINFO {
    pub fIcon: windows_core::BOOL,
    pub xHotspot: DWORD,
    pub yHotspot: DWORD,
    pub hbmMask: HBITMAP,
    pub hbmColor: HBITMAP,
}
impl Default for ICONINFO {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub const IDI_APPLICATION: windows_core::PCSTR = windows_core::PCSTR(32512 as _);
pub type IID = windows_core::GUID;
windows_core::imp::define_interface!(
    ITaskbarList,
    ITaskbarList_Vtbl,
    0x56fdf342_fd6d_11d0_958a_006097c9a090
);
windows_core::imp::interface_hierarchy!(ITaskbarList, windows_core::IUnknown);
impl ITaskbarList {
    pub unsafe fn HrInit(&self) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).HrInit)(windows_core::Interface::as_raw(self))
        }
    }
    pub unsafe fn AddTab(&self, hwnd: HWND) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).AddTab)(
                windows_core::Interface::as_raw(self),
                hwnd,
            )
        }
    }
    pub unsafe fn DeleteTab(&self, hwnd: HWND) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).DeleteTab)(
                windows_core::Interface::as_raw(self),
                hwnd,
            )
        }
    }
    pub unsafe fn ActivateTab(&self, hwnd: HWND) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).ActivateTab)(
                windows_core::Interface::as_raw(self),
                hwnd,
            )
        }
    }
    pub unsafe fn SetActiveAlt(&self, hwnd: HWND) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).SetActiveAlt)(
                windows_core::Interface::as_raw(self),
                hwnd,
            )
        }
    }
}
#[repr(C)]
pub struct ITaskbarList_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    pub HrInit: unsafe extern "system" fn(*mut core::ffi::c_void) -> windows_core::HRESULT,
    pub AddTab: unsafe extern "system" fn(*mut core::ffi::c_void, HWND) -> windows_core::HRESULT,
    pub DeleteTab: unsafe extern "system" fn(*mut core::ffi::c_void, HWND) -> windows_core::HRESULT,
    pub ActivateTab:
        unsafe extern "system" fn(*mut core::ffi::c_void, HWND) -> windows_core::HRESULT,
    pub SetActiveAlt:
        unsafe extern "system" fn(*mut core::ffi::c_void, HWND) -> windows_core::HRESULT,
}
pub trait ITaskbarList_Impl: windows_core::IUnknownImpl {
    fn HrInit(&self) -> windows_core::HRESULT;
    fn AddTab(&self, hwnd: HWND) -> windows_core::HRESULT;
    fn DeleteTab(&self, hwnd: HWND) -> windows_core::HRESULT;
    fn ActivateTab(&self, hwnd: HWND) -> windows_core::HRESULT;
    fn SetActiveAlt(&self, hwnd: HWND) -> windows_core::HRESULT;
}
impl ITaskbarList_Vtbl {
    pub const fn new<Identity: ITaskbarList_Impl, const OFFSET: isize>() -> Self {
        unsafe extern "system" fn HrInit<Identity: ITaskbarList_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                ITaskbarList_Impl::HrInit(this)
            }
        }
        unsafe extern "system" fn AddTab<Identity: ITaskbarList_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            hwnd: HWND,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                ITaskbarList_Impl::AddTab(this, core::mem::transmute_copy(&hwnd))
            }
        }
        unsafe extern "system" fn DeleteTab<Identity: ITaskbarList_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            hwnd: HWND,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                ITaskbarList_Impl::DeleteTab(this, core::mem::transmute_copy(&hwnd))
            }
        }
        unsafe extern "system" fn ActivateTab<Identity: ITaskbarList_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            hwnd: HWND,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                ITaskbarList_Impl::ActivateTab(this, core::mem::transmute_copy(&hwnd))
            }
        }
        unsafe extern "system" fn SetActiveAlt<Identity: ITaskbarList_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            hwnd: HWND,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                ITaskbarList_Impl::SetActiveAlt(this, core::mem::transmute_copy(&hwnd))
            }
        }
        Self {
            base__: windows_core::IUnknown_Vtbl::new::<Identity, OFFSET>(),
            HrInit: HrInit::<Identity, OFFSET>,
            AddTab: AddTab::<Identity, OFFSET>,
            DeleteTab: DeleteTab::<Identity, OFFSET>,
            ActivateTab: ActivateTab::<Identity, OFFSET>,
            SetActiveAlt: SetActiveAlt::<Identity, OFFSET>,
        }
    }
    pub fn matches(iid: &windows_core::GUID) -> bool {
        iid == &<ITaskbarList as windows_core::Interface>::IID
    }
}
impl windows_core::RuntimeName for ITaskbarList {}
windows_core::imp::define_interface!(
    ITaskbarList2,
    ITaskbarList2_Vtbl,
    0x602d4995_b13a_429b_a66e_1935e44f4317
);
impl core::ops::Deref for ITaskbarList2 {
    type Target = ITaskbarList;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(ITaskbarList2, windows_core::IUnknown, ITaskbarList);
#[repr(C)]
pub struct ITaskbarList2_Vtbl {
    pub base__: ITaskbarList_Vtbl,
    MarkFullscreenWindow: usize,
}
impl windows_core::RuntimeName for ITaskbarList2 {}
windows_core::imp::define_interface!(
    ITaskbarList3,
    ITaskbarList3_Vtbl,
    0xea1afb91_9e28_4b86_90e9_9e9f8a5eefaf
);
impl core::ops::Deref for ITaskbarList3 {
    type Target = ITaskbarList2;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(
    ITaskbarList3,
    windows_core::IUnknown,
    ITaskbarList,
    ITaskbarList2
);
impl ITaskbarList3 {
    pub unsafe fn SetProgressValue(
        &self,
        hwnd: HWND,
        ullcompleted: ULONGLONG,
        ulltotal: ULONGLONG,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).SetProgressValue)(
                windows_core::Interface::as_raw(self),
                hwnd,
                ullcompleted,
                ulltotal,
            )
        }
    }
    pub unsafe fn SetProgressState(&self, hwnd: HWND, tbpflags: TBPFLAG) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).SetProgressState)(
                windows_core::Interface::as_raw(self),
                hwnd,
                tbpflags,
            )
        }
    }
    pub unsafe fn RegisterTab(&self, hwndtab: HWND, hwndmdi: HWND) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).RegisterTab)(
                windows_core::Interface::as_raw(self),
                hwndtab,
                hwndmdi,
            )
        }
    }
    pub unsafe fn UnregisterTab(&self, hwndtab: HWND) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).UnregisterTab)(
                windows_core::Interface::as_raw(self),
                hwndtab,
            )
        }
    }
    pub unsafe fn SetTabOrder(
        &self,
        hwndtab: HWND,
        hwndinsertbefore: HWND,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).SetTabOrder)(
                windows_core::Interface::as_raw(self),
                hwndtab,
                hwndinsertbefore,
            )
        }
    }
    pub unsafe fn SetTabActive(
        &self,
        hwndtab: HWND,
        hwndmdi: HWND,
        dwreserved: DWORD,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).SetTabActive)(
                windows_core::Interface::as_raw(self),
                hwndtab,
                hwndmdi,
                dwreserved,
            )
        }
    }
    pub unsafe fn ThumbBarAddButtons(
        &self,
        hwnd: HWND,
        cbuttons: UINT,
        pbutton: LPTHUMBBUTTON,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).ThumbBarAddButtons)(
                windows_core::Interface::as_raw(self),
                hwnd,
                cbuttons,
                pbutton,
            )
        }
    }
    pub unsafe fn ThumbBarUpdateButtons(
        &self,
        hwnd: HWND,
        cbuttons: UINT,
        pbutton: LPTHUMBBUTTON,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).ThumbBarUpdateButtons)(
                windows_core::Interface::as_raw(self),
                hwnd,
                cbuttons,
                pbutton,
            )
        }
    }
    pub unsafe fn ThumbBarSetImageList(
        &self,
        hwnd: HWND,
        himl: Option<HIMAGELIST>,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).ThumbBarSetImageList)(
                windows_core::Interface::as_raw(self),
                hwnd,
                himl.unwrap_or(core::mem::zeroed()) as _,
            )
        }
    }
    pub unsafe fn SetOverlayIcon<P2>(
        &self,
        hwnd: HWND,
        hicon: HICON,
        pszdescription: P2,
    ) -> windows_core::HRESULT
    where
        P2: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetOverlayIcon)(
                windows_core::Interface::as_raw(self),
                hwnd,
                hicon,
                pszdescription.param().abi(),
            )
        }
    }
    pub unsafe fn SetThumbnailTooltip<P1>(&self, hwnd: HWND, psztip: P1) -> windows_core::HRESULT
    where
        P1: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetThumbnailTooltip)(
                windows_core::Interface::as_raw(self),
                hwnd,
                psztip.param().abi(),
            )
        }
    }
    pub unsafe fn SetThumbnailClip(&self, hwnd: HWND, prcclip: *mut RECT) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).SetThumbnailClip)(
                windows_core::Interface::as_raw(self),
                hwnd,
                prcclip,
            )
        }
    }
}
#[repr(C)]
pub struct ITaskbarList3_Vtbl {
    pub base__: ITaskbarList2_Vtbl,
    pub SetProgressValue: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        HWND,
        ULONGLONG,
        ULONGLONG,
    ) -> windows_core::HRESULT,
    pub SetProgressState:
        unsafe extern "system" fn(*mut core::ffi::c_void, HWND, TBPFLAG) -> windows_core::HRESULT,
    pub RegisterTab:
        unsafe extern "system" fn(*mut core::ffi::c_void, HWND, HWND) -> windows_core::HRESULT,
    pub UnregisterTab:
        unsafe extern "system" fn(*mut core::ffi::c_void, HWND) -> windows_core::HRESULT,
    pub SetTabOrder:
        unsafe extern "system" fn(*mut core::ffi::c_void, HWND, HWND) -> windows_core::HRESULT,
    pub SetTabActive: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        HWND,
        HWND,
        DWORD,
    ) -> windows_core::HRESULT,
    pub ThumbBarAddButtons: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        HWND,
        UINT,
        LPTHUMBBUTTON,
    ) -> windows_core::HRESULT,
    pub ThumbBarUpdateButtons: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        HWND,
        UINT,
        LPTHUMBBUTTON,
    ) -> windows_core::HRESULT,
    pub ThumbBarSetImageList: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        HWND,
        HIMAGELIST,
    ) -> windows_core::HRESULT,
    pub SetOverlayIcon: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        HWND,
        HICON,
        windows_core::PCWSTR,
    ) -> windows_core::HRESULT,
    pub SetThumbnailTooltip: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        HWND,
        windows_core::PCWSTR,
    ) -> windows_core::HRESULT,
    pub SetThumbnailClip:
        unsafe extern "system" fn(*mut core::ffi::c_void, HWND, *mut RECT) -> windows_core::HRESULT,
}
impl windows_core::RuntimeName for ITaskbarList3 {}
pub type LONG = i32;
pub type LPARAM = isize;
pub type LPPOINT = *mut POINT;
pub type LPRECT = *mut RECT;
pub type LPTHUMBBUTTON = *mut THUMBBUTTON;
pub type LPUNKNOWN = windows_core::IUnknown;
pub type LPVOID = *mut core::ffi::c_void;
pub type LRESULT = isize;
pub const MF_GRAYED: i32 = 1;
pub const MF_SEPARATOR: i32 = 2048;
pub const MF_STRING: i32 = 0;
pub const NIF_ICON: i32 = 2;
pub const NIF_INFO: i32 = 16;
pub const NIF_MESSAGE: i32 = 1;
pub const NIF_SHOWTIP: i32 = 128;
pub const NIF_TIP: i32 = 4;
pub const NIIF_INFO: i32 = 1;
pub const NIIF_RESPECT_QUIET_TIME: i32 = 128;
pub const NIM_ADD: i32 = 0;
pub const NIM_DELETE: i32 = 2;
pub const NIM_MODIFY: i32 = 1;
pub const NIM_SETVERSION: i32 = 4;
#[repr(C, packed(1))]
#[cfg(target_arch = "x86")]
#[derive(Clone, Copy)]
pub struct NOTIFYICONDATAW {
    pub cbSize: DWORD,
    pub hWnd: HWND,
    pub uID: UINT,
    pub uFlags: UINT,
    pub uCallbackMessage: UINT,
    pub hIcon: HICON,
    pub szTip: [WCHAR; 128],
    pub dwState: DWORD,
    pub dwStateMask: DWORD,
    pub szInfo: [WCHAR; 256],
    pub Anonymous: NOTIFYICONDATAW_0,
    pub szInfoTitle: [WCHAR; 64],
    pub dwInfoFlags: DWORD,
    pub guidItem: windows_core::GUID,
    pub hBalloonIcon: HICON,
}
#[cfg(target_arch = "x86")]
impl Default for NOTIFYICONDATAW {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C, packed(1))]
#[cfg(target_arch = "x86")]
#[derive(Clone, Copy)]
pub union NOTIFYICONDATAW_0 {
    pub uTimeout: UINT,
    pub uVersion: UINT,
}
#[cfg(target_arch = "x86")]
impl Default for NOTIFYICONDATAW_0 {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "arm64ec",
    target_arch = "x86_64"
))]
#[derive(Clone, Copy)]
pub struct NOTIFYICONDATAW {
    pub cbSize: DWORD,
    pub hWnd: HWND,
    pub uID: UINT,
    pub uFlags: UINT,
    pub uCallbackMessage: UINT,
    pub hIcon: HICON,
    pub szTip: [WCHAR; 128],
    pub dwState: DWORD,
    pub dwStateMask: DWORD,
    pub szInfo: [WCHAR; 256],
    pub Anonymous: NOTIFYICONDATAW_0,
    pub szInfoTitle: [WCHAR; 64],
    pub dwInfoFlags: DWORD,
    pub guidItem: windows_core::GUID,
    pub hBalloonIcon: HICON,
}
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "arm64ec",
    target_arch = "x86_64"
))]
impl Default for NOTIFYICONDATAW {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "arm64ec",
    target_arch = "x86_64"
))]
#[derive(Clone, Copy)]
pub union NOTIFYICONDATAW_0 {
    pub uTimeout: UINT,
    pub uVersion: UINT,
}
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "arm64ec",
    target_arch = "x86_64"
))]
impl Default for NOTIFYICONDATAW_0 {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub const NOTIFYICON_VERSION_4: i32 = 4;
pub const OUT_TT_PRECIS: i32 = 4;
pub type PFLASHWINFO = *mut FLASHWINFO;
pub type PICONINFO = *mut ICONINFO;
pub type PNOTIFYICONDATAW = *mut NOTIFYICONDATAW;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct POINT {
    pub x: LONG,
    pub y: LONG,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RECT {
    pub left: LONG,
    pub top: LONG,
    pub right: LONG,
    pub bottom: LONG,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RGBQUAD {
    pub rgbBlue: BYTE,
    pub rgbGreen: BYTE,
    pub rgbRed: BYTE,
    pub rgbReserved: BYTE,
}
pub const SM_CXSMICON: i32 = 49;
pub type SUBCLASSPROC = Option<
    unsafe extern "system" fn(
        hwnd: HWND,
        umsg: UINT,
        wparam: WPARAM,
        lparam: LPARAM,
        uidsubclass: UINT_PTR,
        dwrefdata: DWORD_PTR,
    ) -> LRESULT,
>;
pub const SW_HIDE: i32 = 0;
pub const SW_RESTORE: i32 = 9;
pub const SW_SHOW: i32 = 5;
pub type TBPFLAG = i32;
#[repr(C, packed(8))]
#[derive(Clone, Copy)]
pub struct THUMBBUTTON {
    pub dwMask: THUMBBUTTONMASK,
    pub iId: UINT,
    pub iBitmap: UINT,
    pub hIcon: HICON,
    pub szTip: [WCHAR; 260],
    pub dwFlags: THUMBBUTTONFLAGS,
}
impl Default for THUMBBUTTON {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub type THUMBBUTTONFLAGS = i32;
pub type THUMBBUTTONMASK = i32;
pub const TPM_NONOTIFY: i32 = 128;
pub const TPM_RETURNCMD: i32 = 256;
pub const TPM_RIGHTBUTTON: i32 = 2;
pub const TRANSPARENT: i32 = 1;
pub const TaskbarList: windows_core::GUID =
    windows_core::GUID::from_u128(0x56fdf344_fd6d_11d0_958a_006097c9a090);
pub type UINT = u32;
pub type UINT_PTR = usize;
pub type ULONGLONG = u64;
pub type ULONG_PTR = usize;
pub type WCHAR = u16;
pub const WM_APP: i32 = 32768;
pub const WM_CLOSE: i32 = 16;
pub const WM_DPICHANGED: i32 = 736;
pub const WM_SETTINGCHANGE: i32 = 26;
pub const WM_THEMECHANGED: i32 = 794;
pub type WORD = u16;
pub type WPARAM = usize;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct _IMAGELIST(pub u8);
