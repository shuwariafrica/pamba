//! What the platform says of a file's signature, and whether it would load the file at all.
//!
//! [`read`] gives Windows' answer over a file and everything its provider read on the way, whatever
//! the answer, so that a program's own rule over the signer can be written over the readings:
//! Pamba judges nothing. [`map_as_image`] asks Windows' code integrity whether it would load a file,
//! before any of it runs.

use std::path::Path;

use crate::Refused;

#[cfg(windows)]
mod windows;

/// Windows' answer over a file's signature, and what its provider read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    /// Windows' answer: 0 where it trusts the signature, else its `HRESULT`.
    pub answer: i32,
    /// Windows' words for the answer.
    pub words: String,
    /// The provider's error at each of its steps.
    pub steps: Steps,
    /// The first signer, where the provider read one.
    pub signer: Option<Signer>,
}

/// The provider's error at each step, absent where it reported none for that step: the object
/// step read the file and checked its digest, the signature step verified the signature over it,
/// and the certificate step judged the signer's certificate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Steps {
    /// The object step's error.
    pub object: Option<u32>,
    /// The signature step's error.
    pub signature: Option<u32>,
    /// The certificate step's error.
    pub certificate: Option<u32>,
}

/// The file's first signer, as the provider read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signer {
    /// The signer's own error.
    pub error: u32,
    /// Each countersigner's own error, a timestamp's among them.
    pub countersigners: Vec<u32>,
    /// The signer's certificate's simple name.
    pub name: String,
    /// The signer's key: the certificate's DER `SubjectPublicKeyInfo`, where it was read.
    pub key: Option<Key>,
}

/// A signer's key, as its certificate holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    /// The DER `SubjectPublicKeyInfo`.
    pub der: Vec<u8>,
    /// Its SHA-256.
    pub sha256: [u8; 32],
}

/// Windows' answer over `file`'s signature, with no revocation check and nothing fetched from the
/// network, and what its provider read whatever it answered.
///
/// # Errors
///
/// [`Refused::Unbuilt`] off Windows; [`Refused::Platform`] where the path cannot be handed to
/// Windows, holding a nul.
pub fn read(file: &Path) -> Result<Signature, Refused> {
    #[cfg(windows)]
    {
        windows::read(file)
    }
    #[cfg(not(windows))]
    {
        let _ = file;
        Err(Refused::Unbuilt)
    }
}

/// Maps `file` as an image, its references unresolved, and lets it go: Windows' code integrity
/// judges the map as it judges a load, and nothing of the file runs.
///
/// # Errors
///
/// [`Refused::Platform`] with Windows' code and words where it would not map the file, refused by
/// policy or not an image; [`Refused::Unbuilt`] off Windows.
pub fn map_as_image(file: &Path) -> Result<(), Refused> {
    #[cfg(windows)]
    {
        windows::map_as_image(file)
    }
    #[cfg(not(windows))]
    {
        let _ = file;
        Err(Refused::Unbuilt)
    }
}
