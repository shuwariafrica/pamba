#![doc = include_str!("../README.md")]
// Its bindings and its dependencies are Windows' alone; elsewhere the crate is empty.
#![cfg(windows)]

// Pamba's addition: the elements made, and the access key each declaration chose.
mod access_keys;
mod application;
mod component;
mod declaration;
mod flow;
mod generated;
// Pamba's addition: the elements made, by the automation identifier each declaration gives.
mod identified;
mod ir;
mod landmark;
mod lists;
// Pamba's addition: controls a person reaches that have no name a screen reader can say.
mod nameless;
mod native;
// Pamba's addition: element kinds and settings a layer above gives the engine.
mod open;
mod reconcile;
mod reference;
mod unable;
// Pamba's addition: values outside their range, and values WinUI refuses.
mod refused;
mod sealed {
    pub trait PayloadCallback<T> {}
    pub trait Sealed {}
    pub trait UnitCallback {}
}
mod window;

use std::any::*;
use std::cell::*;
use std::collections::*;
use std::fmt;
use std::marker::PhantomData;
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::rc::{Weak, *};
use std::sync::atomic::*;
use std::sync::{Weak as SyncWeak, *};
use std::time::*;

pub use access_keys::{
    DeclaredAccessKey, NamedTwice, access_keys_named_twice, declared_access_key,
};
pub use application::*;
pub(crate) use sealed::Sealed;

pub use component::*;
pub use declaration::*;
pub use flow::compose_flow_with;
use generated::*;
pub use identified::identified;
use ir::*;
pub use landmark::compose_landmark_with;
pub use lists::compose_lists_with;
pub use nameless::*;
use native::*;
pub use native::{
    App, ScreenPoint, WindowTitleBarHeight, before_answers, merge_resources, report_text, take_now,
};
pub(crate) use open::DeclaredSetting;
pub use open::{ElementKind, Setting, SettingExt, goes_within, going};
use reconcile::*;
pub use reference::*;
pub use refused::*;
pub use unable::*;
pub use window::*;
pub use windows_time::{DateTime, TimeSpan};

#[cfg(test)]
mod tests;
