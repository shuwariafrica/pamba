//! The printers this computer holds, and the page of Windows' settings where she keeps them.
//!
//! [`printers`] lists them as Windows does, each with whether it is her default and what a print
//! to it comes to, so that a program can offer, for a receipt, the printers that put ink on paper.
//! [`open_settings`] opens a page of Windows' own settings, where she adds a printer or chooses
//! her default.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::error::Error;
use std::fmt;
use std::sync::{Mutex, PoisonError};

use windows_collections::IIterable;
use windows_core::{Array, GUID, HSTRING, Interface as _};

use self::bindings::{DeviceInformation, DeviceInformationKind, IPropertyValue, Launcher, Uri};
use crate::windows::WindowThread;
use crate::windows::spooler::{self, Queue};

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

/// A printer this computer holds, as Windows lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    /// Its name as Windows lists it, which [`Printer::Named`](crate::windows::Printer::Named) takes.
    pub name: String,
    /// Whether Windows holds it as her default printer.
    pub default: bool,
    /// What a print to it comes to.
    pub kind: Kind,
}

/// What a print to a printer comes to, by what Windows says of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// It puts ink on paper: Windows holds a device for it beside its queue, as it does for a
    /// printer it found on a cable or on the network.
    Paper,
    /// It writes a file or sends the document elsewhere, as Print to PDF, a notebook's printer or
    /// a fax does.
    Elsewhere,
    /// Windows does not say which: a printer added by hand on a port of its own, or one another
    /// computer shares whose device this one does not hold.
    Unsaid,
}

/// Why the printers were not listed: Windows refused one of the two reads the list is made from,
/// with Windows' code for its refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unlisted {
    /// Windows refused the list of its printers (`EnumPrintersW`).
    List(i32),
    /// Windows refused to say which printer is her default (`GetDefaultPrinterW`), for another
    /// reason than that she holds none.
    Default(i32),
}

impl fmt::Display for Unlisted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::List(code) => write!(
                formatter,
                "Windows did not list its printers (0x{code:08X})"
            ),
            Self::Default(code) => write!(
                formatter,
                "Windows did not say which printer is the default (0x{code:08X})"
            ),
        }
    }
}

impl Error for Unlisted {}

/// The printers this computer holds, given to `done` on the window's thread.
///
/// Called on the window's thread, as while an effect is performed. Windows is read on a thread of
/// its own pool, since it can wait on the network and on a printer's driver for as long as it
/// takes. Where a list is already being read, this one waits for it and is answered from it, so
/// that two asks read Windows once. `done` is called once, with the printers or why there are
/// none; where the window goes before the list comes, `done` is dropped uncalled.
///
/// Each printer's [`Kind`] is read from Windows' devices beside its queue. Where Windows does not
/// give its devices, a printer is marked by what its queue alone says, and may be
/// [`Kind::Unsaid`] where its devices would have said [`Kind::Paper`].
pub fn printers(done: impl FnOnce(Result<Vec<Installed>, Unlisted>) + Send + 'static) {
    let waiter = Waiter {
        window: WindowThread::current(),
        done: Box::new(done),
    };
    let starts = READS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .ask(waiter);
    if starts {
        windows_threading::submit(|| {
            let read = read();
            let waiting = READS
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .answered();
            for Waiter { window, done } in waiting {
                let read = read.clone();
                // Where the window has gone, `done` is dropped unrun.
                let _ = window.run(move |_| done(read));
            }
        });
    }
}

/// One ask of the list waiting for its answer.
struct Waiter {
    window: WindowThread,
    done: Box<dyn FnOnce(Result<Vec<Installed>, Unlisted>) + Send>,
}

/// The asks of the list, while one read of Windows is in flight.
static READS: Mutex<Reads<Waiter>> = Mutex::new(Reads::new());

/// Who waits on the read in flight, where one is.
struct Reads<W> {
    waiting: Option<Vec<W>>,
}

impl<W> Reads<W> {
    const fn new() -> Self {
        Self { waiting: None }
    }

    /// Holds `waiter` for the read in flight, or for one it starts: whether it starts one.
    fn ask(&mut self, waiter: W) -> bool {
        if let Some(waiting) = &mut self.waiting {
            waiting.push(waiter);
            false
        } else {
            self.waiting = Some(vec![waiter]);
            true
        }
    }

    /// Everyone who waited on the read that has ended. The next ask starts another.
    fn answered(&mut self) -> Vec<W> {
        self.waiting.take().unwrap_or_default()
    }
}

/// The printers, read from Windows now.
fn read() -> Result<Vec<Installed>, Unlisted> {
    let queues = spooler::queues().map_err(Unlisted::List)?;
    let default = spooler::default().map_err(Unlisted::Default)?;
    // Where Windows does not give its devices, each printer is marked by its queue alone.
    let containers = containers().unwrap_or_default();
    Ok(listed(queues, default.as_deref(), &containers))
}

/// What Windows' devices say of the container a printer's queue stands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Container {
    /// The container is a thing of its own, and not this computer, which holds every device of
    /// it and so says nothing of any one printer.
    own: bool,
    /// Windows names the container a printer that writes a file, or a virtual one.
    elsewhere: bool,
    /// How many devices the container holds besides print queues.
    devices: usize,
}

/// The printers `queues` names, each marked by its own queue and its container, and the one
/// named `default` marked as hers.
fn listed(
    queues: Vec<Queue>,
    default: Option<&str>,
    containers: &HashMap<String, Container>,
) -> Vec<Installed> {
    queues
        .into_iter()
        .map(|queue| {
            let kind = kind(
                queue.attributes,
                queue.port.as_deref(),
                containers.get(&queue.name).copied(),
            );
            Installed {
                default: default == Some(queue.name.as_str()),
                kind,
                name: queue.name,
            }
        })
        .collect()
}

/// A fax printer (`PRINTER_ATTRIBUTE_FAX`).
const FAX: u32 = 0x4000;

/// What a print to a printer comes to. Every sign that it goes elsewhere than paper is read first,
/// since a fax holds a device too.
fn kind(attributes: u32, port: Option<&str>, container: Option<Container>) -> Kind {
    if attributes & FAX != 0
        || port.is_some_and(writes_a_file)
        || container.is_some_and(|container| container.elsewhere)
    {
        Kind::Elsewhere
    } else if container.is_some_and(|container| container.own && container.devices > 0) {
        Kind::Paper
    } else {
        Kind::Unsaid
    }
}

/// Whether every port of `ports`, as Windows writes them with commas between, is a file: a file
/// asked for at the print, nowhere, or a path. A path to another computer's printer is no file.
fn writes_a_file(ports: &str) -> bool {
    let mut ports = ports
        .split(',')
        .map(str::trim)
        .filter(|port| !port.is_empty())
        .peekable();
    ports.peek().is_some()
        && ports.all(|port| {
            ["FILE:", "PORTPROMPT:", "NUL:"]
                .iter()
                .any(|named| port.eq_ignore_ascii_case(named))
                || matches!(port.as_bytes().get(1..3), Some(b":\\" | b":/"))
                || (port.contains('\\') && !port.starts_with("\\\\"))
        })
}

/// The class of a print queue's device.
const PRINT_QUEUE: GUID = GUID::from_u128(0x1ed2_bbf9_11f0_4084_b21f_ad83_a8e6_dcdc);
/// The container that is this computer itself.
const COMPUTER: GUID = GUID::from_u128(0x0000_0000_0000_0000_ffff_ffff_ffff_ffff);
const CONTAINER_ID: &str = "System.Devices.ContainerId";
const CLASS: &str = "System.Devices.ClassGuid";
const CATEGORIES: &str = "System.Devices.CategoryIds";

/// Each print queue's container, by the queue's name.
fn containers() -> windows_core::Result<HashMap<String, Container>> {
    let queues = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(
        &HSTRING::from(format!("{CLASS}:=\"{{{PRINT_QUEUE:?}}}\"")),
        &keys(&[CONTAINER_ID]),
        DeviceInformationKind::Device,
    )?
    .join()?;
    let mut read: HashMap<GUID, Container> = HashMap::new();
    let mut named = HashMap::new();
    for index in 0..queues.Size()? {
        let queue = queues.GetAt(index)?;
        let (Some(id), Some(name)) = (guid(&queue, CONTAINER_ID), text(&queue.Name()?)) else {
            continue;
        };
        let container = match read.entry(id) {
            Entry::Occupied(held) => *held.get(),
            // A container Windows does not read says nothing of its queue.
            Entry::Vacant(place) => match container(id) {
                Ok(container) => *place.insert(container),
                Err(_) => continue,
            },
        };
        named.insert(name, container);
    }
    Ok(named)
}

/// What Windows' devices say of the container `id`.
fn container(id: GUID) -> windows_core::Result<Container> {
    let braced = format!("{{{id:?}}}");
    let whole = DeviceInformation::CreateFromIdAsyncWithKindAndAdditionalProperties(
        &HSTRING::from(&braced),
        &keys(&[CATEGORIES]),
        DeviceInformationKind::DeviceContainer,
    )?
    .join()?;
    let elsewhere = texts(&whole, CATEGORIES).iter().any(|category| {
        category == "PrintFax.Printer.File" || category == "PrintFax.Printer.Virtual"
    });
    let members = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(
        &HSTRING::from(format!("{CONTAINER_ID}:=\"{braced}\"")),
        &keys(&[CLASS]),
        DeviceInformationKind::Device,
    )?
    .join()?;
    let mut devices = 0;
    for index in 0..members.Size()? {
        if guid(&members.GetAt(index)?, CLASS) != Some(PRINT_QUEUE) {
            devices += 1;
        }
    }
    Ok(Container {
        own: id != COMPUTER,
        elsewhere,
        devices,
    })
}

/// The names of the properties a read asks Windows for beside a device's own.
fn keys(names: &[&str]) -> IIterable<HSTRING> {
    IIterable::from(
        names
            .iter()
            .map(|name| HSTRING::from(*name))
            .collect::<Vec<_>>(),
    )
}

/// The identifier Windows holds for `device` under `key`, where it holds one.
fn guid(device: &DeviceInformation, key: &str) -> Option<GUID> {
    device
        .Properties()
        .and_then(|properties| properties.Lookup(&HSTRING::from(key)))
        .and_then(|value| value.cast::<IPropertyValue>())
        .and_then(|value| value.GetGuid())
        .ok()
}

/// The texts Windows holds for `device` under `key`, or none.
fn texts(device: &DeviceInformation, key: &str) -> Vec<String> {
    let mut array = Array::new();
    let held = device
        .Properties()
        .and_then(|properties| properties.Lookup(&HSTRING::from(key)))
        .and_then(|value| value.cast::<IPropertyValue>())
        .and_then(|value| value.GetStringArray(&mut array));
    if held.is_err() {
        return Vec::new();
    }
    array.iter().filter_map(text).collect()
}

/// `value` as Rust's text, where it is text Rust can hold.
fn text(value: &HSTRING) -> Option<String> {
    String::from_utf16(value).ok()
}

/// A page of Windows' own settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPage {
    /// Printers and scanners, where she adds a printer, chooses her default and sees what each
    /// holds.
    Printers,
}

impl SettingsPage {
    /// The address Windows opens the page by.
    fn address(self) -> &'static str {
        match self {
            Self::Printers => "ms-settings:printers",
        }
    }
}

/// Why a page of Windows' settings was not opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unopened {
    /// Windows did not open it, and does not say why.
    NotOpened,
    /// Windows refused to open it. Windows' code.
    Refused(i32),
}

impl fmt::Display for Unopened {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotOpened => formatter.write_str("Windows did not open the page of its settings"),
            Self::Refused(code) => write!(
                formatter,
                "Windows refused to open the page of its settings (0x{code:08X})"
            ),
        }
    }
}

impl Error for Unopened {}

/// Opens `page` of Windows' own settings in front of the program's window.
///
/// # Errors
///
/// [`Unopened`] where Windows did not open the page.
pub fn open_settings(page: SettingsPage) -> Result<(), Unopened> {
    opened(
        Uri::CreateUri(&HSTRING::from(page.address()))
            .and_then(|address| Launcher::LaunchUriAsync(&address)?.join()),
    )
}

/// What Windows' answer to opening a page comes to.
fn opened(launched: windows_core::Result<bool>) -> Result<(), Unopened> {
    match launched {
        Ok(true) => Ok(()),
        Ok(false) => Err(Unopened::NotOpened),
        Err(error) => Err(Unopened::Refused(error.code().0)),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{Container, Installed, Kind, Reads, Unopened, kind, listed, opened, writes_a_file};
    use crate::windows::spooler::Queue;

    /// The container of a printer Windows found: a device of its own beside the queue.
    const FOUND: Container = Container {
        own: true,
        elsewhere: false,
        devices: 5,
    };
    /// The container of a queue that stands alone, as a file printer's does.
    const ALONE: Container = Container {
        own: true,
        elsewhere: false,
        devices: 0,
    };
    /// The container Windows names a printer that writes a file.
    const FILE: Container = Container {
        own: true,
        elsewhere: true,
        devices: 0,
    };
    /// This computer itself, which holds every device of it.
    const COMPUTER: Container = Container {
        own: false,
        elsewhere: false,
        devices: 40,
    };

    fn queue(name: &str, attributes: u32, port: Option<&str>) -> Queue {
        Queue {
            name: name.to_owned(),
            attributes,
            port: port.map(str::to_owned),
        }
    }

    fn installed(name: &str, default: bool, kind: Kind) -> Installed {
        Installed {
            name: name.to_owned(),
            default,
            kind,
        }
    }

    #[test]
    fn a_printer_with_a_device_beside_its_queue_puts_ink_on_paper() {
        assert_eq!(kind(0, Some("WSD-1b5bc4b8"), Some(FOUND)), Kind::Paper);
    }

    #[test]
    fn a_file_printer_goes_elsewhere_by_its_container_or_its_port() {
        assert_eq!(kind(0, Some("PORTPROMPT:"), Some(FILE)), Kind::Elsewhere);
        assert_eq!(
            kind(0, Some("Documents\\*.pdf"), Some(ALONE)),
            Kind::Elsewhere
        );
        assert_eq!(
            kind(0, Some(r"C:\Users\clerk\printed.pdf"), None),
            Kind::Elsewhere
        );
        assert_eq!(kind(0, Some("nul:"), None), Kind::Elsewhere);
        assert_eq!(kind(0, Some("FILE:"), None), Kind::Elsewhere);
    }

    #[test]
    fn a_printer_whose_container_windows_calls_a_file_goes_elsewhere_whatever_its_port() {
        assert_eq!(kind(0, Some("WSD-1b5bc4b8"), Some(FILE)), Kind::Elsewhere);
    }

    #[test]
    fn a_fax_goes_elsewhere_though_it_holds_a_device() {
        assert_eq!(kind(0x4000, Some("SHRFAX:"), Some(FOUND)), Kind::Elsewhere);
    }

    #[test]
    fn a_queue_alone_on_a_port_of_its_own_is_unsaid() {
        assert_eq!(kind(0, Some("IP_192.0.2.7"), Some(ALONE)), Kind::Unsaid);
        assert_eq!(kind(0, Some("IP_192.0.2.7"), None), Kind::Unsaid);
    }

    #[test]
    fn this_computers_own_devices_say_nothing_of_a_printer() {
        assert_eq!(kind(0, Some("USB001"), Some(COMPUTER)), Kind::Unsaid);
    }

    #[test]
    fn another_computers_printer_is_marked_by_its_container_alone() {
        assert_eq!(kind(0x10, None, Some(FOUND)), Kind::Paper);
        assert_eq!(kind(0x10, None, None), Kind::Unsaid);
    }

    #[test]
    fn a_share_of_another_computers_is_no_file() {
        assert!(!writes_a_file(r"\\office\receipts"));
        assert!(writes_a_file("FILE:, PORTPROMPT:"));
        assert!(!writes_a_file("FILE:, USB001"));
        assert!(!writes_a_file(""));
    }

    #[test]
    fn a_device_and_print_to_pdf_are_told_apart_and_her_default_is_marked() {
        let containers = HashMap::from([
            ("EPSON L3250".to_owned(), FOUND),
            ("Microsoft Print to PDF".to_owned(), FILE),
        ]);
        let queues = vec![
            queue("Microsoft Print to PDF", 0, Some("PORTPROMPT:")),
            queue("EPSON L3250", 0, Some("WSD-1b5bc4b8")),
        ];
        assert_eq!(
            listed(queues, Some("EPSON L3250"), &containers),
            [
                installed("Microsoft Print to PDF", false, Kind::Elsewhere),
                installed("EPSON L3250", true, Kind::Paper),
            ]
        );
    }

    #[test]
    fn two_devices_are_each_paper_and_none_is_default_where_she_holds_none() {
        let containers =
            HashMap::from([("Counter".to_owned(), FOUND), ("Office".to_owned(), FOUND)]);
        let queues = vec![
            queue("Counter", 0, Some("USB001")),
            queue("Office", 0, Some("WSD-9")),
        ];
        assert_eq!(
            listed(queues, None, &containers),
            [
                installed("Counter", false, Kind::Paper),
                installed("Office", false, Kind::Paper),
            ]
        );
    }

    #[test]
    fn a_list_without_a_device_holds_an_unsaid_printer_as_unsaid() {
        let containers = HashMap::from([("Microsoft Print to PDF".to_owned(), FILE)]);
        let queues = vec![
            queue("Microsoft Print to PDF", 0, Some("PORTPROMPT:")),
            queue("Receipts", 0, Some("IP_192.0.2.7")),
        ];
        assert_eq!(
            listed(queues, Some("Receipts"), &containers),
            [
                installed("Microsoft Print to PDF", false, Kind::Elsewhere),
                installed("Receipts", true, Kind::Unsaid),
            ]
        );
    }

    #[test]
    fn no_printers_list_as_none() {
        assert_eq!(listed(Vec::new(), None, &HashMap::new()), []);
    }

    #[test]
    fn a_second_ask_while_a_read_is_in_flight_waits_for_it() {
        let mut reads = Reads::new();
        assert!(reads.ask(1));
        assert!(!reads.ask(2));
        assert_eq!(reads.answered(), [1, 2]);
        assert!(reads.ask(3), "an ask after the answer reads Windows again");
        assert_eq!(reads.answered(), [3]);
        assert_eq!(reads.answered(), Vec::<i32>::new());
    }

    #[test]
    fn a_page_windows_did_not_open_is_said_so() {
        assert_eq!(opened(Ok(true)), Ok(()));
        assert_eq!(opened(Ok(false)), Err(Unopened::NotOpened));
        let refused =
            windows_core::Error::from_hresult(windows_core::HRESULT(0x8007_0005_u32.cast_signed()));
        assert_eq!(
            opened(Err(refused)),
            Err(Unopened::Refused(0x8007_0005_u32.cast_signed()))
        );
    }
}
