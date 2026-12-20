#[inline]
pub unsafe fn CompareStringEx<P0>(
    lplocalename: P0,
    dwcmpflags: DWORD,
    lpstring1: LPCWCH,
    cchcount1: i32,
    lpstring2: LPCWCH,
    cchcount2: i32,
    lpversioninformation: Option<LPNLSVERSIONINFO>,
    lpreserved: Option<LPVOID>,
    lparam: Option<LPARAM>,
) -> i32
where
    P0: windows_core::Param<windows_core::PCWSTR>,
{
    windows_core::link!("kernel32.dll" "system" fn CompareStringEx(lplocalename : windows_core::PCWSTR, dwcmpflags : DWORD, lpstring1 : LPCWCH, cchcount1 : i32, lpstring2 : LPCWCH, cchcount2 : i32, lpversioninformation : LPNLSVERSIONINFO, lpreserved : LPVOID, lparam : LPARAM) -> i32);
    unsafe {
        CompareStringEx(
            lplocalename.param().abi(),
            dwcmpflags,
            lpstring1,
            cchcount1,
            lpstring2,
            cchcount2,
            lpversioninformation.unwrap_or(core::mem::zeroed()) as _,
            lpreserved.unwrap_or(core::mem::zeroed()) as _,
            lparam.unwrap_or(core::mem::zeroed()) as _,
        )
    }
}
pub const CSTR_EQUAL: i32 = 2;
pub const CSTR_GREATER_THAN: i32 = 3;
pub const CSTR_LESS_THAN: i32 = 1;
pub type DWORD = u32;
pub const LINGUISTIC_IGNORECASE: i32 = 16;
pub type LPARAM = isize;
pub type LPCWCH = *const u16;
pub type LPNLSVERSIONINFO = *mut NLSVERSIONINFO;
pub type LPVOID = *mut core::ffi::c_void;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct NLSVERSIONINFO {
    pub dwNLSVersionInfoSize: DWORD,
    pub dwNLSVersion: DWORD,
    pub dwDefinedVersion: DWORD,
    pub dwEffectiveId: DWORD,
    pub guidCustomVersion: windows_core::GUID,
}
pub const SORT_DIGITSASNUMBERS: i32 = 8;
