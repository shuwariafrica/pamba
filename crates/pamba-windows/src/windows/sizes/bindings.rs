#[inline]
pub unsafe fn StrFormatByteSizeEx(
    ull: ULONGLONG,
    flags: SFBS_FLAGS,
    pszbuf: windows_core::PWSTR,
    cchbuf: UINT,
) -> windows_core::HRESULT {
    windows_core::link!("shlwapi.dll" "system" fn StrFormatByteSizeEx(ull : ULONGLONG, flags : SFBS_FLAGS, pszbuf : windows_core::PWSTR, cchbuf : UINT) -> windows_core::HRESULT);
    unsafe { StrFormatByteSizeEx(ull, flags, pszbuf, cchbuf) }
}
#[inline]
pub unsafe fn StrFormatByteSizeW(
    qdw: LONGLONG,
    pszbuf: windows_core::PWSTR,
    cchbuf: UINT,
) -> windows_core::PWSTR {
    windows_core::link!("shlwapi.dll" "system" fn StrFormatByteSizeW(qdw : LONGLONG, pszbuf : windows_core::PWSTR, cchbuf : UINT) -> windows_core::PWSTR);
    unsafe { StrFormatByteSizeW(qdw, pszbuf, cchbuf) }
}
pub type LONGLONG = i64;
pub type SFBS_FLAGS = i32;
pub const SFBS_FLAGS_ROUND_TO_NEAREST_DISPLAYED_DIGIT: tagSFBS_FLAGS = 1;
pub const SFBS_FLAGS_TRUNCATE_UNDISPLAYED_DECIMAL_DIGITS: tagSFBS_FLAGS = 2;
pub type UINT = u32;
pub type ULONGLONG = u64;
pub type tagSFBS_FLAGS = i32;
