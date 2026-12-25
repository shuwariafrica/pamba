//! The printers Windows' spooler lists, each one's port, her default printer, and the paper a
//! printer prints on, read through Windows' C interface.

#![allow(
    unsafe_code,
    reason = "Windows' spooler is read through its C interface, and nothing safe beneath this crate reaches it"
)]

use std::ffi::c_void;
use std::io;
use std::mem::size_of;
use std::ptr::{null, null_mut};

/// The printers this computer holds itself (`PRINTER_ENUM_LOCAL`).
const LOCAL: u32 = 0x2;
/// The printers of other computers this one is connected to (`PRINTER_ENUM_CONNECTIONS`).
const CONNECTIONS: u32 = 0x4;
/// A printer of another computer's (`PRINTER_ATTRIBUTE_NETWORK`).
const NETWORK: u32 = 0x10;
/// What a list of printers holds of each: its name and its attributes (`PRINTER_INFO_4`).
const NAMES: u32 = 4;
/// What a printer holds of itself, its port among it (`PRINTER_INFO_2`).
const WHOLE: u32 = 2;
/// The buffer given was too small (`ERROR_INSUFFICIENT_BUFFER`).
const TOO_SMALL: i32 = 122;
/// There is no default printer (`ERROR_FILE_NOT_FOUND`, as `GetDefaultPrinterW` says it).
const NONE_HELD: i32 = 2;
/// How often a list is asked again where it grew between Windows sizing it and filling it.
const TRIES: usize = 4;
/// No printer has the name given (`ERROR_INVALID_PRINTER_NAME`).
const NO_SUCH_PRINTER: i32 = 1801;
/// What a printer's settings say that Windows' paper table does not hold (`ERROR_INVALID_DATA`).
const UNSAID: i32 = 13;
/// A printer's settings written out to the buffer given (`DM_OUT_BUFFER`).
const WRITE_OUT: u32 = 2;
/// The settings were written (`IDOK`).
const WRITTEN: i32 = 1;
/// The settings name a paper by its number in the driver's table (`DM_PAPERSIZE`).
const BY_NUMBER: u32 = 0x2;
/// The settings give the paper's length and width themselves (`DM_PAPERLENGTH`, `DM_PAPERWIDTH`).
const BY_SIZE: u32 = 0x4 | 0x8;
/// What `DeviceCapabilitiesW` lists: the driver's paper numbers, and each one's size.
const PAPERS: u16 = 2;
const PAPER_SIZES: u16 = 3;

/// One printer as the list gives it (`PRINTER_INFO_4W`).
#[repr(C)]
struct Named {
    name: *mut u16,
    server: *mut u16,
    attributes: u32,
}

/// One printer as it holds itself (`PRINTER_INFO_2W`); only `port` is read.
#[repr(C)]
struct Whole {
    server: *mut u16,
    name: *mut u16,
    share: *mut u16,
    port: *mut u16,
    driver: *mut u16,
    comment: *mut u16,
    location: *mut u16,
    device_mode: *mut c_void,
    separator: *mut u16,
    processor: *mut u16,
    data_type: *mut u16,
    parameters: *mut u16,
    security: *mut c_void,
    attributes: u32,
    priority: u32,
    default_priority: u32,
    start: u32,
    until: u32,
    status: u32,
    jobs: u32,
    pages_a_minute: u32,
}

#[link(name = "winspool")]
unsafe extern "system" {
    fn EnumPrintersW(
        flags: u32,
        name: *const u16,
        level: u32,
        buffer: *mut u8,
        size: u32,
        needed: *mut u32,
        returned: *mut u32,
    ) -> i32;
    fn OpenPrinterW(name: *const u16, printer: *mut *mut c_void, defaults: *const c_void) -> i32;
    fn GetPrinterW(
        printer: *mut c_void,
        level: u32,
        buffer: *mut u8,
        size: u32,
        needed: *mut u32,
    ) -> i32;
    fn ClosePrinter(printer: *mut c_void) -> i32;
    fn GetDefaultPrinterW(buffer: *mut u16, size: *mut u32) -> i32;
    fn DocumentPropertiesW(
        window: *mut c_void,
        printer: *mut c_void,
        name: *const u16,
        output: *mut u8,
        input: *const u8,
        mode: u32,
    ) -> i32;
    fn DeviceCapabilitiesW(
        name: *const u16,
        port: *const u16,
        capability: u16,
        output: *mut u8,
        mode: *const u8,
    ) -> i32;
}

/// The start of a printer's settings (`DEVMODEW`), as far as its paper.
#[repr(C)]
#[derive(Clone, Copy)]
struct Settings {
    device: [u16; 32],
    version: u16,
    driver_version: u16,
    size: u16,
    driver_extra: u16,
    fields: u32,
    orientation: i16,
    paper: i16,
    length: i16,
    width: i16,
}

/// A sheet of paper upright, in tenths of a millimetre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Sheet {
    pub(super) width: u32,
    pub(super) length: u32,
}

/// Why the paper a printer prints on was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unread {
    /// No printer has the name given, or she holds no default.
    NoPrinter,
    /// Windows refused a step of reading it. Its code.
    Refused(i32),
}

/// A printer as the spooler lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Queue {
    pub(super) name: String,
    pub(super) attributes: u32,
    /// Its ports, as Windows writes them, where it is this computer's own and Windows gave them.
    pub(super) port: Option<String>,
}

/// Windows' code for a refusal, as the code of a failure Pamba reports elsewhere: an error of
/// Windows' C interface is carried as the `HRESULT` Windows makes of it.
pub(super) fn code(error: i32) -> i32 {
    if error <= 0 {
        error
    } else {
        (error.cast_unsigned() & 0xFFFF | 0x8007_0000).cast_signed()
    }
}

/// The error Windows set on this thread for the call just made.
fn refused() -> i32 {
    io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

/// Asks `fill` for an answer into a buffer Windows sizes: first with none, then with the size it
/// gives, and again where the answer grew in between. A buffer of eight-byte words, so that what
/// Windows writes at its start is aligned for the structures it writes.
fn sized(mut fill: impl FnMut(*mut u8, u32, &mut u32) -> bool) -> Result<Vec<u64>, i32> {
    let mut buffer: Vec<u64> = Vec::new();
    for _ in 0..TRIES {
        let size = u32::try_from(buffer.len() * size_of::<u64>()).map_err(|_| code(TOO_SMALL))?;
        let mut needed = 0;
        let at = if buffer.is_empty() {
            null_mut()
        } else {
            buffer.as_mut_ptr().cast::<u8>()
        };
        if fill(at, size, &mut needed) {
            return Ok(buffer);
        }
        let error = refused();
        if error != TOO_SMALL || needed <= size {
            return Err(code(error));
        }
        let words = usize::try_from(needed)
            .map_err(|_| code(TOO_SMALL))?
            .div_ceil(size_of::<u64>());
        buffer = vec![0; words];
    }
    Err(code(TOO_SMALL))
}

/// The text Windows wrote at `at`, ended by a zero, where it is text Rust can hold.
///
/// # Safety
///
/// `at` is null or points at text Windows wrote, ended by a zero, which lives while this reads it.
unsafe fn text(at: *const u16) -> Option<String> {
    if at.is_null() {
        return None;
    }
    let mut length = 0;
    // SAFETY: the caller's: the text is ended by a zero, so each unit read up to it is the text's.
    while unsafe { *at.add(length) } != 0 {
        length += 1;
    }
    // SAFETY: the caller's: the `length` units before the zero are the text's.
    String::from_utf16(unsafe { std::slice::from_raw_parts(at, length) }).ok()
}

/// A printer opened, closed when dropped.
struct Opened(*mut c_void);

impl Drop for Opened {
    fn drop(&mut self) {
        // SAFETY: the handle is the one `OpenPrinterW` gave, and is closed once, here.
        let _ = unsafe { ClosePrinter(self.0) };
    }
}

/// The printers Windows lists: its own and the other computers' it is connected to, each one's
/// port read only for its own. A printer whose name is not text Rust can hold is left out: no
/// `String` could name it to print to.
pub(super) fn queues() -> Result<Vec<Queue>, i32> {
    let mut returned = 0_u32;
    let buffer = sized(|buffer, size, needed| {
        // SAFETY: `buffer` is null with a size of 0, or holds `size` writable bytes; the counts
        // are this function's own.
        unsafe {
            EnumPrintersW(
                LOCAL | CONNECTIONS,
                null(),
                NAMES,
                buffer,
                size,
                needed,
                &raw mut returned,
            ) != 0
        }
    })?;
    let count = usize::try_from(returned).map_err(|_| code(TOO_SMALL))?;
    if count == 0 {
        return Ok(Vec::new());
    }
    // SAFETY: Windows wrote `returned` `PRINTER_INFO_4W` at the start of `buffer`, which is
    // aligned for them and lives while they are read, and the names they point at after them.
    let named = unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<Named>(), count) };
    Ok(named
        .iter()
        .filter_map(|printer| {
            // SAFETY: the name is Windows' own text in `buffer`, ended by a zero.
            let name = unsafe { text(printer.name) }?;
            let port = (printer.attributes & NETWORK == 0)
                .then(|| port(printer.name))
                .flatten();
            Some(Queue {
                name,
                attributes: printer.attributes,
                port,
            })
        })
        .collect())
}

/// The ports of the printer named by the text at `name`, where Windows gives them.
fn port(name: *const u16) -> Option<String> {
    let mut handle = null_mut();
    // SAFETY: `name` is Windows' own text, ended by a zero, and `handle` is this function's own.
    if unsafe { OpenPrinterW(name, &raw mut handle, null()) } == 0 {
        return None;
    }
    let opened = Opened(handle);
    let buffer = sized(|buffer, size, needed| {
        // SAFETY: the handle is open; `buffer` is null with a size of 0, or holds `size` writable
        // bytes.
        unsafe { GetPrinterW(opened.0, WHOLE, buffer, size, needed) != 0 }
    })
    .ok()?;
    if buffer.is_empty() {
        return None;
    }
    // SAFETY: Windows wrote one `PRINTER_INFO_2W` at the start of `buffer`, aligned for it, and
    // the texts it points at after it.
    let whole = unsafe { &*buffer.as_ptr().cast::<Whole>() };
    // SAFETY: the port is Windows' own text in `buffer`, ended by a zero.
    unsafe { text(whole.port) }
}

/// Her default printer, by the name the list gives it, or none where she holds none.
pub(super) fn default() -> Result<Option<String>, i32> {
    let mut size = 0_u32;
    for _ in 0..TRIES {
        let mut buffer = vec![0_u16; usize::try_from(size).map_err(|_| code(TOO_SMALL))?];
        let at = if buffer.is_empty() {
            null_mut()
        } else {
            buffer.as_mut_ptr()
        };
        // SAFETY: `at` is null with a size of 0, or holds `size` writable units.
        if unsafe { GetDefaultPrinterW(at, &raw mut size) } != 0 {
            // SAFETY: Windows wrote the name into `buffer`, ended by a zero.
            return Ok(unsafe { text(buffer.as_ptr()) });
        }
        match refused() {
            NONE_HELD => return Ok(None),
            TOO_SMALL => {}
            error => return Err(code(error)),
        }
    }
    Err(code(TOO_SMALL))
}

/// The paper the printer `name`, or her default where none is named, prints on unless a print
/// says otherwise: her own settings for it, as a print that sets no paper takes them.
pub(super) fn sheet(name: Option<&str>) -> Result<Sheet, Unread> {
    let name = match name {
        Some(name) => name.to_owned(),
        None => default()
            .map_err(Unread::Refused)?
            .ok_or(Unread::NoPrinter)?,
    };
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut handle = null_mut();
    // SAFETY: `wide` is text ended by a zero, and `handle` is this function's own.
    if unsafe { OpenPrinterW(wide.as_ptr(), &raw mut handle, null()) } == 0 {
        return Err(match refused() {
            NO_SUCH_PRINTER => Unread::NoPrinter,
            error => Unread::Refused(code(error)),
        });
    }
    let opened = Opened(handle);
    // SAFETY: the handle is open and `wide` is text ended by a zero; asked with no buffer and no
    // mode, Windows says how many bytes the settings take.
    let size =
        unsafe { DocumentPropertiesW(null_mut(), opened.0, wide.as_ptr(), null_mut(), null(), 0) };
    let size = usize::try_from(size).map_err(|_| Unread::Refused(code(refused())))?;
    if size < size_of::<Settings>() {
        return Err(Unread::Refused(code(UNSAID)));
    }
    let mut buffer = vec![0_u64; size.div_ceil(size_of::<u64>())];
    // SAFETY: as above, and `buffer` holds at least the `size` bytes Windows asked for.
    let written = unsafe {
        DocumentPropertiesW(
            null_mut(),
            opened.0,
            wide.as_ptr(),
            buffer.as_mut_ptr().cast::<u8>(),
            null(),
            WRITE_OUT,
        )
    };
    if written != WRITTEN {
        return Err(Unread::Refused(code(refused())));
    }
    // SAFETY: Windows wrote the settings at the start of `buffer`, which is aligned for them and
    // holds more bytes than the part of them read.
    let settings = unsafe { buffer.as_ptr().cast::<Settings>().read() };
    if let Some(sheet) = given(&settings) {
        return Ok(sheet);
    }
    if settings.fields & BY_NUMBER == 0 {
        return Err(Unread::Refused(code(UNSAID)));
    }
    let port = port(wide.as_ptr()).map(|port| {
        port.encode_utf16()
            .chain(std::iter::once(0))
            .collect::<Vec<u16>>()
    });
    let port = port.as_ref().map_or(null(), Vec::as_ptr);
    let mode = buffer.as_ptr().cast::<u8>();
    let numbers: Vec<u16> = listed(&wide, port, PAPERS, mode)?;
    let sizes: Vec<[i32; 2]> = listed(&wide, port, PAPER_SIZES, mode)?;
    numbered(settings.paper, &numbers, &sizes).ok_or(Unread::Refused(code(UNSAID)))
}

/// The paper's size where the settings give it themselves.
fn given(settings: &Settings) -> Option<Sheet> {
    if settings.fields & BY_SIZE != BY_SIZE {
        return None;
    }
    let width = u32::try_from(settings.width)
        .ok()
        .filter(|width| *width > 0)?;
    let length = u32::try_from(settings.length)
        .ok()
        .filter(|length| *length > 0)?;
    Some(Sheet { width, length })
}

/// The size of the paper numbered `paper` in the driver's table: its numbers, and beside each its
/// width and length.
fn numbered(paper: i16, numbers: &[u16], sizes: &[[i32; 2]]) -> Option<Sheet> {
    let paper = u16::try_from(paper).ok()?;
    let at = numbers.iter().position(|number| *number == paper)?;
    let [width, length] = *sizes.get(at)?;
    Some(Sheet {
        width: u32::try_from(width).ok().filter(|width| *width > 0)?,
        length: u32::try_from(length).ok().filter(|length| *length > 0)?,
    })
}

/// What the printer's driver lists of `capability`, each entry a `T`.
fn listed<T: Copy + Default>(
    name: &[u16],
    port: *const u16,
    capability: u16,
    mode: *const u8,
) -> Result<Vec<T>, Unread> {
    // SAFETY: `name` is text ended by a zero, `port` is null or text ended by a zero, and `mode`
    // is the printer's settings as Windows wrote them; with no buffer, Windows gives the count.
    let count = unsafe { DeviceCapabilitiesW(name.as_ptr(), port, capability, null_mut(), mode) };
    let count = usize::try_from(count).map_err(|_| Unread::Refused(code(refused())))?;
    let mut entries = vec![T::default(); count];
    // SAFETY: as above, and `entries` holds the `count` entries of `T` Windows writes.
    let written = unsafe {
        DeviceCapabilitiesW(
            name.as_ptr(),
            port,
            capability,
            entries.as_mut_ptr().cast::<u8>(),
            mode,
        )
    };
    if usize::try_from(written).ok() != Some(count) {
        return Err(Unread::Refused(code(refused())));
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::{BY_NUMBER, BY_SIZE, Settings, Sheet, code, given, numbered};

    const A4: Sheet = Sheet {
        width: 2100,
        length: 2970,
    };

    fn settings(fields: u32, paper: i16, length: i16, width: i16) -> Settings {
        Settings {
            device: [0; 32],
            version: 0,
            driver_version: 0,
            size: 0,
            driver_extra: 0,
            fields,
            orientation: 1,
            paper,
            length,
            width,
        }
    }

    #[test]
    fn a_paper_the_settings_size_themselves_is_that_size() {
        assert_eq!(given(&settings(BY_SIZE, 1, 2970, 2100)), Some(A4));
        assert_eq!(
            given(&settings(BY_SIZE | BY_NUMBER, 1, 2970, 2100)),
            Some(A4),
            "a size given is not taken over the paper's number"
        );
    }

    #[test]
    fn a_size_given_in_part_or_as_nothing_is_no_size() {
        assert_eq!(given(&settings(0x4, 9, 2970, 2100)), None);
        assert_eq!(given(&settings(0x8, 9, 2970, 2100)), None);
        assert_eq!(given(&settings(BY_NUMBER, 9, 2970, 2100)), None);
        assert_eq!(given(&settings(BY_SIZE, 9, 0, 2100)), None);
        assert_eq!(given(&settings(BY_SIZE, 9, 2970, -1)), None);
    }

    #[test]
    fn a_numbered_paper_is_the_size_beside_its_number_in_the_drivers_table() {
        let numbers = [1, 9, 5];
        let sizes = [[2159, 2794], [2100, 2970], [2159, 3556]];
        assert_eq!(numbered(9, &numbers, &sizes), Some(A4));
        assert_eq!(
            numbered(1, &numbers, &sizes),
            Some(Sheet {
                width: 2159,
                length: 2794
            })
        );
    }

    #[test]
    fn a_number_the_drivers_table_does_not_size_is_no_paper() {
        let numbers = [1, 9];
        assert_eq!(numbered(8, &numbers, &[[2159, 2794], [2100, 2970]]), None);
        assert_eq!(numbered(9, &numbers, &[[2159, 2794]]), None);
        assert_eq!(numbered(-9, &numbers, &[[2159, 2794], [2100, 2970]]), None);
        assert_eq!(numbered(9, &numbers, &[[2159, 2794], [0, 2970]]), None);
    }

    #[test]
    fn an_error_of_windows_c_interface_is_carried_as_its_hresult() {
        assert_eq!(code(5), 0x8007_0005_u32.cast_signed());
        assert_eq!(code(1801), 0x8007_0709_u32.cast_signed());
    }

    #[test]
    fn no_error_and_an_hresult_are_carried_as_they_are() {
        assert_eq!(code(0), 0);
        assert_eq!(
            code(0x8000_4005_u32.cast_signed()),
            0x8000_4005_u32.cast_signed()
        );
    }
}
