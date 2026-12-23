//! A document the program holds, shown inert, and printed.
//!
//! A drawing shows a document with [`document`], by a name of the program's own, and an effect
//! asks for it to be printed with [`print`], by the same name. What is shown is the document as
//! its author wrote it, able to do nothing: no script runs in it, it asks the network for
//! nothing, it goes nowhere, and nothing of the program is within its reach. A page of the web is
//! another thing, and this module offers none.
//!
//! Windows shows it with its web view. The engine is sent to one address that no network holds
//! and is answered there, from memory, with the document's own bytes under a policy that forbids
//! script and every fetch; every other request it makes is refused, and every other place it
//! would go is cancelled. Each of these is set before the document is given, and where one is
//! refused the document is not given: a view that is not inert shows nothing. Beneath them, the
//! engine itself is started with every connection sent where nothing listens and every name left
//! unfound, so that what it reaches for ahead of any request reaches nothing.
//!
//! The engine keeps its data in a folder of the launch's own under the user's temporary folder,
//! so that an engine a killed launch left running does not stop a later one. When the window
//! closes the folder is removed but for what the engine, still closing, holds; that, and a killed
//! launch's whole folder, the next launch that shows a document removes.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::error::Error;
use std::fmt;
use std::hash::Hash;
use std::panic::Location;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use crate::logic::{Asks, Places, Slip};
use windows_core::{EventRevoker, HSTRING, Interface as _};
use windows_reactor::{
    Border, Callback, Component, ComponentContext, ElementRef, IntegrationError, LocalSender, View,
    ViewContext, WebView2,
};

use self::bindings::{
    CoreWebView2, CoreWebView2Environment, CoreWebView2PermissionState,
    CoreWebView2PrintOrientation, CoreWebView2PrintSettings, CoreWebView2PrintStatus,
    CoreWebView2ProcessFailedKind, CoreWebView2WebResourceContext,
    CoreWebView2WebResourceRequestSourceKinds, CoreWebView2WebResourceRequestedEventArgs,
    CryptographicBuffer, IRandomAccessStream, InMemoryRandomAccessStream, PdfDocument,
};
pub use self::hosting::{EngineWindow, Hosting, HostingStep, Stage};
pub use self::paper::{Copies, PageOrientation, Pages, Print};
use self::paper::{past, ranges};
use self::prints::Prints;
use crate::windows::again;
use crate::windows::spooler::{self, Sheet, Unread};
use crate::windows::told::Told;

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
    reason = "written by Microsoft's generator from the web view's own metadata: see `tools/bind`"
)]
#[rustfmt::skip]
mod bindings;
mod folder;
mod hosting;
mod paper;
mod prints;

/// The margin a print leaves at each edge of the paper, in the engine's inches: 1 cm.
const MARGIN: f64 = 1.0 / 2.54;
/// The spooler's tenths of a millimetre in the engine's inch.
const TENTHS_IN_AN_INCH: f64 = 254.0;

/// Where the engine is sent for the document. No network holds a name under `.invalid`, so where
/// the answer from memory does not come, nothing does.
const ADDRESS: &str = "https://document.pamba.invalid/";
/// What the document's answer carries: its kind, and the policy the engine holds it to. No source
/// of script is allowed, and `sandbox` allows none either. Styles written in the document and
/// images and fonts carried in it are allowed, and no fetch of any kind.
const SHOWN: &str = "Content-Type: text/html; charset=utf-8\n\
     Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; img-src data:; \
     font-src data:; form-action 'none'; base-uri 'none'; sandbox\n\
     X-Content-Type-Options: nosniff\n\
     Referrer-Policy: no-referrer\n\
     Cache-Control: no-store";
const REFUSED: &str = "Cache-Control: no-store";
/// What the engine is started with, so that what it reaches for ahead of any request leaves the
/// machine for nowhere:
/// - `--proxy-server=http://0.0.0.0:1`: every connection goes to the unspecified address, which
///   nothing can listen on and Windows refuses to connect to;
/// - `--proxy-bypass-list=<-loopback>`: takes away the engine's own exception for this machine, so
///   a connection to it goes to that proxy too;
/// - `--host-resolver-rules="MAP * ~NOTFOUND"`: every name is answered "not found", and no
///   resolver is asked.
const OFF_THE_NETWORK: &str = r#"--proxy-server=http://0.0.0.0:1 --proxy-bypass-list=<-loopback> --host-resolver-rules="MAP * ~NOTFOUND""#;
/// The code given where the whole document did not reach the engine and Windows named no failure -
/// a document longer than Windows counts, or fewer bytes written than it holds: Windows' own code
/// for a failure it names no further.
const E_FAIL: i32 = i32::from_ne_bytes(0x8000_4005_u32.to_ne_bytes());

/// Why a document is not shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unshown {
    /// The web view's engine did not start: Windows has none, or the engine could not make the
    /// folder it keeps. Windows' code, where it gave one: the web view does not always say why.
    NoEngine(Option<i32>),
    /// The engine started and refused a step of making the view inert, as one too old for a step
    /// does, so it was given nothing. Windows' code.
    Refused(i32),
    /// The engine did not load the document. Its own status for why.
    Unloaded(i32),
    /// The engine's process ended while the document stood.
    Stopped,
}

impl fmt::Display for Unshown {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoEngine(Some(code)) => {
                write!(
                    formatter,
                    "the web view's engine did not start (0x{code:08X})"
                )
            }
            Self::NoEngine(None) => formatter.write_str("the web view's engine did not start"),
            Self::Refused(code) => write!(
                formatter,
                "the web view's engine refused a step of making it inert (0x{code:08X})"
            ),
            Self::Unloaded(status) => write!(
                formatter,
                "the web view's engine did not load the document (status {status})"
            ),
            Self::Stopped => formatter.write_str("the web view's engine stopped"),
        }
    }
}

impl Error for Unshown {}

/// Where a print goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Printer {
    /// The printer Windows holds as the person's default.
    Default,
    /// The printer of this name, as Windows lists it.
    Named(String),
}

/// Why a document was not printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unprinted {
    /// The drawing that followed the ask gave no document that name, or the document left the
    /// drawing before its turn came. Nothing was sent to a printer.
    NoDocument,
    /// The document could not be shown, so there was nothing to print.
    Unshown(Unshown),
    /// Windows has no printer of the name given, or none by default, or the printer does not
    /// answer.
    NoPrinter,
    /// A run of pages asked reaches past the document's last page, as the print lays the document
    /// out: the document's count of pages, and the first run asked, in the order given, that
    /// reaches past it. Nothing was printed.
    NoSuchPage { pages: u32, refused: Pages },
    /// The engine took the print and then said it failed, and no more.
    Failed,
    /// The engine refused the print. Windows' code.
    Refused(i32),
    /// The document left the drawing, or its engine stopped, while the engine had the print in
    /// hand. Whether it printed is not known: asking again may print it twice.
    Unheard,
}

impl fmt::Display for Unprinted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDocument => formatter.write_str("no document of that name is shown"),
            Self::Unshown(why) => write!(formatter, "the document is not shown: {why}"),
            Self::NoPrinter => formatter.write_str("the printer is not there or does not answer"),
            Self::NoSuchPage { pages, refused } => write!(
                formatter,
                "the pages {refused} reach past the document's {pages}"
            ),
            Self::Failed => formatter.write_str("the print failed"),
            Self::Refused(code) => write!(formatter, "the print was refused (0x{code:08X})"),
            Self::Unheard => formatter.write_str("the document left before its print was heard of"),
        }
    }
}

impl Error for Unprinted {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Unshown(why) => Some(why),
            _ => None,
        }
    }
}

/// What answers the asker of a print.
type Done = Box<dyn FnOnce(Result<(), Unprinted>)>;

/// A print asked of a document, and whom to answer.
struct Asked {
    print: Print,
    done: Done,
}

/// What a drawing's name for a document stands for: the prints asked of it that the document has
/// not yet taken, and the way to tell the document that there are some.
#[derive(Default)]
struct Slot {
    asked: RefCell<VecDeque<Asked>>,
    /// The document drawn under this name, by its own number, and how it is told.
    shown: RefCell<Option<(u64, LocalSender<Event>)>>,
}

#[derive(Default)]
struct Documents {
    places: Places<Rc<Slot>>,
    asks: Asks<Asked>,
}

thread_local! {
    /// The documents of the window that stands on this thread; none where no window does.
    static DOCUMENTS: RefCell<Option<Documents>> = const { RefCell::new(None) };
    /// The number the next document drawn takes, to tell it from one drawn under its name before.
    static NEXT: Cell<u64> = const { Cell::new(1) };
}

/// The window stands on this thread.
pub(crate) fn stands() {
    DOCUMENTS.with_borrow_mut(|documents| *documents = Some(Documents::default()));
}

/// The window has gone: every print still waiting for a drawing is answered.
pub(crate) fn gone() {
    let waiting = DOCUMENTS.with_borrow_mut(|documents| {
        documents
            .take()
            .map(|mut documents| documents.asks.take(&documents.places))
    });
    // No drawing follows, so none of them reaches a document. Not borrowed while an asker is
    // answered: it may ask again.
    for (_, print) in waiting.into_iter().flatten() {
        (print.done)(Err(Unprinted::NoDocument));
    }
    // One window is the launch's; WinUI starts once in a process.
    if let Some(Some(launch)) = LAUNCH.get() {
        launch.end();
    }
}

/// Runs `make` with documents of their own, which no window stands for and no print of which is
/// carried out; what a window standing on this thread holds is as it was once `make` returns, or
/// once it unwinds.
pub(crate) fn apart<T>(make: impl FnOnce() -> T) -> T {
    struct Restore(Option<Documents>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let standing = self.0.take();
            DOCUMENTS.with_borrow_mut(|documents| *documents = standing);
        }
    }
    let _restore =
        Restore(DOCUMENTS.with_borrow_mut(|documents| documents.replace(Documents::default())));
    make()
}

/// Makes one drawing: the documents `draw` names are kept, and those the drawing before named and
/// this one did not are dropped. Gives what `draw` made, the count of prints asked so far, and the
/// drawing's slips over the names it gave its documents.
pub(crate) fn drawing<T>(draw: impl FnOnce() -> T) -> (T, (u64, Vec<Slip>)) {
    DOCUMENTS.with_borrow_mut(|documents| {
        if let Some(documents) = documents {
            documents.places.begin();
        }
    });
    // Not borrowed while the program draws: its drawing calls `document`.
    let drawn = draw();
    let made = DOCUMENTS.with_borrow_mut(|documents| {
        documents.as_mut().map_or((0, Vec::new()), |documents| {
            let slips = documents.places.end();
            (documents.asks.made(), slips)
        })
    });
    (drawn, made)
}

/// Hands each print asked since the drawing before to the document this drawing gave its name,
/// and answers each whose name the drawing did not give.
pub(crate) fn carry_out() {
    let asked = DOCUMENTS.with_borrow_mut(|documents| {
        documents
            .as_mut()
            .map(|documents| documents.asks.take(&documents.places))
    });
    // Not borrowed while a document is told or an asker answered: either may ask again.
    for (slot, print) in asked.into_iter().flatten() {
        match slot {
            Some(slot) => {
                slot.asked.borrow_mut().push_back(print);
                let shown = slot.shown.borrow().as_ref().map(|(_, told)| told.clone());
                if let Some(told) = shown {
                    let _ = told.send(Event::Asked);
                }
            }
            None => (print.done)(Err(Unprinted::NoDocument)),
        }
    }
}

/// A document the program holds, to be shown inert: made by [`document`], and a part of a drawing
/// like any control.
///
/// From the first document a program shows, its process's web view engine reaches no network, and
/// Pamba offers no view that does.
pub struct Document {
    given: Given,
}

/// A document shown inert under the name this drawing calls `name`: `html` is the whole of an HTML
/// document, in UTF-8, as the program holds it.
///
/// It is shown as its author wrote it and can do nothing. No script in it runs. What it carries
/// in itself is shown: its own styles, and images and fonts written into it as data. What it
/// would fetch is not fetched, a link in it goes nowhere, and it reaches nothing of the program.
/// She reads it, selects and copies its text, scrolls it and enlarges it.
///
/// The document fills the room the drawing gives it; stand it in an element of the size it is to
/// take. It is loaded again only when `html` changes: a program that keeps the same `Arc` from
/// one drawing to the next is compared by the pointer alone.
///
/// The name is the program's own, as for [`named`](crate::windows::Nameable::named), and is kept as `named`
/// keeps one: where a drawing gives it to more than one document, the first keeps it and a print of
/// the name reaches that one, and the program is told of the others as `named` tells.
///
/// ```no_run
/// use std::sync::Arc;
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// enum Paper {
///     Receipt,
/// }
///
/// // In the drawing: the receipt, and a message of the program's when it stands or cannot.
/// fn receipt(messages: &pamba_windows::old::Messages<bool>, paper: Arc<[u8]>) -> pamba_windows::old::ui::View {
///     pamba_windows::old::document(Paper::Receipt, paper)
///         .automation_name("Receipt")
///         .on_shown(messages.callback(|shown: Result<(), pamba_windows::old::Unshown>| shown.is_ok()))
///         .into()
/// }
///
/// // Where the program's effect is performed: what came of the print is sent on as a message.
/// fn print(messages: pamba_windows::logic::Sender<bool>) {
///     pamba_windows::old::print(Paper::Receipt, pamba_windows::old::Printer::Default, move |printed| {
///         let _ = messages.send(printed.is_ok());
///     });
/// }
/// ```
#[must_use]
#[track_caller]
pub fn document<K: Hash + Eq + fmt::Debug + 'static>(name: K, html: Arc<[u8]>) -> Document {
    let at = Location::caller();
    let slot = if again::kept() {
        let given = DOCUMENTS.with_borrow_mut(|documents| {
            documents
                .as_mut()
                .map(|documents| documents.places.named_giving(name, at, Rc::default))
        });
        match given {
            Some((slot, giving)) => {
                again::keep(move || {
                    DOCUMENTS.with_borrow_mut(|documents| {
                        if let Some(documents) = documents {
                            let _ = documents.places.give_again(&giving);
                        }
                    });
                });
                slot
            }
            None => Rc::default(),
        }
    } else {
        DOCUMENTS.with_borrow_mut(|documents| match documents {
            Some(documents) => documents.places.named(name, at, Rc::default),
            // No window is being drawn: the document stands for nothing that can be asked.
            None => Rc::default(),
        })
    };
    Document {
        given: Given {
            slot,
            html,
            told: None,
            name: None,
        },
    }
}

impl Document {
    /// Tells `told` each time the document comes to stand, and when it cannot be shown or no
    /// longer is.
    #[must_use]
    pub fn on_shown(mut self, told: Callback<Result<(), Unshown>>) -> Self {
        self.given.told = Some(told);
        self
    }

    /// What a screen reader calls the document.
    #[must_use]
    pub fn automation_name(mut self, name: impl AsRef<str>) -> Self {
        self.given.name = Some(name.as_ref().to_owned());
        self
    }
}

impl fmt::Debug for Document {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Document")
            .field("bytes", &self.given.html.len())
            .finish_non_exhaustive()
    }
}

impl From<Document> for View {
    fn from(document: Document) -> Self {
        Self::component::<Shown>(document.given)
    }
}

/// Asks for the document the drawing calls `name` to be printed: what a program's effect comes to
/// where its logic says a document goes to paper.
///
/// Called while an effect is performed, on the window's thread. It is carried out once the drawing
/// that follows the step stands and the document does, so a document may be printed by the step
/// that first shows it. A document's prints are carried out one after another, in the order
/// asked. `done` is called once, on the window's thread, with what came of it; send that on as a
/// message of the program's.
///
/// `print` is a [`Printer`] alone, for one copy of every page, portrait, or a [`Print`] that says
/// more. The document is printed at its own scale on the printer's default paper, 1 cm in from
/// each edge, without its background colours and images and with neither an address nor a date
/// around it: lay it out within that. No window of Windows' is opened. `Ok` is Windows taking the
/// document for the printer: Microsoft does not say whether that is the job queued or the paper
/// out, so no more is claimed.
pub fn print<K: Hash + Eq + 'static>(
    name: K,
    print: impl Into<Print>,
    done: impl FnOnce(Result<(), Unprinted>) + 'static,
) {
    let asked = Asked {
        print: print.into(),
        done: Box::new(done),
    };
    let unasked = DOCUMENTS.with_borrow_mut(|documents| match documents {
        Some(documents) => {
            documents.asks.ask(name, asked);
            None
        }
        None => Some(asked),
    });
    // No window of the program stands on this thread.
    if let Some(asked) = unasked {
        (asked.done)(Err(Unprinted::NoDocument));
    }
}

/// A print's settings for how the document is laid out on its paper, which the print and the
/// count of its pages share.
fn laid_out(
    environment: &CoreWebView2Environment,
    print: &Print,
) -> windows_core::Result<CoreWebView2PrintSettings> {
    let settings = environment.CreatePrintSettings()?;
    settings.SetShouldPrintHeaderAndFooter(false)?;
    // Set though each is the engine's default too, so that the page a document is laid out for does
    // not move with a later engine's defaults.
    settings.SetScaleFactor(1.0)?;
    settings.SetMarginTop(MARGIN)?;
    settings.SetMarginBottom(MARGIN)?;
    settings.SetMarginLeft(MARGIN)?;
    settings.SetMarginRight(MARGIN)?;
    settings.SetShouldPrintBackgrounds(false)?;
    settings.SetOrientation(match print.orientation {
        PageOrientation::Portrait => CoreWebView2PrintOrientation::Portrait,
        PageOrientation::Landscape => CoreWebView2PrintOrientation::Landscape,
    })?;
    Ok(settings)
}

/// What came of a print, by what the engine said of it: its status, or Windows' code.
fn outcome(status: Result<CoreWebView2PrintStatus, i32>) -> Result<(), Unprinted> {
    match status {
        Ok(CoreWebView2PrintStatus::Succeeded) => Ok(()),
        Ok(CoreWebView2PrintStatus::PrinterUnavailable) => Err(Unprinted::NoPrinter),
        Ok(_) => Err(Unprinted::Failed),
        Err(code) => Err(Unprinted::Refused(code)),
    }
}

/// What a drawing gives a document.
#[derive(Clone)]
struct Given {
    slot: Rc<Slot>,
    html: Arc<[u8]>,
    told: Option<Callback<Result<(), Unshown>>>,
    name: Option<String>,
}

impl PartialEq for Given {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.slot, &other.slot)
            && same(&self.html, &other.html)
            && self.told == other.told
            && self.name == other.name
    }
}

/// Whether two documents are the same bytes: by the pointer where a program kept its `Arc`.
fn same(one: &Arc<[u8]>, other: &Arc<[u8]>) -> bool {
    Arc::ptr_eq(one, other) || one == other
}

/// What the engine's events, which Windows may raise from any thread, tell the document.
enum Report {
    /// The bytes given at this count are in the stream the engine reads them from, with how many
    /// were written, or Windows' code for why not.
    Written(u64, Result<(InMemoryRandomAccessStream, u32), i32>),
    /// A journey of the engine's ended: its number, whether it arrived, and its status.
    Arrived {
        journey: u64,
        loaded: bool,
        status: i32,
    },
    /// A step of holding the document inert was refused. Windows' code.
    Refused(i32),
    /// The engine's process ended.
    Stopped,
    /// The paper the print in hand goes on, read for the bytes given at this count.
    Sheet(u64, Result<Sheet, Unread>),
    /// The pages of the bytes given at this count, as the print in hand lays them out, or Windows'
    /// code for why they were not counted.
    Counted(u64, Result<u32, i32>),
    /// The engine says what came of the print in hand: its status, or Windows' code.
    Printed(Result<CoreWebView2PrintStatus, i32>),
    /// One of the engine's processes failed, of the engine's kind.
    Failed(i32),
    /// The document has left the drawing.
    Gone,
}

enum Event {
    /// The engine's core is here, or why it is not.
    Core(Result<CoreWebView2, Unshown>),
    Reported(Report),
    /// The document's name holds prints asked of it.
    Asked,
}

/// What the engine's events decide by, wherever Windows raises them.
struct Held {
    environment: CoreWebView2Environment,
    /// The document's bytes, as the engine reads them.
    stream: Mutex<Option<InMemoryRandomAccessStream>>,
    /// Whether the layer has sent the engine to the document and that journey has not yet begun.
    /// One journey is let through for each time the layer sends it, and no other.
    sent: AtomicBool,
    /// The number of the journey that was let through.
    journey: AtomicU64,
    reports: Sender<Report>,
}

impl Held {
    /// Reports a step of holding the document inert that Windows refused.
    fn hold(&self, step: windows_core::Result<()>) {
        if let Err(error) = step {
            let _ = self.reports.send(Report::Refused(error.code().0));
        }
    }

    /// Answers a request of the engine's: the document's own with its bytes, and any other with a
    /// refusal.
    fn answer(
        &self,
        asked: &CoreWebView2WebResourceRequestedEventArgs,
    ) -> windows_core::Result<()> {
        let stream = if asked.Request()?.Uri()? == ADDRESS {
            let stream = self.stream.lock().unwrap_or_else(PoisonError::into_inner);
            stream
                .as_ref()
                .map(InMemoryRandomAccessStream::CloneStream)
                .transpose()?
        } else {
            None
        };
        let response = match stream {
            Some(stream) => self.environment.CreateWebResourceResponse(
                &stream,
                200,
                &HSTRING::from("OK"),
                &HSTRING::from(SHOWN),
            )?,
            None => self.environment.CreateWebResourceResponse(
                None::<&IRandomAccessStream>,
                403,
                &HSTRING::from("Forbidden"),
                &HSTRING::from(REFUSED),
            )?,
        };
        asked.SetResponse(&response)
    }
}

/// A step of showing the document that Windows refused, with its code.
fn refused(error: &windows_core::Error) -> Unshown {
    Unshown::Refused(error.code().0)
}

/// This launch's engine folder, taken with the first document. `None` inside where none could be
/// taken, and the engine keeps Windows' own.
static LAUNCH: OnceLock<Option<folder::Launch>> = OnceLock::new();

/// Gives the engine, for the whole process and before the first document's engine is asked for,
/// [`OFF_THE_NETWORK`] and a folder of this launch's own; then removes, apart from the window's
/// thread, the folders of the program's launches that no longer run. The engine reads both
/// variables when it starts; a value the process inherited, which could carry a debugging port or
/// a proxy of its own, is replaced.
fn ready_the_engine() {
    LAUNCH.get_or_init(|| {
        let place = folder::place();
        let launch = folder::Launch::take(&place).ok();
        #[allow(
            unsafe_code,
            reason = "the one write of the process's environment, which the engine reads"
        )]
        // SAFETY: the standard library's documentation of `set_var` at 1.100.0: "This function is
        // also always sound to call on Windows, in single-threaded and multi-threaded programs."
        unsafe {
            std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", OFF_THE_NETWORK);
            if let Some(launch) = &launch {
                std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", launch.folder());
            }
        }
        // Where no thread can be had, the folders wait for a later launch.
        let _ = std::thread::Builder::new()
            .name("pamba-windows: engine folders".to_owned())
            .spawn(move || folder::sweep(&place));
        launch
    });
}

/// What the engine's failure to start says. A code of 0 is no code: the web view did not say why.
fn unstarted(error: IntegrationError) -> Unshown {
    match error {
        IntegrationError::Native(code) if code != 0 => Unshown::NoEngine(Some(code)),
        IntegrationError::Native(_) | IntegrationError::Unavailable => Unshown::NoEngine(None),
    }
}

/// Where a view's ask for its engine stands. The reactor answers an ask after the view has left
/// the drawing too, so the answer reads this to know whether a view is left to take it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    /// Not asked.
    Unasked,
    /// Asked, with no answer yet.
    Waiting,
    /// Answered and not yet taken by the view: given where an engine came.
    Answered { given: bool },
    /// Answered and taken by the view, whose step told the answer.
    Taken { given: bool },
    /// The view has left the drawing.
    Left,
}

/// The step that ends the hosting of a view that leaves the drawing with its ask at `ask`, having
/// closed its engine where `closed`. None where nothing was asked, or where the view's last step,
/// a refusal, already ended it.
fn closing(ask: Ask, closed: bool) -> Option<HostingStep> {
    if closed {
        return Some(HostingStep::Closed);
    }
    match ask {
        Ask::Waiting | Ask::Answered { given: false } => Some(HostingStep::Dropped),
        Ask::Answered { given: true } | Ask::Taken { given: true } => Some(HostingStep::Unclosed),
        Ask::Unasked | Ask::Taken { given: false } | Ask::Left => None,
    }
}

/// A document in a drawing: the engine's control, and the document's own small state.
struct Shown {
    number: u64,
    slot: Rc<Slot>,
    html: Arc<[u8]>,
    control: ElementRef<WebView2>,
    /// The automation identifier the control is drawn with, by which its web view is found.
    tag: Rc<str>,
    /// The control's web view, once its engine has started: closed when the document leaves the
    /// drawing.
    engine: Rc<RefCell<Option<crate::windows::xaml::WebView>>>,
    /// How often the engine has been asked for: once, and once more for each time a document that
    /// could not be shown was given other bytes.
    attempt: u64,
    /// Where the latest ask for the engine stands, shared with its answer.
    ask: Rc<Cell<Ask>>,
    core: Option<CoreWebView2>,
    /// The engine's browser process, once the engine has told it.
    process: Option<u32>,
    held: Option<Arc<Held>>,
    /// The engine's events while they are listened to.
    listened: Vec<EventRevoker>,
    /// How often bytes have been given to the engine.
    given: u64,
    cannot: Option<Unshown>,
    prints: Prints<Done>,
    /// The print in hand while its pages are counted, and the count of bytes given it counts.
    counting: Option<(Print, u64)>,
    reports: Sender<Report>,
    reported: Arc<Mutex<Receiver<Report>>>,
}

impl Shown {
    /// Starts the one task that waits for the engine's next report.
    fn wait(reported: &Arc<Mutex<Receiver<Report>>>, context: &ComponentContext<'_, Self>) {
        let reported = Arc::clone(reported);
        let _ = context.spawn_background(move |_| {
            let report = reported
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .recv()
                .unwrap_or(Report::Gone);
            Event::Reported(report)
        });
    }

    /// Takes the name `slot` as this document's.
    fn claim(&self, told: LocalSender<Event>) {
        *self.slot.shown.borrow_mut() = Some((self.number, told));
    }

    /// Lets go of the document's name, where another document has not taken it since.
    fn release(&self) -> bool {
        let mut shown = self.slot.shown.borrow_mut();
        let ours = shown
            .as_ref()
            .is_some_and(|(number, _)| *number == self.number);
        if ours {
            *shown = None;
        }
        ours
    }

    /// Makes the engine inert and listens to it: every setting, refusal and cancellation, before
    /// it is given anything.
    fn inert(&self, core: &CoreWebView2) -> windows_core::Result<(Arc<Held>, Vec<EventRevoker>)> {
        let settings = core.Settings()?;
        settings.SetIsScriptEnabled(false)?;
        settings.SetIsWebMessageEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetAreDefaultScriptDialogsEnabled(false)?;
        settings.SetAreBrowserAcceleratorKeysEnabled(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetIsBuiltInErrorPageEnabled(false)?;
        settings.SetIsGeneralAutofillEnabled(false)?;
        settings.SetIsPasswordAutosaveEnabled(false)?;
        settings.SetIsSwipeNavigationEnabled(false)?;
        settings.SetIsReputationCheckingRequired(false)?;

        let held = Arc::new(Held {
            environment: core.Environment()?,
            stream: Mutex::new(None),
            sent: AtomicBool::new(false),
            journey: AtomicU64::new(0),
            reports: self.reports.clone(),
        });
        let mut listened = Vec::new();

        // Every request the engine makes, from the document and from any frame of it.
        let answers = Arc::clone(&held);
        listened.push(core.WebResourceRequested(move |_, asked| {
            answers.hold(asked.ok().and_then(|asked| answers.answer(asked)));
        })?);
        core.AddWebResourceRequestedFilterWithRequestSourceKinds(
            &HSTRING::from("*"),
            CoreWebView2WebResourceContext::All,
            CoreWebView2WebResourceRequestSourceKinds::All,
        )?;

        // The one journey the layer sends the engine on is let through, and every other cancelled.
        let lets = Arc::clone(&held);
        listened.push(core.NavigationStarting(move |_, starting| {
            lets.hold(starting.ok().and_then(|starting| {
                let ours = starting.Uri()? == ADDRESS && lets.sent.swap(false, Ordering::SeqCst);
                if ours {
                    lets.journey
                        .store(starting.NavigationId()?, Ordering::SeqCst);
                    Ok(())
                } else {
                    starting.SetCancel(true)
                }
            }));
        })?);
        let frames = Arc::clone(&held);
        listened.push(core.FrameNavigationStarting(move |_, starting| {
            frames.hold(starting.ok().and_then(|starting| starting.SetCancel(true)));
        })?);
        let windows = Arc::clone(&held);
        listened.push(core.NewWindowRequested(move |_, asked| {
            windows.hold(asked.ok().and_then(|asked| asked.SetHandled(true)));
        })?);
        let permissions = Arc::clone(&held);
        listened.push(core.PermissionRequested(move |_, asked| {
            permissions.hold(
                asked
                    .ok()
                    .and_then(|asked| asked.SetState(CoreWebView2PermissionState::Deny)),
            );
        })?);
        let downloads = Arc::clone(&held);
        listened.push(core.DownloadStarting(move |_, starting| {
            downloads.hold(starting.ok().and_then(|starting| starting.SetCancel(true)));
        })?);
        let schemes = Arc::clone(&held);
        listened.push(core.LaunchingExternalUriScheme(move |_, launching| {
            schemes.hold(
                launching
                    .ok()
                    .and_then(|launching| launching.SetCancel(true)),
            );
        })?);

        // What the engine reports of itself.
        let arrivals = Arc::clone(&held);
        listened.push(core.NavigationCompleted(move |_, completed| {
            arrivals.hold(completed.ok().and_then(|completed| {
                let _ = arrivals.reports.send(Report::Arrived {
                    journey: completed.NavigationId()?,
                    loaded: completed.IsSuccess()?,
                    status: completed.WebErrorStatus()?.0,
                });
                Ok(())
            }));
        })?);
        let failures = Arc::clone(&held);
        listened.push(core.ProcessFailed(move |_, failed| {
            failures.hold(failed.ok().and_then(|failed| {
                let kind = failed.ProcessFailedKind()?;
                let _ = failures.reports.send(Report::Failed(kind.0));
                // The engine starts its lesser processes again by itself.
                if kind == CoreWebView2ProcessFailedKind::BrowserProcessExited
                    || kind == CoreWebView2ProcessFailedKind::RenderProcessExited
                {
                    let _ = failures.reports.send(Report::Stopped);
                }
                Ok(())
            }));
        })?);
        Ok((held, listened))
    }

    /// Puts the document's bytes where the engine reads them from. The engine is sent for them
    /// when Windows says they are written.
    fn give(&mut self) -> Result<(), Unshown> {
        self.given += 1;
        let (given, reports) = (self.given, self.reports.clone());
        // Windows counts a buffer's bytes in 32 bits, and its binding does not check.
        if u32::try_from(self.html.len()).is_err() {
            return Err(Unshown::Refused(E_FAIL));
        }
        let stream = InMemoryRandomAccessStream::new().map_err(|error| refused(&error))?;
        let bytes = CryptographicBuffer::CreateFromByteArray(&self.html)
            .map_err(|error| refused(&error))?;
        let written = stream.clone();
        stream
            .WriteAsync(&bytes)
            .and_then(|writing| {
                writing.when(move |count| {
                    let written = count
                        .map(|count| (written, count))
                        .map_err(|error| error.code().0);
                    let _ = reports.send(Report::Written(given, written));
                })
            })
            .map_err(|error| refused(&error))
    }

    /// Sends the engine for the document, whose bytes are in `stream`.
    fn send(&self, stream: InMemoryRandomAccessStream, count: u32) -> Result<(), Unshown> {
        let (Some(core), Some(held)) = (&self.core, &self.held) else {
            return Ok(());
        };
        if usize::try_from(count).ok() != Some(self.html.len()) {
            return Err(Unshown::Refused(E_FAIL));
        }
        *held.stream.lock().unwrap_or_else(PoisonError::into_inner) = Some(stream);
        held.sent.store(true, Ordering::SeqCst);
        core.Navigate(&HSTRING::from(ADDRESS))
            .map_err(|error| refused(&error))?;
        hosting(self.number, HostingStep::Sent);
        Ok(())
    }

    /// Starts the print whose turn it is, and each after it that cannot be started.
    fn start(&mut self, print: Print) {
        let mut next = Some(print);
        while let Some(print) = next.take() {
            let Err(unprinted) = self.begin(print) else {
                return;
            };
            next = self.finish(Err(unprinted));
        }
    }

    /// Answers the print in hand, and gives the next to start, where one waits.
    fn finish(&mut self, printed: Result<(), Unprinted>) -> Option<Print> {
        self.counting = None;
        let (done, following) = self.prints.printed();
        if let Some(done) = done {
            done(printed);
        }
        following
    }

    /// Answers the print in hand where it could not go on, and starts the next.
    fn end(&mut self, went_on: Result<(), Unprinted>) {
        if let Err(unprinted) = went_on
            && let Some(print) = self.finish(Err(unprinted))
        {
            self.start(print);
        }
    }

    /// Begins one print, or says why it could not. A print that names pages first has the
    /// document's pages counted, since the engine, given a page past the end, never answers.
    fn begin(&mut self, print: Print) -> Result<(), Unprinted> {
        if self.core.is_none() || self.held.is_none() {
            return Err(Unprinted::NoDocument);
        }
        if print.pages.is_empty() {
            self.send_print(&print)
        } else {
            self.count(print);
            Ok(())
        }
    }

    /// Reads the paper the print's printer prints on, off the window's thread, since the spooler
    /// may wait on a printer across the network; [`Report::Sheet`] brings it.
    fn count(&mut self, print: Print) {
        let (given, reports) = (self.given, self.reports.clone());
        let name = match &print.to {
            Printer::Named(name) => Some(name.clone()),
            Printer::Default => None,
        };
        self.counting = Some((print, given));
        windows_threading::submit(move || {
            let _ = reports.send(Report::Sheet(given, spooler::sheet(name.as_deref())));
        });
    }

    /// Lays the document out on `sheet` as `print` would print it, into a PDF the engine writes in
    /// memory, and counts its pages with Windows' own reader of PDF; [`Report::Counted`] brings
    /// the count.
    fn lay_out(&self, print: &Print, sheet: Sheet, given: u64) -> Result<(), Unprinted> {
        let (Some(core), Some(held)) = (&self.core, &self.held) else {
            return Err(Unprinted::NoDocument);
        };
        let reports = self.reports.clone();
        laid_out(&held.environment, print)
            .and_then(|settings| {
                settings.SetPageWidth(f64::from(sheet.width) / TENTHS_IN_AN_INCH)?;
                settings.SetPageHeight(f64::from(sheet.length) / TENTHS_IN_AN_INCH)?;
                core.PrintToPdfStreamAsync(&settings)?.when(move |stream| {
                    let unread = reports.clone();
                    let read = stream.and_then(|stream| {
                        PdfDocument::LoadFromStreamAsync(&stream)?.when(move |pdf| {
                            let count = pdf.and_then(|pdf| pdf.PageCount());
                            let _ = reports.send(Report::Counted(
                                given,
                                count.map_err(|error| error.code().0),
                            ));
                        })
                    });
                    if let Err(error) = read {
                        let _ = unread.send(Report::Counted(given, Err(error.code().0)));
                    }
                })
            })
            .map_err(|error| Unprinted::Refused(error.code().0))
    }

    /// Gives the engine the print to print.
    fn send_print(&mut self, print: &Print) -> Result<(), Unprinted> {
        let (Some(core), Some(held)) = (&self.core, &self.held) else {
            return Err(Unprinted::NoDocument);
        };
        let reports = self.reports.clone();
        laid_out(&held.environment, print)
            .and_then(|settings| {
                settings.SetCopies(i32::from(print.copies.get()))?;
                settings.SetPageRanges(&HSTRING::from(ranges(&print.pages)))?;
                if let Printer::Named(name) = &print.to {
                    settings.SetPrinterName(&HSTRING::from(name.as_str()))?;
                }
                core.PrintAsync(&settings)?.when(move |status| {
                    let _ = reports.send(Report::Printed(status.map_err(|error| error.code().0)));
                })
            })
            .map_err(|error| Unprinted::Refused(error.code().0))?;
        self.prints.sent();
        Ok(())
    }

    /// The print being counted is counted again where the document was given other bytes since
    /// its count began, which now stand.
    fn recount(&mut self) {
        let Some((print, counted)) = self.counting.take() else {
            return;
        };
        if counted == self.given {
            self.counting = Some((print, counted));
        } else {
            self.count(print);
        }
    }

    /// The document cannot be shown: its engine is let go, the control leaves the drawing, and
    /// everyone owed an answer is given it.
    fn stop(&mut self, why: Unshown, told: Option<&Callback<Result<(), Unshown>>>) {
        self.listened.clear();
        self.counting = None;
        self.held = None;
        self.core = None;
        self.cannot = Some(why);
        for (done, unprinted) in self.prints.cannot(why) {
            done(Err(unprinted));
        }
        if let Some(told) = told {
            told.call(Err(why));
        }
    }

    /// Takes the prints asked under the document's name, each in its turn.
    fn asked(&mut self) {
        loop {
            // Not borrowed while an asker is answered: it may ask again.
            let Some(asked) = self.slot.asked.borrow_mut().pop_front() else {
                return;
            };
            match self.prints.ask(asked.print, asked.done) {
                (Some(print), _) => self.start(print),
                (None, Some((done, unprinted))) => done(Err(unprinted)),
                (None, None) => {}
            }
        }
    }

    fn reported(&mut self, report: Report, told: Option<&Callback<Result<(), Unshown>>>) {
        match report {
            Report::Written(given, written) if given == self.given => {
                let sent = written
                    .map_err(Unshown::Refused)
                    .and_then(|(stream, count)| self.send(stream, count));
                if let Err(why) = sent {
                    self.stop(why, told);
                }
            }
            // Bytes that other bytes have since replaced, and the document's own leaving.
            Report::Written(..) | Report::Gone => {}
            Report::Arrived {
                journey,
                loaded,
                status,
            } => {
                let ours = self
                    .held
                    .as_ref()
                    .is_some_and(|held| held.journey.load(Ordering::SeqCst) == journey);
                // A journey that was cancelled ends too, and is none of the document's.
                if !ours {
                    return;
                }
                hosting(self.number, HostingStep::Arrived { loaded, status });
                placed(self.number, &self.tag, self.process, Stage::Arrived);
                if loaded {
                    if let Some(told) = told {
                        told.call(Ok(()));
                    }
                    self.recount();
                    if let Some(print) = self.prints.stands() {
                        self.start(print);
                    }
                } else {
                    self.stop(Unshown::Unloaded(status), told);
                }
            }
            Report::Refused(code) => {
                if self.cannot.is_none() {
                    self.stop(Unshown::Refused(code), told);
                }
            }
            Report::Failed(kind) => hosting(self.number, HostingStep::Failed { kind }),
            Report::Stopped => {
                if self.cannot.is_none() {
                    self.stop(Unshown::Stopped, told);
                }
            }
            // A sheet or a count for bytes the document no longer holds, or for a print already
            // answered, is no longer anyone's.
            Report::Sheet(given, sheet) => {
                let Some((print, counted)) = self.counting.take() else {
                    return;
                };
                let laid = if counted == given && given == self.given {
                    match sheet {
                        Ok(sheet) => self.lay_out(&print, sheet, given),
                        Err(Unread::NoPrinter) => Err(Unprinted::NoPrinter),
                        Err(Unread::Refused(code)) => Err(Unprinted::Refused(code)),
                    }
                } else {
                    Ok(())
                };
                self.counting = Some((print, counted));
                self.end(laid);
            }
            Report::Counted(given, count) => {
                let Some((print, counted)) = self.counting.take() else {
                    return;
                };
                if counted != given || given != self.given {
                    self.counting = Some((print, counted));
                    return;
                }
                let sent = count.map_err(Unprinted::Refused).and_then(|count| {
                    match past(&print.pages, count) {
                        Some(refused) => Err(Unprinted::NoSuchPage {
                            pages: count,
                            refused,
                        }),
                        None => self.send_print(&print),
                    }
                });
                self.end(sent);
            }
            Report::Printed(status) => {
                if let Some(print) = self.finish(outcome(status)) {
                    self.start(print);
                }
            }
        }
    }
}

/// Tells the program a step of hosting the document view numbered `view`.
fn hosting(view: u64, step: HostingStep) {
    crate::windows::told::now(Told::Hosting(Hosting { view, step }));
}

/// Tells the program, once the window's content is known, where the view tagged `tag` stands and
/// every window the engine's browser process `process` owns, at `stage`.
fn placed(view: u64, tag: &Rc<str>, process: Option<u32>, stage: Stage) {
    let tag = Rc::clone(tag);
    crate::windows::xaml::when_reached(move || {
        if let Some((left, top, width, height)) =
            crate::windows::xaml::WebView::tagged(&tag).and_then(|view| view.bounds())
        {
            hosting(
                view,
                HostingStep::Laid {
                    at: stage,
                    left,
                    top,
                    width,
                    height,
                },
            );
        }
        if let Some(process) = process {
            let windows = hosting::engine_windows(process, crate::windows::beside::window());
            hosting(view, HostingStep::Windows { at: stage, windows });
        }
    });
}

impl Component for Shown {
    type Input = Given;
    type Message = Event;

    fn create(input: &Self::Input, context: &ComponentContext<'_, Self>) -> Self {
        let (reports, reported) = channel();
        let number = NEXT.replace(NEXT.get() + 1);
        let shown = Self {
            number,
            slot: Rc::clone(&input.slot),
            html: Arc::clone(&input.html),
            control: ElementRef::new(),
            tag: Rc::from(format!("pamba-document-{number}")),
            engine: Rc::default(),
            attempt: 0,
            ask: Rc::new(Cell::new(Ask::Unasked)),
            core: None,
            process: None,
            held: None,
            listened: Vec::new(),
            given: 0,
            cannot: None,
            prints: Prints::new(),
            counting: None,
            reports,
            reported: Arc::new(Mutex::new(reported)),
        };
        let told = context.sender();
        // Prints may have been asked of the name before the document was first drawn.
        let _ = told.send(Event::Asked);
        shown.claim(told);
        Self::wait(&shown.reported, context);
        shown
    }

    fn input_changed(&mut self, input: &Self::Input, context: &ComponentContext<'_, Self>) {
        if !Rc::ptr_eq(&self.slot, &input.slot) {
            self.release();
            self.slot = Rc::clone(&input.slot);
            self.claim(context.sender());
            self.asked();
        }
        if same(&self.html, &input.html) {
            return;
        }
        self.html = Arc::clone(&input.html);
        self.prints.coming();
        if self.cannot.take().is_some() {
            // From the start: another control, and the engine asked for again.
            self.control = ElementRef::new();
            self.attempt += 1;
        } else if self.core.is_some()
            && let Err(why) = self.give()
        {
            self.stop(why, input.told.as_ref());
        }
    }

    fn update(&mut self, message: Self::Message, context: &ComponentContext<'_, Self>) {
        let told = context.input().told.clone();
        match message {
            Event::Core(Ok(core)) => {
                self.ask.set(Ask::Taken { given: true });
                self.process = core.BrowserProcessId().ok();
                hosting(
                    self.number,
                    HostingStep::Given {
                        process: self.process,
                    },
                );
                placed(self.number, &self.tag, self.process, Stage::Given);
                // The control stands in the window once its engine has started; the window's
                // content is walked once its root is known.
                let (engine, tag) = (Rc::clone(&self.engine), Rc::clone(&self.tag));
                crate::windows::xaml::when_reached(move || {
                    *engine.borrow_mut() = crate::windows::xaml::WebView::tagged(&tag);
                });
                let given = self.inert(&core).map_err(|error| refused(&error)).and_then(
                    |(held, listened)| {
                        self.core = Some(core);
                        self.held = Some(held);
                        self.listened = listened;
                        self.give()
                    },
                );
                if let Err(why) = given {
                    self.stop(why, told.as_ref());
                }
            }
            Event::Core(Err(why)) => {
                self.ask.set(Ask::Taken { given: false });
                let code = match &why {
                    Unshown::NoEngine(code) => *code,
                    Unshown::Refused(code) => Some(*code),
                    _ => None,
                };
                hosting(self.number, HostingStep::Refused { code });
                self.stop(why, told.as_ref());
            }
            Event::Reported(Report::Gone) => {}
            Event::Reported(report) => {
                Self::wait(&self.reported, context);
                self.reported(report, told.as_ref());
            }
            Event::Asked => self.asked(),
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        if self.cannot.is_some() {
            // A document that cannot be held inert is not shown at all.
            return Border::new().into();
        }
        let (control, told, number) = (self.control.clone(), context.sender(), self.number);
        let ask = Rc::clone(&self.ask);
        // The reactor runs this once the control stands in the window, and again for each attempt.
        context.use_effect(
            "pamba-windows: a document's engine",
            self.attempt,
            move || {
                let answered = told.clone();
                ask.set(Ask::Waiting);
                ready_the_engine();
                hosting(
                    number,
                    HostingStep::Asked {
                        folder: LAUNCH
                            .get()
                            .and_then(Option::as_ref)
                            .map(|launch| launch.folder().to_path_buf()),
                        window: crate::windows::beside::window()
                            .map_or(0, |window| window as usize),
                    },
                );
                let waiting = Rc::clone(&ask);
                let asked = control.request_core_web_view2(move |core| {
                    let core = match core {
                        Ok(core) => core
                            .cast::<CoreWebView2>()
                            .map_err(|error| Unshown::Refused(error.code().0)),
                        Err(error) => Err(unstarted(error)),
                    };
                    let given = core.is_ok();
                    if waiting.get() == Ask::Left {
                        hosting(number, HostingStep::Late { given });
                        return;
                    }
                    waiting.set(Ask::Answered { given });
                    let _ = answered.send(Event::Core(core));
                });
                if !asked {
                    ask.set(Ask::Answered { given: false });
                    let _ = told.send(Event::Core(Err(Unshown::NoEngine(None))));
                }
                None
            },
        );
        let control = WebView2::new()
            .element_ref(&self.control)
            .automation_id(&*self.tag);
        match &input.name {
            Some(name) => control.automation_name(name).into(),
            None => control.into(),
        }
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        // The engine's events are let go before anyone is answered.
        self.listened.clear();
        let mut owed = self.prints.gone();
        if self.release() {
            // Asked under the name and not yet taken: never started.
            owed.extend(
                self.slot
                    .asked
                    .borrow_mut()
                    .drain(..)
                    .map(|print| (print.done, Unprinted::NoDocument)),
            );
        }
        for (done, unprinted) in owed {
            done(Err(unprinted));
        }
        // The task that waits for the engine's next report is let go.
        let _ = self.reports.send(Report::Gone);
        let ask = self.ask.replace(Ask::Left);
        let engine = self.engine.borrow_mut().take();
        if let Some(engine) = &engine {
            engine.close();
        }
        if let Some(step) = closing(ask, engine.is_some()) {
            hosting(self.number, step);
        }
    }
}

#[cfg(test)]
mod tests {
    use windows_reactor::IntegrationError;

    use super::bindings::CoreWebView2PrintStatus;
    use super::{Ask, E_FAIL, HostingStep, Unprinted, Unshown, closing, outcome, unstarted};

    #[test]
    fn a_view_that_asked_for_its_engine_ends_its_hosting_with_one_step() {
        let asks = [
            Ask::Unasked,
            Ask::Waiting,
            Ask::Answered { given: false },
            Ask::Answered { given: true },
            Ask::Taken { given: false },
            Ask::Taken { given: true },
        ];
        assert_eq!(
            asks.map(|ask| closing(ask, false)),
            [
                None,
                Some(HostingStep::Dropped),
                Some(HostingStep::Dropped),
                Some(HostingStep::Unclosed),
                None,
                Some(HostingStep::Unclosed),
            ]
        );
        for ask in asks {
            assert_eq!(closing(ask, true), Some(HostingStep::Closed), "{ask:?}");
        }
    }

    #[test]
    fn a_print_is_answered_by_the_status_the_engine_gives() {
        assert_eq!(outcome(Ok(CoreWebView2PrintStatus::Succeeded)), Ok(()));
        assert_eq!(
            outcome(Ok(CoreWebView2PrintStatus::PrinterUnavailable)),
            Err(Unprinted::NoPrinter)
        );
        assert_eq!(
            outcome(Ok(CoreWebView2PrintStatus::OtherError)),
            Err(Unprinted::Failed)
        );
    }

    #[test]
    fn a_print_the_engine_calls_invalid_asked_for_a_page_past_the_end() {
        assert_eq!(outcome(Err(E_FAIL)), Err(Unprinted::Refused(E_FAIL)));
    }

    #[test]
    fn an_engine_that_did_not_say_why_gives_no_code() {
        assert_eq!(
            unstarted(IntegrationError::Native(0)),
            Unshown::NoEngine(None)
        );
        assert_eq!(
            unstarted(IntegrationError::Unavailable),
            Unshown::NoEngine(None)
        );
    }

    #[test]
    fn an_engine_that_said_why_gives_its_code() {
        let code = 0x8007_0005_u32.cast_signed();
        assert_eq!(
            unstarted(IntegrationError::Native(code)),
            Unshown::NoEngine(Some(code))
        );
    }
}
