#[inline]
pub unsafe fn CloseHandle(hobject: HANDLE) -> windows_core::BOOL {
    windows_core::link!("kernel32.dll" "system" fn CloseHandle(hobject : HANDLE) -> windows_core::BOOL);
    unsafe { CloseHandle(hobject) }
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
pub unsafe fn CoInitializeEx(pvreserved: Option<LPVOID>, dwcoinit: DWORD) -> windows_core::HRESULT {
    windows_core::link!("ole32.dll" "system" fn CoInitializeEx(pvreserved : LPVOID, dwcoinit : DWORD) -> windows_core::HRESULT);
    unsafe { CoInitializeEx(pvreserved.unwrap_or(core::mem::zeroed()) as _, dwcoinit) }
}
#[inline]
pub unsafe fn CoUninitialize() {
    windows_core::link!("ole32.dll" "system" fn CoUninitialize());
    unsafe { CoUninitialize() }
}
#[inline]
pub unsafe fn ConvertSidToStringSidW(
    sid: PSID,
    stringsid: *mut windows_core::PWSTR,
) -> windows_core::BOOL {
    windows_core::link!("advapi32.dll" "system" fn ConvertSidToStringSidW(sid : PSID, stringsid : *mut windows_core::PWSTR) -> windows_core::BOOL);
    unsafe { ConvertSidToStringSidW(sid, stringsid as _) }
}
#[inline]
pub unsafe fn ConvertStringSecurityDescriptorToSecurityDescriptorW<P0>(
    stringsecuritydescriptor: P0,
    stringsdrevision: DWORD,
    securitydescriptor: *mut PSECURITY_DESCRIPTOR,
    securitydescriptorsize: Option<PULONG>,
) -> windows_core::BOOL
where
    P0: windows_core::Param<windows_core::PCWSTR>,
{
    windows_core::link!("advapi32.dll" "system" fn ConvertStringSecurityDescriptorToSecurityDescriptorW(stringsecuritydescriptor : windows_core::PCWSTR, stringsdrevision : DWORD, securitydescriptor : *mut PSECURITY_DESCRIPTOR, securitydescriptorsize : PULONG) -> windows_core::BOOL);
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            stringsecuritydescriptor.param().abi(),
            stringsdrevision,
            securitydescriptor as _,
            securitydescriptorsize.unwrap_or(core::mem::zeroed()) as _,
        )
    }
}
#[inline]
pub unsafe fn CreateDirectoryW<P0>(
    lppathname: P0,
    lpsecurityattributes: Option<LPSECURITY_ATTRIBUTES>,
) -> windows_core::BOOL
where
    P0: windows_core::Param<windows_core::PCWSTR>,
{
    windows_core::link!("kernel32.dll" "system" fn CreateDirectoryW(lppathname : windows_core::PCWSTR, lpsecurityattributes : LPSECURITY_ATTRIBUTES) -> windows_core::BOOL);
    unsafe {
        CreateDirectoryW(
            lppathname.param().abi(),
            lpsecurityattributes.unwrap_or(core::mem::zeroed()) as _,
        )
    }
}
#[inline]
pub unsafe fn GetCurrentProcess() -> HANDLE {
    windows_core::link!("kernel32.dll" "system" fn GetCurrentProcess() -> HANDLE);
    unsafe { GetCurrentProcess() }
}
#[inline]
pub unsafe fn GetTokenInformation(
    tokenhandle: HANDLE,
    tokeninformationclass: TOKEN_INFORMATION_CLASS,
    tokeninformation: Option<LPVOID>,
    tokeninformationlength: DWORD,
    returnlength: PDWORD,
) -> windows_core::BOOL {
    windows_core::link!("advapi32.dll" "system" fn GetTokenInformation(tokenhandle : HANDLE, tokeninformationclass : TOKEN_INFORMATION_CLASS, tokeninformation : LPVOID, tokeninformationlength : DWORD, returnlength : PDWORD) -> windows_core::BOOL);
    unsafe {
        GetTokenInformation(
            tokenhandle,
            tokeninformationclass,
            tokeninformation.unwrap_or(core::mem::zeroed()) as _,
            tokeninformationlength,
            returnlength as _,
        )
    }
}
#[inline]
pub unsafe fn LocalFree(hmem: HLOCAL) -> HLOCAL {
    windows_core::link!("kernel32.dll" "system" fn LocalFree(hmem : HLOCAL) -> HLOCAL);
    unsafe { LocalFree(hmem as _) }
}
#[inline]
pub unsafe fn OpenProcessToken(
    processhandle: HANDLE,
    desiredaccess: DWORD,
    tokenhandle: PHANDLE,
) -> windows_core::BOOL {
    windows_core::link!("advapi32.dll" "system" fn OpenProcessToken(processhandle : HANDLE, desiredaccess : DWORD, tokenhandle : PHANDLE) -> windows_core::BOOL);
    unsafe { OpenProcessToken(processhandle, desiredaccess, tokenhandle as _) }
}
pub type ATTACHMENT_ACTION = i32;
pub type ATTACHMENT_PROMPT = i32;
pub const AttachmentServices: windows_core::GUID =
    windows_core::GUID::from_u128(0x4125dd96_e03a_4103_8f70_e0597d803b9c);
pub type CLSCTX = i32;
pub const CLSCTX_INPROC_SERVER: CLSCTX = 1;
pub type COINIT = i32;
pub const COINIT_APARTMENTTHREADED: COINIT = 2;
pub const COINIT_DISABLE_OLE1DDE: COINIT = 4;
pub type DWORD = u32;
pub type HANDLE = *mut core::ffi::c_void;
pub type HLOCAL = *mut core::ffi::c_void;
pub type HWND = *mut HWND__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HWND__ {
    pub unused: i32,
}
windows_core::imp::define_interface!(
    IAttachmentExecute,
    IAttachmentExecute_Vtbl,
    0x73db1241_1e85_4581_8e4f_a81e1d0f8c57
);
windows_core::imp::interface_hierarchy!(IAttachmentExecute, windows_core::IUnknown);
impl IAttachmentExecute {
    pub unsafe fn SetClientTitle<P0>(&self, psztitle: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetClientTitle)(
                windows_core::Interface::as_raw(self),
                psztitle.param().abi(),
            )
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
    pub unsafe fn SetLocalPath<P0>(&self, pszlocalpath: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetLocalPath)(
                windows_core::Interface::as_raw(self),
                pszlocalpath.param().abi(),
            )
        }
    }
    pub unsafe fn SetFileName<P0>(&self, pszfilename: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetFileName)(
                windows_core::Interface::as_raw(self),
                pszfilename.param().abi(),
            )
        }
    }
    pub unsafe fn SetSource<P0>(&self, pszsource: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetSource)(
                windows_core::Interface::as_raw(self),
                pszsource.param().abi(),
            )
        }
    }
    pub unsafe fn SetReferrer<P0>(&self, pszreferrer: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetReferrer)(
                windows_core::Interface::as_raw(self),
                pszreferrer.param().abi(),
            )
        }
    }
    pub unsafe fn CheckPolicy(&self) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).CheckPolicy)(windows_core::Interface::as_raw(
                self,
            ))
        }
    }
    pub unsafe fn Prompt(
        &self,
        hwnd: HWND,
        prompt: ATTACHMENT_PROMPT,
        paction: *mut ATTACHMENT_ACTION,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).Prompt)(
                windows_core::Interface::as_raw(self),
                hwnd,
                prompt,
                paction as _,
            )
        }
    }
    pub unsafe fn Save(&self) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).Save)(windows_core::Interface::as_raw(self))
        }
    }
    pub unsafe fn Execute<P1>(
        &self,
        hwnd: HWND,
        pszverb: P1,
        phprocess: Option<*mut HANDLE>,
    ) -> windows_core::HRESULT
    where
        P1: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).Execute)(
                windows_core::Interface::as_raw(self),
                hwnd,
                pszverb.param().abi(),
                phprocess.unwrap_or(core::mem::zeroed()) as _,
            )
        }
    }
    pub unsafe fn SaveWithUI(&self, hwnd: HWND) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).SaveWithUI)(
                windows_core::Interface::as_raw(self),
                hwnd,
            )
        }
    }
    pub unsafe fn ClearClientState(&self) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).ClearClientState)(
                windows_core::Interface::as_raw(self),
            )
        }
    }
}
#[repr(C)]
pub struct IAttachmentExecute_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    pub SetClientTitle: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::PCWSTR,
    ) -> windows_core::HRESULT,
    pub SetClientGuid: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *const windows_core::GUID,
    ) -> windows_core::HRESULT,
    pub SetLocalPath: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::PCWSTR,
    ) -> windows_core::HRESULT,
    pub SetFileName: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::PCWSTR,
    ) -> windows_core::HRESULT,
    pub SetSource: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::PCWSTR,
    ) -> windows_core::HRESULT,
    pub SetReferrer: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::PCWSTR,
    ) -> windows_core::HRESULT,
    pub CheckPolicy: unsafe extern "system" fn(*mut core::ffi::c_void) -> windows_core::HRESULT,
    pub Prompt: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        HWND,
        ATTACHMENT_PROMPT,
        *mut ATTACHMENT_ACTION,
    ) -> windows_core::HRESULT,
    pub Save: unsafe extern "system" fn(*mut core::ffi::c_void) -> windows_core::HRESULT,
    pub Execute: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        HWND,
        windows_core::PCWSTR,
        *mut HANDLE,
    ) -> windows_core::HRESULT,
    pub SaveWithUI:
        unsafe extern "system" fn(*mut core::ffi::c_void, HWND) -> windows_core::HRESULT,
    pub ClearClientState:
        unsafe extern "system" fn(*mut core::ffi::c_void) -> windows_core::HRESULT,
}
pub trait IAttachmentExecute_Impl: windows_core::IUnknownImpl {
    fn SetClientTitle(&self, psztitle: &windows_core::PCWSTR) -> windows_core::HRESULT;
    fn SetClientGuid(&self, guid: *const windows_core::GUID) -> windows_core::HRESULT;
    fn SetLocalPath(&self, pszlocalpath: &windows_core::PCWSTR) -> windows_core::HRESULT;
    fn SetFileName(&self, pszfilename: &windows_core::PCWSTR) -> windows_core::HRESULT;
    fn SetSource(&self, pszsource: &windows_core::PCWSTR) -> windows_core::HRESULT;
    fn SetReferrer(&self, pszreferrer: &windows_core::PCWSTR) -> windows_core::HRESULT;
    fn CheckPolicy(&self) -> windows_core::HRESULT;
    fn Prompt(
        &self,
        hwnd: HWND,
        prompt: ATTACHMENT_PROMPT,
        paction: *mut ATTACHMENT_ACTION,
    ) -> windows_core::HRESULT;
    fn Save(&self) -> windows_core::HRESULT;
    fn Execute(
        &self,
        hwnd: HWND,
        pszverb: &windows_core::PCWSTR,
        phprocess: *mut HANDLE,
    ) -> windows_core::HRESULT;
    fn SaveWithUI(&self, hwnd: HWND) -> windows_core::HRESULT;
    fn ClearClientState(&self) -> windows_core::HRESULT;
}
impl IAttachmentExecute_Vtbl {
    pub const fn new<Identity: IAttachmentExecute_Impl, const OFFSET: isize>() -> Self {
        unsafe extern "system" fn SetClientTitle<
            Identity: IAttachmentExecute_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            psztitle: windows_core::PCWSTR,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IAttachmentExecute_Impl::SetClientTitle(this, &*(&raw const psztitle).cast())
            }
        }
        unsafe extern "system" fn SetClientGuid<
            Identity: IAttachmentExecute_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            guid: *const windows_core::GUID,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IAttachmentExecute_Impl::SetClientGuid(this, core::mem::transmute_copy(&guid))
            }
        }
        unsafe extern "system" fn SetLocalPath<
            Identity: IAttachmentExecute_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            pszlocalpath: windows_core::PCWSTR,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IAttachmentExecute_Impl::SetLocalPath(this, &*(&raw const pszlocalpath).cast())
            }
        }
        unsafe extern "system" fn SetFileName<
            Identity: IAttachmentExecute_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            pszfilename: windows_core::PCWSTR,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IAttachmentExecute_Impl::SetFileName(this, &*(&raw const pszfilename).cast())
            }
        }
        unsafe extern "system" fn SetSource<
            Identity: IAttachmentExecute_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            pszsource: windows_core::PCWSTR,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IAttachmentExecute_Impl::SetSource(this, &*(&raw const pszsource).cast())
            }
        }
        unsafe extern "system" fn SetReferrer<
            Identity: IAttachmentExecute_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            pszreferrer: windows_core::PCWSTR,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IAttachmentExecute_Impl::SetReferrer(this, &*(&raw const pszreferrer).cast())
            }
        }
        unsafe extern "system" fn CheckPolicy<
            Identity: IAttachmentExecute_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IAttachmentExecute_Impl::CheckPolicy(this)
            }
        }
        unsafe extern "system" fn Prompt<Identity: IAttachmentExecute_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            hwnd: HWND,
            prompt: ATTACHMENT_PROMPT,
            paction: *mut ATTACHMENT_ACTION,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IAttachmentExecute_Impl::Prompt(
                    this,
                    core::mem::transmute_copy(&hwnd),
                    core::mem::transmute_copy(&prompt),
                    core::mem::transmute_copy(&paction),
                )
            }
        }
        unsafe extern "system" fn Save<Identity: IAttachmentExecute_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IAttachmentExecute_Impl::Save(this)
            }
        }
        unsafe extern "system" fn Execute<
            Identity: IAttachmentExecute_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            hwnd: HWND,
            pszverb: windows_core::PCWSTR,
            phprocess: *mut HANDLE,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IAttachmentExecute_Impl::Execute(
                    this,
                    core::mem::transmute_copy(&hwnd),
                    &*(&raw const pszverb).cast(),
                    core::mem::transmute_copy(&phprocess),
                )
            }
        }
        unsafe extern "system" fn SaveWithUI<
            Identity: IAttachmentExecute_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            hwnd: HWND,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IAttachmentExecute_Impl::SaveWithUI(this, core::mem::transmute_copy(&hwnd))
            }
        }
        unsafe extern "system" fn ClearClientState<
            Identity: IAttachmentExecute_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IAttachmentExecute_Impl::ClearClientState(this)
            }
        }
        Self {
            base__: windows_core::IUnknown_Vtbl::new::<Identity, OFFSET>(),
            SetClientTitle: SetClientTitle::<Identity, OFFSET>,
            SetClientGuid: SetClientGuid::<Identity, OFFSET>,
            SetLocalPath: SetLocalPath::<Identity, OFFSET>,
            SetFileName: SetFileName::<Identity, OFFSET>,
            SetSource: SetSource::<Identity, OFFSET>,
            SetReferrer: SetReferrer::<Identity, OFFSET>,
            CheckPolicy: CheckPolicy::<Identity, OFFSET>,
            Prompt: Prompt::<Identity, OFFSET>,
            Save: Save::<Identity, OFFSET>,
            Execute: Execute::<Identity, OFFSET>,
            SaveWithUI: SaveWithUI::<Identity, OFFSET>,
            ClearClientState: ClearClientState::<Identity, OFFSET>,
        }
    }
    pub fn matches(iid: &windows_core::GUID) -> bool {
        iid == &<IAttachmentExecute as windows_core::Interface>::IID
    }
}
impl windows_core::RuntimeName for IAttachmentExecute {}
pub type IID = windows_core::GUID;
pub type LPSECURITY_ATTRIBUTES = *mut SECURITY_ATTRIBUTES;
pub type LPUNKNOWN = windows_core::IUnknown;
pub type LPVOID = *mut core::ffi::c_void;
pub type PDWORD = *mut u32;
pub type PHANDLE = *mut *mut core::ffi::c_void;
pub type PSECURITY_DESCRIPTOR = *mut core::ffi::c_void;
pub type PSID = *mut core::ffi::c_void;
pub type PULONG = *mut u32;
pub const SDDL_REVISION_1: i32 = 1;
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SECURITY_ATTRIBUTES {
    pub nLength: DWORD,
    pub lpSecurityDescriptor: LPVOID,
    pub bInheritHandle: windows_core::BOOL,
}
impl Default for SECURITY_ATTRIBUTES {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SID_AND_ATTRIBUTES {
    pub Sid: PSID,
    pub Attributes: DWORD,
}
impl Default for SID_AND_ATTRIBUTES {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub type TOKEN_INFORMATION_CLASS = i32;
pub const TOKEN_QUERY: i32 = 8;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TOKEN_USER {
    pub User: SID_AND_ATTRIBUTES,
}
pub const TokenUser: TOKEN_INFORMATION_CLASS = 1;
