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
pub unsafe fn CoInitializeEx(pvreserved: Option<LPVOID>, dwcoinit: DWORD) -> windows_core::HRESULT {
    windows_core::link!("ole32.dll" "system" fn CoInitializeEx(pvreserved : LPVOID, dwcoinit : DWORD) -> windows_core::HRESULT);
    unsafe { CoInitializeEx(pvreserved.unwrap_or(core::mem::zeroed()) as _, dwcoinit) }
}
#[inline]
pub unsafe fn CoTaskMemFree(pv: LPVOID) {
    windows_core::link!("ole32.dll" "system" fn CoTaskMemFree(pv : LPVOID));
    unsafe { CoTaskMemFree(pv as _) }
}
#[inline]
pub unsafe fn CoUninitialize() {
    windows_core::link!("ole32.dll" "system" fn CoUninitialize());
    unsafe { CoUninitialize() }
}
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
pub type COINIT = i32;
pub const COINIT_APARTMENTTHREADED: COINIT = 2;
pub const COINIT_DISABLE_OLE1DDE: COINIT = 4;
pub const COINIT_MULTITHREADED: COINIT = 0;
pub const COINIT_SPEED_OVER_MEMORY: COINIT = 8;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct COMDLG_FILTERSPEC {
    pub pszName: windows_core::PCWSTR,
    pub pszSpec: windows_core::PCWSTR,
}
pub type DWORD = u32;
pub type FDAP = i32;
pub type FILEOPENDIALOGOPTIONS = u32;
pub const FOS_ALLOWMULTISELECT: _FILEOPENDIALOGOPTIONS = 512;
pub const FOS_FILEMUSTEXIST: _FILEOPENDIALOGOPTIONS = 4096;
pub const FOS_FORCEFILESYSTEM: _FILEOPENDIALOGOPTIONS = 64;
pub const FOS_NOREADONLYRETURN: _FILEOPENDIALOGOPTIONS = 32768;
pub const FOS_OVERWRITEPROMPT: _FILEOPENDIALOGOPTIONS = 2;
pub const FOS_PATHMUSTEXIST: _FILEOPENDIALOGOPTIONS = 2048;
pub const FOS_STRICTFILETYPES: _FILEOPENDIALOGOPTIONS = 4;
pub const FileOpenDialog: windows_core::GUID =
    windows_core::GUID::from_u128(0xdc1c5a9c_e88a_4dde_a5a1_60f82a20aef7);
pub const FileSaveDialog: windows_core::GUID =
    windows_core::GUID::from_u128(0xc0b4e2f3_ba21_4773_8dba_335ec946eb8b);
pub type GETPROPERTYSTOREFLAGS = i32;
pub type HWND = *mut HWND__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HWND__ {
    pub unused: i32,
}
windows_core::imp::define_interface!(
    IBindCtx,
    IBindCtx_Vtbl,
    0x0000000e_0000_0000_c000_000000000046
);
windows_core::imp::interface_hierarchy!(IBindCtx, windows_core::IUnknown);
#[repr(C)]
pub struct IBindCtx_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    RegisterObjectBound: usize,
    RevokeObjectBound: usize,
    ReleaseBoundObjects: usize,
    SetBindOptions: usize,
    GetBindOptions: usize,
    GetRunningObjectTable: usize,
    RegisterObjectParam: usize,
    GetObjectParam: usize,
    EnumObjectParam: usize,
    RevokeObjectParam: usize,
}
impl windows_core::RuntimeName for IBindCtx {}
windows_core::imp::define_interface!(
    IEnumShellItems,
    IEnumShellItems_Vtbl,
    0x70629033_e363_4a28_a567_0db78006e6d7
);
windows_core::imp::interface_hierarchy!(IEnumShellItems, windows_core::IUnknown);
#[repr(C)]
pub struct IEnumShellItems_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    Next: usize,
    Skip: usize,
    Reset: usize,
    Clone: usize,
}
impl windows_core::RuntimeName for IEnumShellItems {}
windows_core::imp::define_interface!(
    IFileDialog,
    IFileDialog_Vtbl,
    0x42f85136_db7e_439c_85f1_e4075d135fc8
);
impl core::ops::Deref for IFileDialog {
    type Target = IModalWindow;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(IFileDialog, windows_core::IUnknown, IModalWindow);
impl IFileDialog {
    pub unsafe fn SetFileTypes(
        &self,
        cfiletypes: UINT,
        rgfilterspec: *const COMDLG_FILTERSPEC,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).SetFileTypes)(
                windows_core::Interface::as_raw(self),
                cfiletypes,
                rgfilterspec,
            )
        }
    }
    pub unsafe fn SetFileTypeIndex(&self, ifiletype: UINT) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).SetFileTypeIndex)(
                windows_core::Interface::as_raw(self),
                ifiletype,
            )
        }
    }
    pub unsafe fn GetFileTypeIndex(&self, pifiletype: *mut UINT) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).GetFileTypeIndex)(
                windows_core::Interface::as_raw(self),
                pifiletype as _,
            )
        }
    }
    pub unsafe fn Advise<P0>(&self, pfde: P0, pdwcookie: *mut DWORD) -> windows_core::HRESULT
    where
        P0: windows_core::Param<IFileDialogEvents>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).Advise)(
                windows_core::Interface::as_raw(self),
                pfde.param().abi(),
                pdwcookie as _,
            )
        }
    }
    pub unsafe fn Unadvise(&self, dwcookie: DWORD) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).Unadvise)(
                windows_core::Interface::as_raw(self),
                dwcookie,
            )
        }
    }
    pub unsafe fn SetOptions(&self, fos: FILEOPENDIALOGOPTIONS) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).SetOptions)(
                windows_core::Interface::as_raw(self),
                fos,
            )
        }
    }
    pub unsafe fn GetOptions(&self, pfos: *mut FILEOPENDIALOGOPTIONS) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).GetOptions)(
                windows_core::Interface::as_raw(self),
                pfos as _,
            )
        }
    }
    pub unsafe fn SetDefaultFolder<P0>(&self, psi: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<IShellItem>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetDefaultFolder)(
                windows_core::Interface::as_raw(self),
                psi.param().abi(),
            )
        }
    }
    pub unsafe fn SetFolder<P0>(&self, psi: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<IShellItem>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetFolder)(
                windows_core::Interface::as_raw(self),
                psi.param().abi(),
            )
        }
    }
    pub unsafe fn GetFolder(&self) -> windows_core::Result<IShellItem> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetFolder)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub unsafe fn GetCurrentSelection(&self) -> windows_core::Result<IShellItem> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetCurrentSelection)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub unsafe fn SetFileName<P0>(&self, pszname: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetFileName)(
                windows_core::Interface::as_raw(self),
                pszname.param().abi(),
            )
        }
    }
    pub unsafe fn GetFileName(&self, pszname: *mut windows_core::PWSTR) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).GetFileName)(
                windows_core::Interface::as_raw(self),
                pszname as _,
            )
        }
    }
    pub unsafe fn SetTitle<P0>(&self, psztitle: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetTitle)(
                windows_core::Interface::as_raw(self),
                psztitle.param().abi(),
            )
        }
    }
    pub unsafe fn SetOkButtonLabel<P0>(&self, psztext: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetOkButtonLabel)(
                windows_core::Interface::as_raw(self),
                psztext.param().abi(),
            )
        }
    }
    pub unsafe fn SetFileNameLabel<P0>(&self, pszlabel: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetFileNameLabel)(
                windows_core::Interface::as_raw(self),
                pszlabel.param().abi(),
            )
        }
    }
    pub unsafe fn GetResult(&self) -> windows_core::Result<IShellItem> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetResult)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub unsafe fn AddPlace<P0>(&self, psi: P0, fdap: FDAP) -> windows_core::HRESULT
    where
        P0: windows_core::Param<IShellItem>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).AddPlace)(
                windows_core::Interface::as_raw(self),
                psi.param().abi(),
                fdap,
            )
        }
    }
    pub unsafe fn SetDefaultExtension<P0>(&self, pszdefaultextension: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetDefaultExtension)(
                windows_core::Interface::as_raw(self),
                pszdefaultextension.param().abi(),
            )
        }
    }
    pub unsafe fn Close(&self, hr: windows_core::HRESULT) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).Close)(windows_core::Interface::as_raw(self), hr)
        }
    }
    pub unsafe fn SetClientGuid(&self, guid: *const windows_core::GUID) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).SetClientGuid)(
                windows_core::Interface::as_raw(self),
                guid,
            )
        }
    }
    pub unsafe fn ClearClientData(&self) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).ClearClientData)(
                windows_core::Interface::as_raw(self),
            )
        }
    }
    pub unsafe fn SetFilter<P0>(&self, pfilter: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<IShellItemFilter>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetFilter)(
                windows_core::Interface::as_raw(self),
                pfilter.param().abi(),
            )
        }
    }
}
#[repr(C)]
pub struct IFileDialog_Vtbl {
    pub base__: IModalWindow_Vtbl,
    pub SetFileTypes: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        UINT,
        *const COMDLG_FILTERSPEC,
    ) -> windows_core::HRESULT,
    pub SetFileTypeIndex:
        unsafe extern "system" fn(*mut core::ffi::c_void, UINT) -> windows_core::HRESULT,
    pub GetFileTypeIndex:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut UINT) -> windows_core::HRESULT,
    pub Advise: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut DWORD,
    ) -> windows_core::HRESULT,
    pub Unadvise: unsafe extern "system" fn(*mut core::ffi::c_void, DWORD) -> windows_core::HRESULT,
    pub SetOptions: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        FILEOPENDIALOGOPTIONS,
    ) -> windows_core::HRESULT,
    pub GetOptions: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut FILEOPENDIALOGOPTIONS,
    ) -> windows_core::HRESULT,
    pub SetDefaultFolder: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub SetFolder: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub GetFolder: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub GetCurrentSelection: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub SetFileName: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::PCWSTR,
    ) -> windows_core::HRESULT,
    pub GetFileName: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut windows_core::PWSTR,
    ) -> windows_core::HRESULT,
    pub SetTitle: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::PCWSTR,
    ) -> windows_core::HRESULT,
    pub SetOkButtonLabel: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::PCWSTR,
    ) -> windows_core::HRESULT,
    pub SetFileNameLabel: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::PCWSTR,
    ) -> windows_core::HRESULT,
    pub GetResult: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub AddPlace: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        FDAP,
    ) -> windows_core::HRESULT,
    pub SetDefaultExtension: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::PCWSTR,
    ) -> windows_core::HRESULT,
    pub Close: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::HRESULT,
    ) -> windows_core::HRESULT,
    pub SetClientGuid: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *const windows_core::GUID,
    ) -> windows_core::HRESULT,
    pub ClearClientData: unsafe extern "system" fn(*mut core::ffi::c_void) -> windows_core::HRESULT,
    pub SetFilter: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
pub trait IFileDialog_Impl: IModalWindow_Impl {
    fn SetFileTypes(
        &self,
        cfiletypes: UINT,
        rgfilterspec: *const COMDLG_FILTERSPEC,
    ) -> windows_core::HRESULT;
    fn SetFileTypeIndex(&self, ifiletype: UINT) -> windows_core::HRESULT;
    fn GetFileTypeIndex(&self, pifiletype: *mut UINT) -> windows_core::HRESULT;
    fn Advise(
        &self,
        pfde: windows_core::Ref<IFileDialogEvents>,
        pdwcookie: *mut DWORD,
    ) -> windows_core::HRESULT;
    fn Unadvise(&self, dwcookie: DWORD) -> windows_core::HRESULT;
    fn SetOptions(&self, fos: FILEOPENDIALOGOPTIONS) -> windows_core::HRESULT;
    fn GetOptions(&self, pfos: *mut FILEOPENDIALOGOPTIONS) -> windows_core::HRESULT;
    fn SetDefaultFolder(&self, psi: windows_core::Ref<IShellItem>) -> windows_core::HRESULT;
    fn SetFolder(&self, psi: windows_core::Ref<IShellItem>) -> windows_core::HRESULT;
    fn GetFolder(&self) -> windows_core::Result<IShellItem>;
    fn GetCurrentSelection(&self) -> windows_core::Result<IShellItem>;
    fn SetFileName(&self, pszname: &windows_core::PCWSTR) -> windows_core::HRESULT;
    fn GetFileName(&self, pszname: *mut windows_core::PWSTR) -> windows_core::HRESULT;
    fn SetTitle(&self, psztitle: &windows_core::PCWSTR) -> windows_core::HRESULT;
    fn SetOkButtonLabel(&self, psztext: &windows_core::PCWSTR) -> windows_core::HRESULT;
    fn SetFileNameLabel(&self, pszlabel: &windows_core::PCWSTR) -> windows_core::HRESULT;
    fn GetResult(&self) -> windows_core::Result<IShellItem>;
    fn AddPlace(&self, psi: windows_core::Ref<IShellItem>, fdap: FDAP) -> windows_core::HRESULT;
    fn SetDefaultExtension(
        &self,
        pszdefaultextension: &windows_core::PCWSTR,
    ) -> windows_core::HRESULT;
    fn Close(&self, hr: windows_core::HRESULT) -> windows_core::HRESULT;
    fn SetClientGuid(&self, guid: *const windows_core::GUID) -> windows_core::HRESULT;
    fn ClearClientData(&self) -> windows_core::HRESULT;
    fn SetFilter(&self, pfilter: windows_core::Ref<IShellItemFilter>) -> windows_core::HRESULT;
}
impl IFileDialog_Vtbl {
    pub const fn new<Identity: IFileDialog_Impl, const OFFSET: isize>() -> Self {
        unsafe extern "system" fn SetFileTypes<Identity: IFileDialog_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            cfiletypes: UINT,
            rgfilterspec: *const COMDLG_FILTERSPEC,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::SetFileTypes(
                    this,
                    core::mem::transmute_copy(&cfiletypes),
                    core::mem::transmute_copy(&rgfilterspec),
                )
            }
        }
        unsafe extern "system" fn SetFileTypeIndex<
            Identity: IFileDialog_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            ifiletype: UINT,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::SetFileTypeIndex(this, core::mem::transmute_copy(&ifiletype))
            }
        }
        unsafe extern "system" fn GetFileTypeIndex<
            Identity: IFileDialog_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            pifiletype: *mut UINT,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::GetFileTypeIndex(this, core::mem::transmute_copy(&pifiletype))
            }
        }
        unsafe extern "system" fn Advise<Identity: IFileDialog_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            pfde: *mut core::ffi::c_void,
            pdwcookie: *mut DWORD,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::Advise(
                    this,
                    core::mem::transmute_copy(&pfde),
                    core::mem::transmute_copy(&pdwcookie),
                )
            }
        }
        unsafe extern "system" fn Unadvise<Identity: IFileDialog_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            dwcookie: DWORD,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::Unadvise(this, core::mem::transmute_copy(&dwcookie))
            }
        }
        unsafe extern "system" fn SetOptions<Identity: IFileDialog_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            fos: FILEOPENDIALOGOPTIONS,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::SetOptions(this, core::mem::transmute_copy(&fos))
            }
        }
        unsafe extern "system" fn GetOptions<Identity: IFileDialog_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            pfos: *mut FILEOPENDIALOGOPTIONS,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::GetOptions(this, core::mem::transmute_copy(&pfos))
            }
        }
        unsafe extern "system" fn SetDefaultFolder<
            Identity: IFileDialog_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            psi: *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::SetDefaultFolder(this, core::mem::transmute_copy(&psi))
            }
        }
        unsafe extern "system" fn SetFolder<Identity: IFileDialog_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            psi: *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::SetFolder(this, core::mem::transmute_copy(&psi))
            }
        }
        unsafe extern "system" fn GetFolder<Identity: IFileDialog_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            ppsi: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IFileDialog_Impl::GetFolder(this) {
                    Ok(ok__) => {
                        ppsi.cast::<IShellItem>().write(ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        ppsi.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        unsafe extern "system" fn GetCurrentSelection<
            Identity: IFileDialog_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            ppsi: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IFileDialog_Impl::GetCurrentSelection(this) {
                    Ok(ok__) => {
                        ppsi.cast::<IShellItem>().write(ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        ppsi.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        unsafe extern "system" fn SetFileName<Identity: IFileDialog_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            pszname: windows_core::PCWSTR,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::SetFileName(this, &*(&raw const pszname).cast())
            }
        }
        unsafe extern "system" fn GetFileName<Identity: IFileDialog_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            pszname: *mut windows_core::PWSTR,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::GetFileName(this, core::mem::transmute_copy(&pszname))
            }
        }
        unsafe extern "system" fn SetTitle<Identity: IFileDialog_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            psztitle: windows_core::PCWSTR,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::SetTitle(this, &*(&raw const psztitle).cast())
            }
        }
        unsafe extern "system" fn SetOkButtonLabel<
            Identity: IFileDialog_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            psztext: windows_core::PCWSTR,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::SetOkButtonLabel(this, &*(&raw const psztext).cast())
            }
        }
        unsafe extern "system" fn SetFileNameLabel<
            Identity: IFileDialog_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            pszlabel: windows_core::PCWSTR,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::SetFileNameLabel(this, &*(&raw const pszlabel).cast())
            }
        }
        unsafe extern "system" fn GetResult<Identity: IFileDialog_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            ppsi: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IFileDialog_Impl::GetResult(this) {
                    Ok(ok__) => {
                        ppsi.cast::<IShellItem>().write(ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        ppsi.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        unsafe extern "system" fn AddPlace<Identity: IFileDialog_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            psi: *mut core::ffi::c_void,
            fdap: FDAP,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::AddPlace(
                    this,
                    core::mem::transmute_copy(&psi),
                    core::mem::transmute_copy(&fdap),
                )
            }
        }
        unsafe extern "system" fn SetDefaultExtension<
            Identity: IFileDialog_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            pszdefaultextension: windows_core::PCWSTR,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::SetDefaultExtension(
                    this,
                    &*(&raw const pszdefaultextension).cast(),
                )
            }
        }
        unsafe extern "system" fn Close<Identity: IFileDialog_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            hr: windows_core::HRESULT,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::Close(this, core::mem::transmute_copy(&hr))
            }
        }
        unsafe extern "system" fn SetClientGuid<Identity: IFileDialog_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            guid: *const windows_core::GUID,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::SetClientGuid(this, core::mem::transmute_copy(&guid))
            }
        }
        unsafe extern "system" fn ClearClientData<
            Identity: IFileDialog_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::ClearClientData(this)
            }
        }
        unsafe extern "system" fn SetFilter<Identity: IFileDialog_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            pfilter: *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileDialog_Impl::SetFilter(this, core::mem::transmute_copy(&pfilter))
            }
        }
        Self {
            base__: IModalWindow_Vtbl::new::<Identity, OFFSET>(),
            SetFileTypes: SetFileTypes::<Identity, OFFSET>,
            SetFileTypeIndex: SetFileTypeIndex::<Identity, OFFSET>,
            GetFileTypeIndex: GetFileTypeIndex::<Identity, OFFSET>,
            Advise: Advise::<Identity, OFFSET>,
            Unadvise: Unadvise::<Identity, OFFSET>,
            SetOptions: SetOptions::<Identity, OFFSET>,
            GetOptions: GetOptions::<Identity, OFFSET>,
            SetDefaultFolder: SetDefaultFolder::<Identity, OFFSET>,
            SetFolder: SetFolder::<Identity, OFFSET>,
            GetFolder: GetFolder::<Identity, OFFSET>,
            GetCurrentSelection: GetCurrentSelection::<Identity, OFFSET>,
            SetFileName: SetFileName::<Identity, OFFSET>,
            GetFileName: GetFileName::<Identity, OFFSET>,
            SetTitle: SetTitle::<Identity, OFFSET>,
            SetOkButtonLabel: SetOkButtonLabel::<Identity, OFFSET>,
            SetFileNameLabel: SetFileNameLabel::<Identity, OFFSET>,
            GetResult: GetResult::<Identity, OFFSET>,
            AddPlace: AddPlace::<Identity, OFFSET>,
            SetDefaultExtension: SetDefaultExtension::<Identity, OFFSET>,
            Close: Close::<Identity, OFFSET>,
            SetClientGuid: SetClientGuid::<Identity, OFFSET>,
            ClearClientData: ClearClientData::<Identity, OFFSET>,
            SetFilter: SetFilter::<Identity, OFFSET>,
        }
    }
    pub fn matches(iid: &windows_core::GUID) -> bool {
        iid == &<IFileDialog as windows_core::Interface>::IID || IModalWindow_Vtbl::matches(iid)
    }
}
impl windows_core::RuntimeName for IFileDialog {}
windows_core::imp::define_interface!(
    IFileDialogEvents,
    IFileDialogEvents_Vtbl,
    0x973510db_7d7f_452b_8975_74a85828d354
);
windows_core::imp::interface_hierarchy!(IFileDialogEvents, windows_core::IUnknown);
#[repr(C)]
pub struct IFileDialogEvents_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    OnFileOk: usize,
    OnFolderChanging: usize,
    OnFolderChange: usize,
    OnSelectionChange: usize,
    OnShareViolation: usize,
    OnTypeChange: usize,
    OnOverwrite: usize,
}
impl windows_core::RuntimeName for IFileDialogEvents {}
windows_core::imp::define_interface!(
    IFileOpenDialog,
    IFileOpenDialog_Vtbl,
    0xd57c7288_d4ad_4768_be02_9d969532d960
);
impl core::ops::Deref for IFileOpenDialog {
    type Target = IFileDialog;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(
    IFileOpenDialog,
    windows_core::IUnknown,
    IModalWindow,
    IFileDialog
);
impl IFileOpenDialog {
    pub unsafe fn GetResults(&self) -> windows_core::Result<IShellItemArray> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetResults)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub unsafe fn GetSelectedItems(&self) -> windows_core::Result<IShellItemArray> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetSelectedItems)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
#[repr(C)]
pub struct IFileOpenDialog_Vtbl {
    pub base__: IFileDialog_Vtbl,
    pub GetResults: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub GetSelectedItems: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
pub trait IFileOpenDialog_Impl: IFileDialog_Impl {
    fn GetResults(&self) -> windows_core::Result<IShellItemArray>;
    fn GetSelectedItems(&self) -> windows_core::Result<IShellItemArray>;
}
impl IFileOpenDialog_Vtbl {
    pub const fn new<Identity: IFileOpenDialog_Impl, const OFFSET: isize>() -> Self {
        unsafe extern "system" fn GetResults<
            Identity: IFileOpenDialog_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            ppenum: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IFileOpenDialog_Impl::GetResults(this) {
                    Ok(ok__) => {
                        ppenum.cast::<IShellItemArray>().write(ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        ppenum.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        unsafe extern "system" fn GetSelectedItems<
            Identity: IFileOpenDialog_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            ppsai: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IFileOpenDialog_Impl::GetSelectedItems(this) {
                    Ok(ok__) => {
                        ppsai.cast::<IShellItemArray>().write(ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        ppsai.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        Self {
            base__: IFileDialog_Vtbl::new::<Identity, OFFSET>(),
            GetResults: GetResults::<Identity, OFFSET>,
            GetSelectedItems: GetSelectedItems::<Identity, OFFSET>,
        }
    }
    pub fn matches(iid: &windows_core::GUID) -> bool {
        iid == &<IFileOpenDialog as windows_core::Interface>::IID || IFileDialog_Vtbl::matches(iid)
    }
}
impl windows_core::RuntimeName for IFileOpenDialog {}
windows_core::imp::define_interface!(
    IFileOperationProgressSink,
    IFileOperationProgressSink_Vtbl,
    0x04b0f1a7_9490_44bc_96e1_4296a31252e2
);
windows_core::imp::interface_hierarchy!(IFileOperationProgressSink, windows_core::IUnknown);
#[repr(C)]
pub struct IFileOperationProgressSink_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    StartOperations: usize,
    FinishOperations: usize,
    PreRenameItem: usize,
    PostRenameItem: usize,
    PreMoveItem: usize,
    PostMoveItem: usize,
    PreCopyItem: usize,
    PostCopyItem: usize,
    PreDeleteItem: usize,
    PostDeleteItem: usize,
    PreNewItem: usize,
    PostNewItem: usize,
    UpdateProgress: usize,
    ResetTimer: usize,
    PauseTimer: usize,
    ResumeTimer: usize,
}
impl windows_core::RuntimeName for IFileOperationProgressSink {}
windows_core::imp::define_interface!(
    IFileSaveDialog,
    IFileSaveDialog_Vtbl,
    0x84bccd23_5fde_4cdb_aea4_af64b83d78ab
);
impl core::ops::Deref for IFileSaveDialog {
    type Target = IFileDialog;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(
    IFileSaveDialog,
    windows_core::IUnknown,
    IModalWindow,
    IFileDialog
);
impl IFileSaveDialog {
    pub unsafe fn SetSaveAsItem<P0>(&self, psi: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<IShellItem>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetSaveAsItem)(
                windows_core::Interface::as_raw(self),
                psi.param().abi(),
            )
        }
    }
    pub unsafe fn SetProperties<P0>(&self, pstore: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<IPropertyStore>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetProperties)(
                windows_core::Interface::as_raw(self),
                pstore.param().abi(),
            )
        }
    }
    pub unsafe fn SetCollectedProperties<P0>(
        &self,
        plist: P0,
        fappenddefault: bool,
    ) -> windows_core::HRESULT
    where
        P0: windows_core::Param<IPropertyDescriptionList>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetCollectedProperties)(
                windows_core::Interface::as_raw(self),
                plist.param().abi(),
                fappenddefault.into(),
            )
        }
    }
    pub unsafe fn GetProperties(&self) -> windows_core::Result<IPropertyStore> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetProperties)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub unsafe fn ApplyProperties<P0, P1, P3>(
        &self,
        psi: P0,
        pstore: P1,
        hwnd: Option<HWND>,
        psink: P3,
    ) -> windows_core::HRESULT
    where
        P0: windows_core::Param<IShellItem>,
        P1: windows_core::Param<IPropertyStore>,
        P3: windows_core::Param<IFileOperationProgressSink>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).ApplyProperties)(
                windows_core::Interface::as_raw(self),
                psi.param().abi(),
                pstore.param().abi(),
                hwnd.unwrap_or(core::mem::zeroed()) as _,
                psink.param().abi(),
            )
        }
    }
}
#[repr(C)]
pub struct IFileSaveDialog_Vtbl {
    pub base__: IFileDialog_Vtbl,
    pub SetSaveAsItem: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub SetProperties: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub SetCollectedProperties: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        windows_core::BOOL,
    ) -> windows_core::HRESULT,
    pub GetProperties: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub ApplyProperties: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        HWND,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
pub trait IFileSaveDialog_Impl: IFileDialog_Impl {
    fn SetSaveAsItem(&self, psi: windows_core::Ref<IShellItem>) -> windows_core::HRESULT;
    fn SetProperties(&self, pstore: windows_core::Ref<IPropertyStore>) -> windows_core::HRESULT;
    fn SetCollectedProperties(
        &self,
        plist: windows_core::Ref<IPropertyDescriptionList>,
        fappenddefault: windows_core::BOOL,
    ) -> windows_core::HRESULT;
    fn GetProperties(&self) -> windows_core::Result<IPropertyStore>;
    fn ApplyProperties(
        &self,
        psi: windows_core::Ref<IShellItem>,
        pstore: windows_core::Ref<IPropertyStore>,
        hwnd: HWND,
        psink: windows_core::Ref<IFileOperationProgressSink>,
    ) -> windows_core::HRESULT;
}
impl IFileSaveDialog_Vtbl {
    pub const fn new<Identity: IFileSaveDialog_Impl, const OFFSET: isize>() -> Self {
        unsafe extern "system" fn SetSaveAsItem<
            Identity: IFileSaveDialog_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            psi: *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileSaveDialog_Impl::SetSaveAsItem(this, core::mem::transmute_copy(&psi))
            }
        }
        unsafe extern "system" fn SetProperties<
            Identity: IFileSaveDialog_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            pstore: *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileSaveDialog_Impl::SetProperties(this, core::mem::transmute_copy(&pstore))
            }
        }
        unsafe extern "system" fn SetCollectedProperties<
            Identity: IFileSaveDialog_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            plist: *mut core::ffi::c_void,
            fappenddefault: windows_core::BOOL,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileSaveDialog_Impl::SetCollectedProperties(
                    this,
                    core::mem::transmute_copy(&plist),
                    core::mem::transmute_copy(&fappenddefault),
                )
            }
        }
        unsafe extern "system" fn GetProperties<
            Identity: IFileSaveDialog_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            ppstore: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IFileSaveDialog_Impl::GetProperties(this) {
                    Ok(ok__) => {
                        ppstore.cast::<IPropertyStore>().write(ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        ppstore.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        unsafe extern "system" fn ApplyProperties<
            Identity: IFileSaveDialog_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            psi: *mut core::ffi::c_void,
            pstore: *mut core::ffi::c_void,
            hwnd: HWND,
            psink: *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IFileSaveDialog_Impl::ApplyProperties(
                    this,
                    core::mem::transmute_copy(&psi),
                    core::mem::transmute_copy(&pstore),
                    core::mem::transmute_copy(&hwnd),
                    core::mem::transmute_copy(&psink),
                )
            }
        }
        Self {
            base__: IFileDialog_Vtbl::new::<Identity, OFFSET>(),
            SetSaveAsItem: SetSaveAsItem::<Identity, OFFSET>,
            SetProperties: SetProperties::<Identity, OFFSET>,
            SetCollectedProperties: SetCollectedProperties::<Identity, OFFSET>,
            GetProperties: GetProperties::<Identity, OFFSET>,
            ApplyProperties: ApplyProperties::<Identity, OFFSET>,
        }
    }
    pub fn matches(iid: &windows_core::GUID) -> bool {
        iid == &<IFileSaveDialog as windows_core::Interface>::IID || IFileDialog_Vtbl::matches(iid)
    }
}
impl windows_core::RuntimeName for IFileSaveDialog {}
pub type IID = windows_core::GUID;
windows_core::imp::define_interface!(
    IModalWindow,
    IModalWindow_Vtbl,
    0xb4db1657_70d7_485e_8e3e_6fcb5a5c1802
);
windows_core::imp::interface_hierarchy!(IModalWindow, windows_core::IUnknown);
impl IModalWindow {
    pub unsafe fn Show(&self, hwndowner: Option<HWND>) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).Show)(
                windows_core::Interface::as_raw(self),
                hwndowner.unwrap_or(core::mem::zeroed()) as _,
            )
        }
    }
}
#[repr(C)]
pub struct IModalWindow_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    pub Show: unsafe extern "system" fn(*mut core::ffi::c_void, HWND) -> windows_core::HRESULT,
}
pub trait IModalWindow_Impl: windows_core::IUnknownImpl {
    fn Show(&self, hwndowner: HWND) -> windows_core::HRESULT;
}
impl IModalWindow_Vtbl {
    pub const fn new<Identity: IModalWindow_Impl, const OFFSET: isize>() -> Self {
        unsafe extern "system" fn Show<Identity: IModalWindow_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            hwndowner: HWND,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IModalWindow_Impl::Show(this, core::mem::transmute_copy(&hwndowner))
            }
        }
        Self {
            base__: windows_core::IUnknown_Vtbl::new::<Identity, OFFSET>(),
            Show: Show::<Identity, OFFSET>,
        }
    }
    pub fn matches(iid: &windows_core::GUID) -> bool {
        iid == &<IModalWindow as windows_core::Interface>::IID
    }
}
impl windows_core::RuntimeName for IModalWindow {}
windows_core::imp::define_interface!(
    IPropertyDescriptionList,
    IPropertyDescriptionList_Vtbl,
    0x1f9fc1d0_c39b_4b26_817f_011967d3440e
);
windows_core::imp::interface_hierarchy!(IPropertyDescriptionList, windows_core::IUnknown);
#[repr(C)]
pub struct IPropertyDescriptionList_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    GetCount: usize,
    GetAt: usize,
}
impl windows_core::RuntimeName for IPropertyDescriptionList {}
windows_core::imp::define_interface!(
    IPropertyStore,
    IPropertyStore_Vtbl,
    0x886d8eeb_8cf2_4446_8d02_cdba1dbdcf99
);
windows_core::imp::interface_hierarchy!(IPropertyStore, windows_core::IUnknown);
#[repr(C)]
pub struct IPropertyStore_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    GetCount: usize,
    GetAt: usize,
    GetValue: usize,
    SetValue: usize,
    Commit: usize,
}
impl windows_core::RuntimeName for IPropertyStore {}
windows_core::imp::define_interface!(
    IShellItem,
    IShellItem_Vtbl,
    0x43826d1e_e718_42ee_bc55_a1e261c37bfe
);
windows_core::imp::interface_hierarchy!(IShellItem, windows_core::IUnknown);
impl IShellItem {
    pub unsafe fn BindToHandler<P0, T>(
        &self,
        pbc: P0,
        bhid: *const windows_core::GUID,
    ) -> windows_core::Result<T>
    where
        P0: windows_core::Param<IBindCtx>,
        T: windows_core::Interface,
    {
        let mut result__ = core::ptr::null_mut();
        unsafe {
            (windows_core::Interface::vtable(self).BindToHandler)(
                windows_core::Interface::as_raw(self),
                pbc.param().abi(),
                bhid,
                &T::IID,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub unsafe fn GetParent(&self) -> windows_core::Result<Self> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetParent)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub unsafe fn GetDisplayName(
        &self,
        sigdnname: SIGDN,
        ppszname: *mut windows_core::PWSTR,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).GetDisplayName)(
                windows_core::Interface::as_raw(self),
                sigdnname,
                ppszname as _,
            )
        }
    }
    pub unsafe fn GetAttributes(
        &self,
        sfgaomask: SFGAOF,
        psfgaoattribs: *mut SFGAOF,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).GetAttributes)(
                windows_core::Interface::as_raw(self),
                sfgaomask,
                psfgaoattribs as _,
            )
        }
    }
    pub unsafe fn Compare<P0>(
        &self,
        psi: P0,
        hint: SICHINTF,
        piorder: *mut i32,
    ) -> windows_core::HRESULT
    where
        P0: windows_core::Param<Self>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).Compare)(
                windows_core::Interface::as_raw(self),
                psi.param().abi(),
                hint,
                piorder as _,
            )
        }
    }
}
#[repr(C)]
pub struct IShellItem_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    pub BindToHandler: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *const windows_core::GUID,
        *const IID,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub GetParent: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub GetDisplayName: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        SIGDN,
        *mut windows_core::PWSTR,
    ) -> windows_core::HRESULT,
    pub GetAttributes: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        SFGAOF,
        *mut SFGAOF,
    ) -> windows_core::HRESULT,
    pub Compare: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        SICHINTF,
        *mut i32,
    ) -> windows_core::HRESULT,
}
pub trait IShellItem_Impl: windows_core::IUnknownImpl {
    fn BindToHandler(
        &self,
        pbc: windows_core::Ref<IBindCtx>,
        bhid: *const windows_core::GUID,
        riid: *const IID,
        ppv: *mut *mut core::ffi::c_void,
    ) -> windows_core::Result<()>;
    fn GetParent(&self) -> windows_core::Result<IShellItem>;
    fn GetDisplayName(
        &self,
        sigdnname: SIGDN,
        ppszname: *mut windows_core::PWSTR,
    ) -> windows_core::HRESULT;
    fn GetAttributes(&self, sfgaomask: SFGAOF, psfgaoattribs: *mut SFGAOF)
    -> windows_core::HRESULT;
    fn Compare(
        &self,
        psi: windows_core::Ref<IShellItem>,
        hint: SICHINTF,
        piorder: *mut i32,
    ) -> windows_core::HRESULT;
}
impl IShellItem_Vtbl {
    pub const fn new<Identity: IShellItem_Impl, const OFFSET: isize>() -> Self {
        unsafe extern "system" fn BindToHandler<Identity: IShellItem_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            pbc: *mut core::ffi::c_void,
            bhid: *const windows_core::GUID,
            riid: *const IID,
            ppv: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IShellItem_Impl::BindToHandler(
                    this,
                    core::mem::transmute_copy(&pbc),
                    core::mem::transmute_copy(&bhid),
                    core::mem::transmute_copy(&riid),
                    core::mem::transmute_copy(&ppv),
                )
                .into()
            }
        }
        unsafe extern "system" fn GetParent<Identity: IShellItem_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            ppsi: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IShellItem_Impl::GetParent(this) {
                    Ok(ok__) => {
                        ppsi.cast::<IShellItem>().write(ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        ppsi.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        unsafe extern "system" fn GetDisplayName<Identity: IShellItem_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            sigdnname: SIGDN,
            ppszname: *mut windows_core::PWSTR,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IShellItem_Impl::GetDisplayName(
                    this,
                    core::mem::transmute_copy(&sigdnname),
                    core::mem::transmute_copy(&ppszname),
                )
            }
        }
        unsafe extern "system" fn GetAttributes<Identity: IShellItem_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            sfgaomask: SFGAOF,
            psfgaoattribs: *mut SFGAOF,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IShellItem_Impl::GetAttributes(
                    this,
                    core::mem::transmute_copy(&sfgaomask),
                    core::mem::transmute_copy(&psfgaoattribs),
                )
            }
        }
        unsafe extern "system" fn Compare<Identity: IShellItem_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            psi: *mut core::ffi::c_void,
            hint: SICHINTF,
            piorder: *mut i32,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IShellItem_Impl::Compare(
                    this,
                    core::mem::transmute_copy(&psi),
                    core::mem::transmute_copy(&hint),
                    core::mem::transmute_copy(&piorder),
                )
            }
        }
        Self {
            base__: windows_core::IUnknown_Vtbl::new::<Identity, OFFSET>(),
            BindToHandler: BindToHandler::<Identity, OFFSET>,
            GetParent: GetParent::<Identity, OFFSET>,
            GetDisplayName: GetDisplayName::<Identity, OFFSET>,
            GetAttributes: GetAttributes::<Identity, OFFSET>,
            Compare: Compare::<Identity, OFFSET>,
        }
    }
    pub fn matches(iid: &windows_core::GUID) -> bool {
        iid == &<IShellItem as windows_core::Interface>::IID
    }
}
impl windows_core::RuntimeName for IShellItem {}
windows_core::imp::define_interface!(
    IShellItemArray,
    IShellItemArray_Vtbl,
    0xb63ea76d_1f85_456f_a19c_48159efa858b
);
windows_core::imp::interface_hierarchy!(IShellItemArray, windows_core::IUnknown);
impl IShellItemArray {
    pub unsafe fn BindToHandler<P0, T>(
        &self,
        pbc: P0,
        bhid: *const windows_core::GUID,
    ) -> windows_core::Result<T>
    where
        P0: windows_core::Param<IBindCtx>,
        T: windows_core::Interface,
    {
        let mut result__ = core::ptr::null_mut();
        unsafe {
            (windows_core::Interface::vtable(self).BindToHandler)(
                windows_core::Interface::as_raw(self),
                pbc.param().abi(),
                bhid,
                &T::IID,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub unsafe fn GetPropertyStore<T>(
        &self,
        flags: GETPROPERTYSTOREFLAGS,
    ) -> windows_core::Result<T>
    where
        T: windows_core::Interface,
    {
        let mut result__ = core::ptr::null_mut();
        unsafe {
            (windows_core::Interface::vtable(self).GetPropertyStore)(
                windows_core::Interface::as_raw(self),
                flags,
                &T::IID,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub unsafe fn GetPropertyDescriptionList<T>(
        &self,
        keytype: *const PROPERTYKEY,
    ) -> windows_core::Result<T>
    where
        T: windows_core::Interface,
    {
        let mut result__ = core::ptr::null_mut();
        unsafe {
            (windows_core::Interface::vtable(self).GetPropertyDescriptionList)(
                windows_core::Interface::as_raw(self),
                keytype,
                &T::IID,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub unsafe fn GetAttributes(
        &self,
        attribflags: SIATTRIBFLAGS,
        sfgaomask: SFGAOF,
        psfgaoattribs: *mut SFGAOF,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).GetAttributes)(
                windows_core::Interface::as_raw(self),
                attribflags,
                sfgaomask,
                psfgaoattribs as _,
            )
        }
    }
    pub unsafe fn GetCount(&self, pdwnumitems: *mut DWORD) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).GetCount)(
                windows_core::Interface::as_raw(self),
                pdwnumitems as _,
            )
        }
    }
    pub unsafe fn GetItemAt(&self, dwindex: DWORD) -> windows_core::Result<IShellItem> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetItemAt)(
                windows_core::Interface::as_raw(self),
                dwindex,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub unsafe fn EnumItems(&self) -> windows_core::Result<IEnumShellItems> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).EnumItems)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
#[repr(C)]
pub struct IShellItemArray_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    pub BindToHandler: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *const windows_core::GUID,
        *const IID,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub GetPropertyStore: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        GETPROPERTYSTOREFLAGS,
        *const IID,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub GetPropertyDescriptionList: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *const PROPERTYKEY,
        *const IID,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub GetAttributes: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        SIATTRIBFLAGS,
        SFGAOF,
        *mut SFGAOF,
    ) -> windows_core::HRESULT,
    pub GetCount:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut DWORD) -> windows_core::HRESULT,
    pub GetItemAt: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        DWORD,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub EnumItems: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
pub trait IShellItemArray_Impl: windows_core::IUnknownImpl {
    fn BindToHandler(
        &self,
        pbc: windows_core::Ref<IBindCtx>,
        bhid: *const windows_core::GUID,
        riid: *const IID,
        ppvout: *mut *mut core::ffi::c_void,
    ) -> windows_core::Result<()>;
    fn GetPropertyStore(
        &self,
        flags: GETPROPERTYSTOREFLAGS,
        riid: *const IID,
        ppv: *mut *mut core::ffi::c_void,
    ) -> windows_core::Result<()>;
    fn GetPropertyDescriptionList(
        &self,
        keytype: *const PROPERTYKEY,
        riid: *const IID,
        ppv: *mut *mut core::ffi::c_void,
    ) -> windows_core::Result<()>;
    fn GetAttributes(
        &self,
        attribflags: SIATTRIBFLAGS,
        sfgaomask: SFGAOF,
        psfgaoattribs: *mut SFGAOF,
    ) -> windows_core::HRESULT;
    fn GetCount(&self, pdwnumitems: *mut DWORD) -> windows_core::HRESULT;
    fn GetItemAt(&self, dwindex: DWORD) -> windows_core::Result<IShellItem>;
    fn EnumItems(&self) -> windows_core::Result<IEnumShellItems>;
}
impl IShellItemArray_Vtbl {
    pub const fn new<Identity: IShellItemArray_Impl, const OFFSET: isize>() -> Self {
        unsafe extern "system" fn BindToHandler<
            Identity: IShellItemArray_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            pbc: *mut core::ffi::c_void,
            bhid: *const windows_core::GUID,
            riid: *const IID,
            ppvout: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IShellItemArray_Impl::BindToHandler(
                    this,
                    core::mem::transmute_copy(&pbc),
                    core::mem::transmute_copy(&bhid),
                    core::mem::transmute_copy(&riid),
                    core::mem::transmute_copy(&ppvout),
                )
                .into()
            }
        }
        unsafe extern "system" fn GetPropertyStore<
            Identity: IShellItemArray_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            flags: GETPROPERTYSTOREFLAGS,
            riid: *const IID,
            ppv: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IShellItemArray_Impl::GetPropertyStore(
                    this,
                    core::mem::transmute_copy(&flags),
                    core::mem::transmute_copy(&riid),
                    core::mem::transmute_copy(&ppv),
                )
                .into()
            }
        }
        unsafe extern "system" fn GetPropertyDescriptionList<
            Identity: IShellItemArray_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            keytype: *const PROPERTYKEY,
            riid: *const IID,
            ppv: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IShellItemArray_Impl::GetPropertyDescriptionList(
                    this,
                    core::mem::transmute_copy(&keytype),
                    core::mem::transmute_copy(&riid),
                    core::mem::transmute_copy(&ppv),
                )
                .into()
            }
        }
        unsafe extern "system" fn GetAttributes<
            Identity: IShellItemArray_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            attribflags: SIATTRIBFLAGS,
            sfgaomask: SFGAOF,
            psfgaoattribs: *mut SFGAOF,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IShellItemArray_Impl::GetAttributes(
                    this,
                    core::mem::transmute_copy(&attribflags),
                    core::mem::transmute_copy(&sfgaomask),
                    core::mem::transmute_copy(&psfgaoattribs),
                )
            }
        }
        unsafe extern "system" fn GetCount<Identity: IShellItemArray_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            pdwnumitems: *mut DWORD,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IShellItemArray_Impl::GetCount(this, core::mem::transmute_copy(&pdwnumitems))
            }
        }
        unsafe extern "system" fn GetItemAt<Identity: IShellItemArray_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            dwindex: DWORD,
            ppsi: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IShellItemArray_Impl::GetItemAt(this, core::mem::transmute_copy(&dwindex)) {
                    Ok(ok__) => {
                        ppsi.cast::<IShellItem>().write(ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        ppsi.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        unsafe extern "system" fn EnumItems<Identity: IShellItemArray_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            ppenumshellitems: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IShellItemArray_Impl::EnumItems(this) {
                    Ok(ok__) => {
                        ppenumshellitems.cast::<IEnumShellItems>().write(ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        ppenumshellitems.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        Self {
            base__: windows_core::IUnknown_Vtbl::new::<Identity, OFFSET>(),
            BindToHandler: BindToHandler::<Identity, OFFSET>,
            GetPropertyStore: GetPropertyStore::<Identity, OFFSET>,
            GetPropertyDescriptionList: GetPropertyDescriptionList::<Identity, OFFSET>,
            GetAttributes: GetAttributes::<Identity, OFFSET>,
            GetCount: GetCount::<Identity, OFFSET>,
            GetItemAt: GetItemAt::<Identity, OFFSET>,
            EnumItems: EnumItems::<Identity, OFFSET>,
        }
    }
    pub fn matches(iid: &windows_core::GUID) -> bool {
        iid == &<IShellItemArray as windows_core::Interface>::IID
    }
}
impl windows_core::RuntimeName for IShellItemArray {}
windows_core::imp::define_interface!(
    IShellItemFilter,
    IShellItemFilter_Vtbl,
    0x2659b475_eeb8_48b7_8f07_b378810f48cf
);
windows_core::imp::interface_hierarchy!(IShellItemFilter, windows_core::IUnknown);
#[repr(C)]
pub struct IShellItemFilter_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    IncludeItem: usize,
    GetEnumFlagsForItem: usize,
}
impl windows_core::RuntimeName for IShellItemFilter {}
pub type LPUNKNOWN = windows_core::IUnknown;
pub type LPVOID = *mut core::ffi::c_void;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PROPERTYKEY {
    pub fmtid: windows_core::GUID,
    pub pid: DWORD,
}
pub type SFGAOF = u32;
pub type SIATTRIBFLAGS = i32;
pub type SICHINTF = u32;
pub type SIGDN = i32;
pub const SIGDN_DESKTOPABSOLUTEEDITING: SIGDN = -2147172352;
pub const SIGDN_DESKTOPABSOLUTEPARSING: SIGDN = -2147319808;
pub const SIGDN_FILESYSPATH: SIGDN = -2147123200;
pub const SIGDN_NORMALDISPLAY: SIGDN = 0;
pub const SIGDN_PARENTRELATIVE: SIGDN = -2146959359;
pub const SIGDN_PARENTRELATIVEEDITING: SIGDN = -2147282943;
pub const SIGDN_PARENTRELATIVEFORADDRESSBAR: SIGDN = -2146975743;
pub const SIGDN_PARENTRELATIVEFORUI: SIGDN = -2146877439;
pub const SIGDN_PARENTRELATIVEPARSING: SIGDN = -2147385343;
pub const SIGDN_URL: SIGDN = -2147057664;
pub type UINT = u32;
pub type _FILEOPENDIALOGOPTIONS = i32;
