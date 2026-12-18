//! A file's signature and its load, as Windows judges them.
//!
//! Each declaration below cites the line of Microsoft's `windows-sys` it was read from: at the
//! commit of `windows-rs` that `Cargo.lock` names, `crates/libs/sys/src/Windows/Win32/`.

#![allow(
    unsafe_code,
    reason = "Windows judges signatures and loads through its C interface alone, and nothing safe beneath this crate offers them"
)]

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt as _;
use std::path::Path;
use std::ptr::{null, null_mut};

use super::{Key, Signature, Signer, Steps};
use crate::Refused;
use crate::found::Library;
use crate::refused::windows::{hresult, last, refused, words};

type Handle = *mut c_void;

/// `{00AAC56B-CD44-11D0-8CC2-00C04FC295EE}`; `windows-sys` holds no constant for it, `windows`
/// 0.62.2 does (`Win32/Security/WinTrust/mod.rs:771`).
const GENERIC_VERIFY_V2: Guid = Guid {
    data1: 0x00aa_c56b,
    data2: 0xcd44,
    data3: 0x11d0,
    data4: [0x8c, 0xc2, 0x00, 0xc0, 0x4f, 0xc2, 0x95, 0xee],
};
/// `wintrust/mod.rs:893`.
const UI_NONE: u32 = 2;
/// `wintrust/mod.rs:880`.
const REVOKE_NONE: u32 = 0;
/// `wintrust/mod.rs:866`.
const CHOICE_FILE: u32 = 1;
/// `wintrust/mod.rs:887`.
const STATE_VERIFY: u32 = 1;
/// `wintrust/mod.rs:885`.
const STATE_CLOSE: u32 = 2;
/// `wintrust/mod.rs:861`: nothing is fetched from the network.
const CACHE_ONLY: u32 = 4096;
/// `wintrust/mod.rs:603`.
const STEP_OBJECT: u32 = 32;
/// `wintrust/mod.rs:605`.
const STEP_SIGNATURE: u32 = 33;
/// `wintrust/mod.rs:601`.
const STEP_CERTIFICATE: u32 = 34;
/// `wincrypt/mod.rs:6484`.
const X509_ASN: u32 = 1;
/// `wincrypt/mod.rs:6534`: a structure named by its number in place of a string.
const PUBLIC_KEY_INFO: *const u8 = std::ptr::without_provenance(8);
/// `wincrypt/mod.rs:1673`.
const SIMPLE_DISPLAY: u32 = 4;
/// `libloaderapi/mod.rs:69`.
const UNRESOLVED: u32 = 1;
/// `winerror/mod.rs:2721`.
const INVALID_NAME: u32 = 123;
/// `winerror/mod.rs:3581`.
const PROC_NOT_FOUND: u32 = 127;
/// The longest simple name read.
const LONGEST_NAME: usize = 512;

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

/// `wintrust/mod.rs:758`.
#[repr(C)]
struct FileInfo {
    size: u32,
    path: *const u16,
    file: Handle,
    known_subject: *mut Guid,
}

/// `wintrust/mod.rs:666`, its union (`WINTRUST_DATA_0`) given as the one pointer it holds.
#[repr(C)]
struct TrustData {
    size: u32,
    policy_callback: *mut c_void,
    sip_client: *mut c_void,
    ui_choice: u32,
    revocation_checks: u32,
    union_choice: u32,
    file: *mut FileInfo,
    state_action: u32,
    state: Handle,
    url_reference: *mut u16,
    provider_flags: u32,
    ui_context: u32,
    signature_settings: *mut c_void,
}

/// The head of `CRYPT_PROVIDER_DATA` (`wintrust/mod.rs:104`), up to its step errors, which are all
/// that is read of it: the provider's own structure is laid out with these fields first.
#[repr(C)]
struct ProviderHead {
    size: u32,
    trust_data: *mut TrustData,
    opened_file: i32,
    parent: Handle,
    action: *mut Guid,
    provider: usize,
    error: u32,
    security_settings: u32,
    policy_settings: u32,
    functions: *mut c_void,
    step_error_count: u32,
    step_errors: *mut u32,
}

/// `minwindef/mod.rs:11`.
#[repr(C)]
struct FileTime {
    low: u32,
    high: u32,
}

/// The head of `CRYPT_PROVIDER_SGNR` (`wintrust/mod.rs:209`), up to its countersigners.
#[repr(C)]
struct SignerHead {
    size: u32,
    verify_as_of: FileTime,
    chain_count: u32,
    chain: *mut c_void,
    signer_type: u32,
    signer_info: *mut c_void,
    error: u32,
    countersigner_count: u32,
    countersigners: *mut SignerHead,
}

/// The head of `CRYPT_PROVIDER_CERT` (`wintrust/mod.rs:84`), up to its certificate.
#[repr(C)]
struct CertHead {
    size: u32,
    certificate: *const CertContext,
}

/// The head of `CERT_CONTEXT` (`wincrypt/mod.rs:1177`), up to its information.
#[repr(C)]
struct CertContext {
    encoding: u32,
    encoded: *mut u8,
    encoded_size: u32,
    information: *const CertInfo,
}

/// `_CRYPTOAPI_BLOB`, `wincrypt/mod.rs:6632`.
#[repr(C)]
struct Blob {
    size: u32,
    data: *mut u8,
}

/// `wincrypt/mod.rs:3988`.
#[repr(C)]
struct Algorithm {
    identifier: *mut u8,
    parameters: Blob,
}

/// `wincrypt/mod.rs:4030`.
#[repr(C)]
struct BitBlob {
    size: u32,
    data: *mut u8,
    unused_bits: u32,
}

/// `wincrypt/mod.rs:1890`.
#[repr(C)]
struct PublicKeyInfo {
    algorithm: Algorithm,
    key: BitBlob,
}

/// The head of `CERT_INFO` (`wincrypt/mod.rs:1409`), up to its subject's key.
#[repr(C)]
struct CertInfo {
    version: u32,
    serial: Blob,
    signature_algorithm: Algorithm,
    issuer: Blob,
    not_before: FileTime,
    not_after: FileTime,
    subject: Blob,
    key: PublicKeyInfo,
}

/// `wintrust/mod.rs:18`.
type VerifyTrust = unsafe extern "system" fn(Handle, *mut Guid, *mut c_void) -> i32;
/// `wintrust/mod.rs:16`.
type ProviderData = unsafe extern "system" fn(Handle) -> *mut ProviderHead;
/// `wintrust/mod.rs:14`.
type SignerFromChain =
    unsafe extern "system" fn(*mut ProviderHead, u32, i32, u32) -> *mut SignerHead;
/// `wintrust/mod.rs:10`.
type CertFromChain = unsafe extern "system" fn(*mut SignerHead, u32) -> *mut CertHead;
/// `wincrypt/mod.rs:282`.
type EncodeObject = unsafe extern "system" fn(
    u32,
    *const u8,
    *const c_void,
    u32,
    *const c_void,
    *mut c_void,
    *mut u32,
) -> i32;
/// `wincrypt/mod.rs:357`.
type HashCertificate = unsafe extern "system" fn(
    *const u16,
    u32,
    *mut c_void,
    *const u8,
    u32,
    *mut u8,
    *mut u32,
) -> i32;
/// `wincrypt/mod.rs:149`.
type NameString =
    unsafe extern "system" fn(*const CertContext, u32, u32, *const c_void, *mut u16, u32) -> u32;

/// The calls of `wintrust` and `crypt32` a reading makes, found when it is made.
struct Calls {
    verify: VerifyTrust,
    provider_data: ProviderData,
    signer: SignerFromChain,
    certificate: CertFromChain,
    encode: EncodeObject,
    hash: HashCertificate,
    name: NameString,
    // Held while the calls above are used, let go after them.
    _libraries: (Library, Library),
}

/// The function `name` of `library`, given the type its declaration states.
macro_rules! found {
    ($library:expr, $name:literal, $kind:ty) => {
        $library
            .function($name)
            // SAFETY: the function's declaration, cited at its type, states this type.
            .map(|function| unsafe { std::mem::transmute::<unsafe extern "system" fn(), $kind>(function) })
    };
}

impl Calls {
    fn found() -> Result<Self, Refused> {
        let missing = || refused(hresult(PROC_NOT_FOUND));
        let wintrust = Library::system("wintrust.dll").ok_or_else(last)?;
        let crypt32 = Library::system("crypt32.dll").ok_or_else(last)?;
        Ok(Self {
            verify: found!(wintrust, c"WinVerifyTrust", VerifyTrust).ok_or_else(missing)?,
            provider_data: found!(wintrust, c"WTHelperProvDataFromStateData", ProviderData)
                .ok_or_else(missing)?,
            signer: found!(wintrust, c"WTHelperGetProvSignerFromChain", SignerFromChain)
                .ok_or_else(missing)?,
            certificate: found!(wintrust, c"WTHelperGetProvCertFromChain", CertFromChain)
                .ok_or_else(missing)?,
            encode: found!(crypt32, c"CryptEncodeObjectEx", EncodeObject).ok_or_else(missing)?,
            hash: found!(crypt32, c"CryptHashCertificate2", HashCertificate).ok_or_else(missing)?,
            name: found!(crypt32, c"CertGetNameStringW", NameString).ok_or_else(missing)?,
            _libraries: (wintrust, crypt32),
        })
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    /// `libloaderapi/mod.rs:51`.
    fn LoadLibraryExW(name: *const u16, file: Handle, flags: u32) -> *mut c_void;
    /// `libloaderapi/mod.rs:27`.
    fn FreeLibrary(module: *mut c_void) -> i32;
}

/// `path` as Windows takes it, UTF-16 ending in a nul, where it holds none of its own.
fn wide(path: &Path) -> Result<Vec<u16>, Refused> {
    let units: Vec<u16> = path.as_os_str().encode_wide().collect();
    if units.contains(&0) {
        return Err(refused(hresult(INVALID_NAME)));
    }
    Ok(units.into_iter().chain(std::iter::once(0)).collect())
}

fn size<T>() -> u32 {
    // A size that does not fit makes the call refuse its structure, which the reading then shows.
    u32::try_from(size_of::<T>()).unwrap_or(0)
}

pub(super) fn read(file: &Path) -> Result<Signature, Refused> {
    let name = wide(file)?;
    let calls = Calls::found()?;
    let mut info = FileInfo {
        size: size::<FileInfo>(),
        path: name.as_ptr(),
        file: null_mut(),
        known_subject: null_mut(),
    };
    let mut data = TrustData {
        size: size::<TrustData>(),
        policy_callback: null_mut(),
        sip_client: null_mut(),
        ui_choice: UI_NONE,
        revocation_checks: REVOKE_NONE,
        union_choice: CHOICE_FILE,
        file: &raw mut info,
        state_action: STATE_VERIFY,
        state: null_mut(),
        url_reference: null_mut(),
        provider_flags: CACHE_ONLY,
        ui_context: 0,
        signature_settings: null_mut(),
    };
    let mut action = GENERIC_VERIFY_V2;
    // SAFETY: `data`, `info` and `name` outlive both calls; the state the first opens, the second
    // closes.
    let answer = unsafe { (calls.verify)(null_mut(), &raw mut action, (&raw mut data).cast()) };
    // SAFETY: the state is the verify call's, open until the close below.
    let (steps, signer) = unsafe { provided(&calls, data.state) };
    data.state_action = STATE_CLOSE;
    // SAFETY: closes the state the verify call opened, with the same structures.
    let _ = unsafe { (calls.verify)(null_mut(), &raw mut action, (&raw mut data).cast()) };
    Ok(Signature {
        answer,
        words: words(answer),
        steps,
        signer,
    })
}

/// The provider's step errors and its first signer.
///
/// # Safety
///
/// `state` is a verify call's state, open for the call.
unsafe fn provided(calls: &Calls, state: Handle) -> (Steps, Option<Signer>) {
    let none = Steps {
        object: None,
        signature: None,
        certificate: None,
    };
    // SAFETY: the caller keeps the state open.
    let provider = unsafe { (calls.provider_data)(state) };
    // SAFETY: a provider Windows answered is live while its state is open.
    let Some(head) = (unsafe { provider.as_ref() }) else {
        return (none, None);
    };
    let step = |index: u32| -> Option<u32> {
        if head.step_errors.is_null() || index >= head.step_error_count {
            return None;
        }
        // SAFETY: the index is below the count the provider states for its array.
        Some(unsafe { *head.step_errors.add(usize::try_from(index).ok()?) })
    };
    let steps = Steps {
        object: step(STEP_OBJECT),
        signature: step(STEP_SIGNATURE),
        certificate: step(STEP_CERTIFICATE),
    };
    // SAFETY: the provider is live; the first signer, not a countersigner.
    let signer = unsafe { (calls.signer)(provider, 0, 0, 0) };
    // SAFETY: a signer Windows answered is live while its state is open.
    let Some(signer_head) = (unsafe { signer.as_ref() }) else {
        return (steps, None);
    };
    let countersigners = (0..signer_head.countersigner_count)
        .filter_map(|index| {
            let index = usize::try_from(index).ok()?;
            // SAFETY: the index is below the count the signer states for its array.
            unsafe { signer_head.countersigners.add(index).as_ref() }.map(|one| one.error)
        })
        .collect();
    // SAFETY: the signer is live; its leaf certificate.
    let leaf = unsafe { (calls.certificate)(signer, 0) };
    // SAFETY: each pointer Windows answered is checked before it is read, and lives with the state.
    let certificate = unsafe { leaf.as_ref() }.map(|leaf| leaf.certificate);
    let (name, key) = match certificate.filter(|certificate| !certificate.is_null()) {
        // SAFETY: a certificate the provider holds, live with the state.
        Some(certificate) => unsafe {
            (simple_name(calls, certificate), key_of(calls, certificate))
        },
        None => (String::new(), None),
    };
    (
        steps,
        Some(Signer {
            error: signer_head.error,
            countersigners,
            name,
            key,
        }),
    )
}

/// The certificate's simple name.
///
/// # Safety
///
/// `certificate` is a live certificate context.
unsafe fn simple_name(calls: &Calls, certificate: *const CertContext) -> String {
    let mut name = vec![0_u16; LONGEST_NAME];
    // SAFETY: the caller keeps the certificate live; the buffer holds the length given.
    let written = unsafe {
        (calls.name)(
            certificate,
            SIMPLE_DISPLAY,
            0,
            null(),
            name.as_mut_ptr(),
            u32::try_from(name.len()).unwrap_or(0),
        )
    };
    // The count holds the closing nul.
    let length = usize::try_from(written).unwrap_or(0).saturating_sub(1);
    String::from_utf16_lossy(name.get(..length).unwrap_or_default())
}

/// The certificate's DER `SubjectPublicKeyInfo` and its SHA-256.
///
/// # Safety
///
/// `certificate` is a live certificate context.
unsafe fn key_of(calls: &Calls, certificate: *const CertContext) -> Option<Key> {
    // SAFETY: the caller keeps the certificate live; its information is checked before it is read.
    let information = unsafe { (*certificate).information.as_ref() }?;
    let spki: *const c_void = (&raw const information.key).cast();
    let mut length = 0_u32;
    // SAFETY: the key information lives with the certificate; the first call writes the length.
    if unsafe {
        (calls.encode)(
            X509_ASN,
            PUBLIC_KEY_INFO,
            spki,
            0,
            null(),
            null_mut(),
            &raw mut length,
        )
    } == 0
    {
        return None;
    }
    let mut der = vec![0_u8; usize::try_from(length).ok()?];
    // SAFETY: the buffer holds the length the first call stated.
    if unsafe {
        (calls.encode)(
            X509_ASN,
            PUBLIC_KEY_INFO,
            spki,
            0,
            null(),
            der.as_mut_ptr().cast(),
            &raw mut length,
        )
    } == 0
    {
        return None;
    }
    der.truncate(usize::try_from(length).ok()?);
    let algorithm: Vec<u16> = "SHA256\0".encode_utf16().collect();
    let mut sha256 = [0_u8; 32];
    let mut hashed = 32_u32;
    // SAFETY: the name is nul-ended; the hash holds the 32 bytes the count says.
    if unsafe {
        (calls.hash)(
            algorithm.as_ptr(),
            0,
            null_mut(),
            der.as_ptr(),
            u32::try_from(der.len()).ok()?,
            sha256.as_mut_ptr(),
            &raw mut hashed,
        )
    } == 0
        || hashed != 32
    {
        return None;
    }
    Some(Key { der, sha256 })
}

pub(super) fn map_as_image(file: &Path) -> Result<(), Refused> {
    let name = wide(file)?;
    // SAFETY: the name is nul-ended and lives for the call; nothing of the image is run.
    let module = unsafe { LoadLibraryExW(name.as_ptr(), null_mut(), UNRESOLVED) };
    if module.is_null() {
        return Err(last());
    }
    // SAFETY: the module the map answered, let go once.
    let _ = unsafe { FreeLibrary(module) };
    Ok(())
}
