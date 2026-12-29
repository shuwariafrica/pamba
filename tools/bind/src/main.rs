//! Writes the bindings Pamba's Windows layer holds for what Microsoft's reactor does not reach.
//!
//! Each set of bindings is written by Microsoft's own generator from metadata held here by its
//! SHA-256, through a filter file beside this crate's manifest that names the members bound, into
//! one file of `crates/pamba-windows/src`, or of the reactor Pamba carries, which is committed. Whoever moves what a set's metadata
//! comes from, or changes what is called, runs this from anywhere in the workspace with the set's
//! name and the path of each of its metadata files:
//!
//! ```text
//! cargo run -p bind -- xaml <dir>/Microsoft.UI.Xaml.winmd <dir>/Microsoft.UI.winmd <dir>/Microsoft.Foundation.winmd <dir>/Microsoft.UI.Text.winmd <dir>/Microsoft.Web.WebView2.Core.winmd
//! cargo run -p bind -- document <path of Microsoft.Web.WebView2.Core.winmd>
//! cargo run -p bind -- presses <dir>/Microsoft.UI.Xaml.winmd <dir>/Microsoft.UI.winmd <dir>/Microsoft.Foundation.winmd
//! cargo run -p bind -- printers <path of windows-default 0.101.0>/Windows.winmd
//! cargo run -p bind -- storage <path of windows-default 0.101.0>/Windows.winmd
//! cargo run -p bind -- text <path of windows-default 0.101.0>/Windows.winmd
//! cargo run -p bind -- known <path of windows-default 0.101.0>/Windows.winmd
//! cargo run -p bind -- files <path of windows-default 0.101.0>/Windows.Win32.winmd
//! cargo run -p bind -- taskbar <path of windows-default 0.101.0>/Windows.Win32.winmd
//! cargo run -p bind -- audio <path of windows-default 0.101.0>/Windows.Win32.winmd
//! cargo run -p bind -- flow <dir>/Microsoft.UI.Xaml.winmd <dir>/Microsoft.UI.winmd <dir>/Microsoft.Foundation.winmd
//! cargo run -p bind -- items <dir>/Microsoft.UI.Xaml.winmd <dir>/Microsoft.UI.winmd <dir>/Microsoft.Foundation.winmd
//! cargo run -p bind -- received <path of windows-default 0.101.0>/Windows.Win32.winmd
//! cargo run -p bind -- sizes <path of windows-default 0.101.0>/Windows.Win32.winmd
//! cargo run -p bind -- words <path of windows-default 0.101.0>/Windows.Win32.winmd
//! cargo run -p bind -- accessibility <path of windows-default 0.101.0>/Windows.Win32.winmd
//! cargo run -p bind -- table <dir>/Microsoft.UI.Xaml.winmd <dir>/Microsoft.UI.winmd <dir>/Microsoft.Foundation.winmd
//! cargo run -p bind -- drawn <dir>/Microsoft.UI.Xaml.winmd <dir>/Microsoft.UI.winmd <dir>/Microsoft.Foundation.winmd
//! cargo run -p bind -- composed <dir>/Microsoft.UI.Xaml.winmd <dir>/Microsoft.UI.winmd <dir>/Microsoft.Foundation.winmd <dir>/Microsoft.Graphics.winmd
//! ```
//!
//! The sets:
//!
//! - `xaml`: a few members of XAML itself, for what arrives in answer to be brought into view and
//!   said. Its metadata is `crates/tools/reactor-metadata/winmd/` of Microsoft's repository at the
//!   commit of `windows-reactor` that `Cargo.lock` names, which is the metadata the reactor's own
//!   bindings are written from. Cargo's checkout of that commit holds it. The set moves with the
//!   lock: a move of the reactor's commit changes these digests, and this set is written again.
//! - `document`: the web view's core, for a document shown inert and printed. Its metadata is
//!   `lib/Microsoft.Web.WebView2.Core.winmd` in the NuGet package `Microsoft.Web.WebView2` at the
//!   version `pamba-windows-build` stages, and the set moves with that package.
//! - `presses`: the window's dispatcher queue, for the `presses` example to keep the window's
//!   thread busy. Its metadata is the `xaml` set's, and it moves with it.
//! - `printers`: Windows' devices, for what lies behind each printer, and its launcher, for a page
//!   of its settings. Its metadata is `Windows.winmd` of `windows-default`, which the generator
//!   takes as its own, at the version `Cargo.lock` names; the set moves with it.
//! - `text`: Windows' own setting of how large its text is, for a program that reckons a width or a height by its
//!   letters to reckon it at the size she reads them in. Its metadata is the `printers` set's, and it moves with it.
//! - `known`: Windows' notifications, for one shown under a program's own identity and taken back. Its metadata
//!   is the `printers` set's, and it moves with it.
//! - `storage`: Windows' storage, for the reactor's drop to read a dropped file that has no path
//!   of its own. Its metadata is the `printers` set's, and it moves with it; it is
//!   written into `crates/pamba-windows-reactor/src`.
//! - `files`: Windows' common item dialogs, for a file she chooses to save to or to open. Its
//!   metadata is `Windows.Win32.winmd` of the same `windows-default`, and the set moves with it.
//! - `taskbar`: Windows' taskbar button's mark and flash, its type for the mark's figures and the
//!   window's messages heard beside the reactor, for what waits for her while the window is
//!   behind. Its metadata is the `files` set's, and it moves with it.
//! - `audio`: Windows' audio engine, for a voice note's sound played. Its metadata is the `files`
//!   set's, and it moves with it.
//! - `flow`: XAML's panel, composed by a Rust type whose measure and arrange lay a flow's parts.
//!   Its metadata is the `xaml` set's, and it moves with it. The generator composes a class only
//!   in bindings that take their types from `windows-core`, so this set is written without the
//!   generator's `full`, which it refuses beside `compose`.
//! - `items`: a list's item containers as each is given an item and given back for reuse, for
//!   what belongs to an item to be set on the container that shows it, and a menu asked for on an
//!   item, for one asked for by key to open at the item's start. Its metadata is the `xaml` set's,
//!   and it moves with it; it is written into `crates/pamba-windows-reactor/src`.
//! - `received`: Windows' attachment services and the security of a folder, for a file sent from
//!   outside written where her account alone reads it and opened. Its metadata is the `files`
//!   set's, and it moves with it.
//! - `sizes`: Windows' words for a size in bytes, as File Explorer shows them. Its metadata is
//!   the `files` set's, and it moves with it.
//! - `accessibility`: UI Automation's client, for `tools/accessibility` to read a window as a screen reader does. Its
//!   metadata is the `files` set's, and it moves with it.
//! - `words`: Windows' comparison of two words as her language orders them, for a table's rows
//!   ordered by a column of words. Its metadata is the `files` set's, and it moves with it.
//! - `drawn`: shapes and their brushes, an element turned, scaled and stood in depth, movement between two
//!   drawings, and a pointer followed, for what a program draws itself. Its metadata is the `xaml` set's, and it
//!   moves with it.
//! - `composed`: Windows' composition, for what stands in depth and what moves: visuals of the layer's own on
//!   an element, a shadow that is cast, springs, expressions and key frames the compositor runs by itself, a
//!   hand the compositor follows, and solids drawn by its scene renderer. Its metadata is the `xaml` set's
//!   with `Microsoft.Graphics.winmd` from the same folder, and it moves with it.
//! - `table`: a table Windows reads as one, an element of Pamba's own whose peer gives the grid
//!   and table patterns, each composed over XAML's own class and implemented here. Its metadata
//!   is the `xaml` set's, and it moves with it.
//!
//! A file whose SHA-256 is not the one held is refused, so a set is written from the metadata
//! that was read and from no other.
//!
//! The generator writes the signature of a delegate that takes no type parameter as its
//! interface's own (`crates/libs/bindgen/src/types/delegate.rs:66` in Microsoft's repository at
//! `63a5e3d9`), where the Windows Runtime, and the generator's own `runtime_signature` at
//! `:188-191`, give `delegate(` before it and `)` after. XAML then refuses such a delegate boxed
//! for `UIElement::AddHandler`. So after the generator has written a set, this tool gives each
//! such delegate a delegate's signature, built from the same builders, and says which it
//! corrected. It refuses a set where a delegate's signature is neither form, and where the
//! generator writes a delegate's form itself, which is the sign that Microsoft has mended the
//! generator and this correction is to be removed. It then writes, on the web view core's class,
//! the filter for requests of every kind of source, which the generator leaves without a method
//! (the `overload` module says why and when that correction goes). The committed set is replaced
//! only once it is corrected.
//!
//! Exits 0 once the set is written; 1 where a file cannot be read or is not the one held, where
//! the module the set is written into is not on this line of the tree, or where the written set is
//! refused; and 2 on a refused invocation. The generator panics on a filter or metadata it cannot
//! take, which fails the run.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

use sha2::{Digest as _, Sha256};

mod correct;
mod overload;

const REFUSED_INVOCATION: u8 = 2;

/// One set of bindings.
struct Set {
    /// The name it is asked for by.
    name: &'static str,
    /// Each metadata file it is written from, by its file name, with the SHA-256 held for it.
    metadata: &'static [(&'static str, &'static str)],
    /// The filter file beside this crate's manifest.
    filter: &'static str,
    /// The file written, from the workspace's root.
    output: &'static str,
    /// The interfaces the set's Rust types implement for Windows to call.
    implement: &'static [&'static str],
    /// The composable classes the set's Rust types derive from.
    compose: &'static [&'static str],
}

const SETS: &[Set] = &[
    Set {
        name: "xaml",
        // Microsoft's repository at 63a5e3d9b9afbd57c382d0a4f5a367f134e9dc25, the lock's commit.
        metadata: &[
            (
                "Microsoft.UI.Xaml.winmd",
                "a1ad041e172cfd82492964200d1361dd0652b17ba0a81209cab6f9953f958145",
            ),
            (
                "Microsoft.UI.winmd",
                "f70326853a3244cbdc647e690e538d1769752136df8548dacb2e0f8c804327b1",
            ),
            (
                "Microsoft.Foundation.winmd",
                "df2b61da1aa3b078e5c3c5ead57f08a6bcd941e16a8a5a19dbf7e89c715211d8",
            ),
            (
                "Microsoft.UI.Text.winmd",
                "2e9d476901d20502eea82c84dc68c34a370aa7c962bb8b79651343009742b47b",
            ),
            // The web view's core, which the web view control's own interface names.
            (
                "Microsoft.Web.WebView2.Core.winmd",
                "f78ad0cc0b72fd111d680cc0bce215d6bd2a332c9f37a5f9b3726289d92241d6",
            ),
        ],
        filter: "xaml.txt",
        output: "crates/pamba-windows/src/windows/xaml/bindings.rs",
        implement: &[],
        compose: &[],
    },
    Set {
        name: "document",
        // `Microsoft.Web.WebView2` 1.0.4078.44, the package `pamba-windows-build` holds to its
        // own digest.
        metadata: &[(
            "Microsoft.Web.WebView2.Core.winmd",
            "f78ad0cc0b72fd111d680cc0bce215d6bd2a332c9f37a5f9b3726289d92241d6",
        )],
        filter: "document.txt",
        output: "crates/pamba-windows/src/windows/document/bindings.rs",
        implement: &[],
        compose: &[],
    },
    Set {
        name: "printers",
        // `Windows.winmd` of `windows-default` 0.101.0, the metadata `windows-bindgen` 0.101.0 holds
        // as its own and the lock holds to its checksum.
        metadata: &[(
            "Windows.winmd",
            "acca774164ef51fc894503644e1ae1305d106ba1705c6a41cf11b3639efdab92",
        )],
        filter: "printers.txt",
        output: "crates/pamba-windows/src/windows/printers/bindings.rs",
        implement: &[],
        compose: &[],
    },
    Set {
        name: "text",
        // `Windows.winmd` of `windows-default` 0.101.0, as for `printers`.
        metadata: &[(
            "Windows.winmd",
            "acca774164ef51fc894503644e1ae1305d106ba1705c6a41cf11b3639efdab92",
        )],
        filter: "text.txt",
        output: "crates/pamba-windows/src/windows/text/bindings.rs",
        implement: &[],
        compose: &[],
    },
    Set {
        name: "known",
        // `Windows.winmd` of `windows-default` 0.101.0, as for `printers`.
        metadata: &[(
            "Windows.winmd",
            "acca774164ef51fc894503644e1ae1305d106ba1705c6a41cf11b3639efdab92",
        )],
        filter: "known.txt",
        output: "crates/pamba-windows/src/windows/known/bindings.rs",
        implement: &[],
        compose: &[],
    },
    Set {
        name: "storage",
        // `Windows.winmd` of `windows-default` 0.101.0, as for `printers`.
        metadata: &[(
            "Windows.winmd",
            "acca774164ef51fc894503644e1ae1305d106ba1705c6a41cf11b3639efdab92",
        )],
        filter: "storage.txt",
        output: "crates/pamba-windows-reactor/src/native/storage.rs",
        implement: &[],
        compose: &[],
    },
    Set {
        name: "items",
        // Microsoft's repository at 63a5e3d9b9afbd57c382d0a4f5a367f134e9dc25, as for `xaml`.
        metadata: &[
            (
                "Microsoft.UI.Xaml.winmd",
                "a1ad041e172cfd82492964200d1361dd0652b17ba0a81209cab6f9953f958145",
            ),
            (
                "Microsoft.UI.winmd",
                "f70326853a3244cbdc647e690e538d1769752136df8548dacb2e0f8c804327b1",
            ),
            (
                "Microsoft.Foundation.winmd",
                "df2b61da1aa3b078e5c3c5ead57f08a6bcd941e16a8a5a19dbf7e89c715211d8",
            ),
        ],
        filter: "items.txt",
        output: "crates/pamba-windows-reactor/src/native/items.rs",
        implement: &[],
        compose: &[],
    },
    Set {
        name: "files",
        // `Windows.Win32.winmd` of `windows-default` 0.101.0, the metadata `windows-bindgen`
        // 0.101.0 holds as its own and the lock holds to its checksum.
        metadata: &[(
            "Windows.Win32.winmd",
            "5aa6e36ff055c0ed91905ffbcecb82105247de95c1208ce8031a0a9cbee11782",
        )],
        filter: "files.txt",
        output: "crates/pamba-windows/src/windows/files/bindings.rs",
        implement: &[],
        compose: &[],
    },
    Set {
        name: "taskbar",
        // `Windows.Win32.winmd` of `windows-default` 0.101.0, as for `files`.
        metadata: &[(
            "Windows.Win32.winmd",
            "5aa6e36ff055c0ed91905ffbcecb82105247de95c1208ce8031a0a9cbee11782",
        )],
        filter: "taskbar.txt",
        output: "crates/pamba-windows/src/windows/taskbar/bindings.rs",
        implement: &[],
        compose: &[],
    },
    Set {
        name: "audio",
        // `Windows.Win32.winmd` of `windows-default` 0.101.0, as for `files`.
        metadata: &[(
            "Windows.Win32.winmd",
            "5aa6e36ff055c0ed91905ffbcecb82105247de95c1208ce8031a0a9cbee11782",
        )],
        filter: "audio.txt",
        output: "crates/pamba-windows/src/windows/audio/bindings.rs",
        implement: &[],
        compose: &[],
    },
    Set {
        name: "lit",
        // The `files` set's metadata.
        metadata: &[(
            "Windows.Win32.winmd",
            "5aa6e36ff055c0ed91905ffbcecb82105247de95c1208ce8031a0a9cbee11782",
        )],
        filter: "lit.txt",
        output: "crates/pamba-windows/src/windows/lit/bindings.rs",
        implement: &[],
        compose: &[],
    },
    Set {
        name: "received",
        // The `files` set's metadata.
        metadata: &[(
            "Windows.Win32.winmd",
            "5aa6e36ff055c0ed91905ffbcecb82105247de95c1208ce8031a0a9cbee11782",
        )],
        filter: "received.txt",
        output: "crates/pamba-windows/src/windows/received/bindings.rs",
        implement: &[],
        compose: &[],
    },
    Set {
        name: "sizes",
        // The `files` set's metadata.
        metadata: &[(
            "Windows.Win32.winmd",
            "5aa6e36ff055c0ed91905ffbcecb82105247de95c1208ce8031a0a9cbee11782",
        )],
        filter: "sizes.txt",
        output: "crates/pamba-windows/src/windows/sizes/bindings.rs",
        implement: &[],
        compose: &[],
    },
    Set {
        name: "accessibility",
        // The `files` set's metadata.
        metadata: &[(
            "Windows.Win32.winmd",
            "5aa6e36ff055c0ed91905ffbcecb82105247de95c1208ce8031a0a9cbee11782",
        )],
        filter: "accessibility.txt",
        output: "tools/accessibility/src/read/bindings.rs",
        implement: &[],
        compose: &[],
    },
    Set {
        name: "words",
        // The `files` set's metadata.
        metadata: &[(
            "Windows.Win32.winmd",
            "5aa6e36ff055c0ed91905ffbcecb82105247de95c1208ce8031a0a9cbee11782",
        )],
        filter: "words.txt",
        output: "crates/pamba-windows/src/windows/words/bindings.rs",
        implement: &[],
        compose: &[],
    },
    Set {
        name: "presses",
        // The `xaml` set's metadata.
        metadata: &[
            (
                "Microsoft.UI.Xaml.winmd",
                "a1ad041e172cfd82492964200d1361dd0652b17ba0a81209cab6f9953f958145",
            ),
            (
                "Microsoft.UI.winmd",
                "f70326853a3244cbdc647e690e538d1769752136df8548dacb2e0f8c804327b1",
            ),
            (
                "Microsoft.Foundation.winmd",
                "df2b61da1aa3b078e5c3c5ead57f08a6bcd941e16a8a5a19dbf7e89c715211d8",
            ),
        ],
        filter: "presses.txt",
        output: "examples/presses/src/bindings.rs",
        implement: &[],
        compose: &[],
    },
    Set {
        name: "flow",
        // Microsoft's repository at 63a5e3d9b9afbd57c382d0a4f5a367f134e9dc25, the lock's commit.
        metadata: &[
            (
                "Microsoft.UI.Xaml.winmd",
                "a1ad041e172cfd82492964200d1361dd0652b17ba0a81209cab6f9953f958145",
            ),
            (
                "Microsoft.UI.winmd",
                "f70326853a3244cbdc647e690e538d1769752136df8548dacb2e0f8c804327b1",
            ),
            (
                "Microsoft.Foundation.winmd",
                "df2b61da1aa3b078e5c3c5ead57f08a6bcd941e16a8a5a19dbf7e89c715211d8",
            ),
        ],
        filter: "flow.txt",
        output: "crates/pamba-windows/src/windows/xaml/flow/bindings.rs",
        implement: &["Microsoft.UI.Xaml.IFrameworkElementOverrides"],
        compose: &["Microsoft.UI.Xaml.Controls.Panel"],
    },
    Set {
        name: "drawn",
        // The `xaml` set's metadata.
        metadata: &[
            (
                "Microsoft.UI.Xaml.winmd",
                "a1ad041e172cfd82492964200d1361dd0652b17ba0a81209cab6f9953f958145",
            ),
            (
                "Microsoft.UI.winmd",
                "f70326853a3244cbdc647e690e538d1769752136df8548dacb2e0f8c804327b1",
            ),
            (
                "Microsoft.Foundation.winmd",
                "df2b61da1aa3b078e5c3c5ead57f08a6bcd941e16a8a5a19dbf7e89c715211d8",
            ),
        ],
        filter: "drawn.txt",
        output: "crates/pamba-windows/src/windows/drawn/bindings.rs",
        implement: &[],
        compose: &[],
    },
    Set {
        name: "composed",
        // The `xaml` set's metadata.
        metadata: &[
            (
                "Microsoft.UI.Xaml.winmd",
                "a1ad041e172cfd82492964200d1361dd0652b17ba0a81209cab6f9953f958145",
            ),
            (
                "Microsoft.UI.winmd",
                "f70326853a3244cbdc647e690e538d1769752136df8548dacb2e0f8c804327b1",
            ),
            (
                "Microsoft.Foundation.winmd",
                "df2b61da1aa3b078e5c3c5ead57f08a6bcd941e16a8a5a19dbf7e89c715211d8",
            ),
            (
                "Microsoft.Graphics.winmd",
                "1c03e7417160d5cced840295da2b9b47e80079aee5ccdfd8f04d85665d36bf3f",
            ),
        ],
        filter: "composed.txt",
        output: "crates/pamba-windows/src/windows/composed/bindings.rs",
        implement: &["Microsoft.UI.Composition.Interactions.IInteractionTrackerOwner"],
        compose: &[],
    },
    Set {
        name: "table",
        // The `xaml` set's metadata.
        metadata: &[
            (
                "Microsoft.UI.Xaml.winmd",
                "a1ad041e172cfd82492964200d1361dd0652b17ba0a81209cab6f9953f958145",
            ),
            (
                "Microsoft.UI.winmd",
                "f70326853a3244cbdc647e690e538d1769752136df8548dacb2e0f8c804327b1",
            ),
            (
                "Microsoft.Foundation.winmd",
                "df2b61da1aa3b078e5c3c5ead57f08a6bcd941e16a8a5a19dbf7e89c715211d8",
            ),
        ],
        filter: "table.txt",
        output: "crates/pamba-windows/src/windows/xaml/table/bindings.rs",
        implement: &[
            "Microsoft.UI.Xaml.IUIElementOverrides",
            "Microsoft.UI.Xaml.Automation.Peers.IAutomationPeerOverrides",
            "Microsoft.UI.Xaml.Automation.Provider.IGridProvider",
            "Microsoft.UI.Xaml.Automation.Provider.ITableProvider",
            "Microsoft.UI.Xaml.Automation.Provider.IGridItemProvider",
            "Microsoft.UI.Xaml.Automation.Provider.ITableItemProvider",
            "Microsoft.UI.Xaml.Automation.Provider.IRangeValueProvider",
        ],
        compose: &[
            "Microsoft.UI.Xaml.Controls.Grid",
            "Microsoft.UI.Xaml.Automation.Peers.FrameworkElementAutomationPeer",
            "Microsoft.UI.Xaml.Controls.ListView",
            "Microsoft.UI.Xaml.Automation.Peers.ListViewAutomationPeer",
        ],
    },
];

fn usage() -> ExitCode {
    eprintln!("usage: bind <set> <path of each of its metadata files>");
    for set in SETS {
        let files: Vec<&str> = set.metadata.iter().map(|(file, _)| *file).collect();
        eprintln!("  bind {} {}", set.name, files.join(" "));
    }
    ExitCode::from(REFUSED_INVOCATION)
}

fn main() -> ExitCode {
    let mut arguments = env::args_os().skip(1);
    let Some(named) = arguments.next() else {
        return usage();
    };
    let Some(set) = SETS.iter().find(|set| named == set.name) else {
        eprintln!("no set is named `{}`", named.display());
        return usage();
    };
    let given: Vec<PathBuf> = arguments.map(PathBuf::from).collect();
    if given.len() != set.metadata.len() {
        return usage();
    }
    let mut inputs = Vec::with_capacity(given.len());
    for (file, held) in set.metadata {
        let Some(path) = given
            .iter()
            .find(|path| path.file_name().is_some_and(|name| name == *file))
        else {
            eprintln!(
                "the set `{}` is written from `{file}`, which was not given",
                set.name
            );
            return usage();
        };
        if let Err(refused) = held_file(path, held) {
            eprintln!("{refused}");
            return ExitCode::FAILURE;
        }
        inputs.push(path);
    }
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let output = here.join("../..").join(set.output);
    if !output.parent().is_some_and(Path::is_dir) {
        eprintln!(
            "`{}` is not on this line of the tree, so the set `{}` is not written here",
            set.output, set.name
        );
        return ExitCode::FAILURE;
    }
    // Written beside the set, so that a set refused leaves the committed one as it was.
    let written = output.with_extension("rs.written");
    let mut builder = windows_bindgen::builder();
    builder
        .inputs(&inputs)
        .input_default()
        .output(&written)
        .filter_file(here.join(set.filter))
        .implements(set.implement)
        .composes(set.compose);
    // The generator composes a class only in bindings that name `windows-core` for its types.
    if set.compose.is_empty() {
        builder.full();
    }
    builder.write();
    let outcome = fs::read_to_string(&written)
        .map_err(|error| format!("`{}` could not be read: {error}", written.display()))
        .and_then(|text| correct::corrected(&text).map_err(|refused| refused.to_string()))
        .and_then(|(text, names)| {
            overload::written(&text)
                .map(|(text, wrote)| (text, names, wrote))
                .map_err(|refused| refused.to_string())
        })
        .and_then(|(text, names, wrote)| {
            fs::write(&written, text)
                .and_then(|()| fs::rename(&written, &output))
                .map(|()| (names, wrote))
                .map_err(|error| format!("`{}` could not be written: {error}", output.display()))
        });
    match outcome {
        Ok((delegates, wrote)) => {
            println!("wrote {}", output.display());
            for name in delegates {
                println!("  gave the delegate `{name}` a delegate's signature");
            }
            if wrote {
                println!(
                    "  wrote `CoreWebView2::{}`, which the generator does not bind",
                    overload::NAME
                );
            }
            ExitCode::SUCCESS
        }
        Err(refused) => {
            // Where it is not there, nothing was written to take away.
            let _ = fs::remove_file(&written);
            eprintln!("the set `{}` is not written: {refused}", set.name);
            ExitCode::FAILURE
        }
    }
}

/// Refuses `path` where it cannot be read or its SHA-256 is not `held`.
fn held_file(path: &Path, held: &str) -> Result<(), String> {
    let bytes = fs::read(path)
        .map_err(|error| format!("`{}` could not be read: {error}", path.display()))?;
    let found = hex(&Sha256::digest(&bytes));
    if found == held {
        return Ok(());
    }
    Err(format!(
        "`{}` is not the metadata these bindings are written from: its SHA-256 is {found}, and \
         the one held is {held}. Metadata of another version is taken by a change to this tool \
         that holds its digest.",
        path.display()
    ))
}

/// `bytes` in lower-case hexadecimal.
fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut text, byte| {
            // Writing to a `String` cannot fail.
            let _ = write!(text, "{byte:02x}");
            text
        })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{SETS, correct};

    #[test]
    fn no_committed_set_holds_a_delegate_with_its_interfaces_signature() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut read = 0;
        for set in SETS {
            let output = root.join(set.output);
            // A set whose module is not on this line of the tree is not committed here.
            if !output.parent().is_some_and(Path::is_dir) {
                continue;
            }
            let text = fs::read_to_string(&output).unwrap();
            assert_eq!(
                correct::faulty(&text),
                Vec::<String>::new(),
                "the set `{}` holds delegates with their interface's signature",
                set.name
            );
            read += 1;
        }
        assert!(read > 0, "no committed set was read");
    }
}
