//! One P-256 key of the platform provider of CNG, made for the app with an export policy that allows no export and a
//! UI policy that asks for the person's strongest protection on every use, and what it reports about itself.
use crate::handle::Handle;
use crate::status::{self, SUCCESS};
use agency_proto::PublicKey;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use desktop_decide::{KeyPolicy, Outcome, ProviderFacts, ProviderKind, RawKey, SignRequest};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_ECCPUBLIC_BLOB, BCRYPT_PRIVATE_KEY_BLOB, MS_PLATFORM_CRYPTO_PROVIDER,
    NCRYPT_ALLOW_ARCHIVING_FLAG, NCRYPT_ALLOW_EXPORT_FLAG, NCRYPT_ALLOW_PLAINTEXT_ARCHIVING_FLAG,
    NCRYPT_ALLOW_PLAINTEXT_EXPORT_FLAG, NCRYPT_ECDSA_P256_ALGORITHM, NCRYPT_EXPORT_POLICY_PROPERTY,
    NCRYPT_IMPL_HARDWARE_FLAG, NCRYPT_IMPL_TYPE_PROPERTY, NCRYPT_OVERWRITE_KEY_FLAG,
    NCRYPT_PKCS8_PRIVATE_KEY_BLOB, NCRYPT_SILENT_FLAG, NCRYPT_UI_FORCE_HIGH_PROTECTION_FLAG,
    NCRYPT_UI_POLICY, NCRYPT_UI_POLICY_PROPERTY, NCryptCreatePersistedKey, NCryptDeleteKey,
    NCryptExportKey, NCryptFinalizeKey, NCryptGetProperty, NCryptOpenKey,
    NCryptOpenStorageProvider, NCryptSetProperty, NCryptSignHash,
};

/// Why the key could not be made or opened: the step that failed and the status CNG answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotCreated {
    pub step: &'static str,
    pub status: i32,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn check(step: &'static str, status: i32) -> Result<(), NotCreated> {
    if status == SUCCESS {
        Ok(())
    } else {
        Err(NotCreated { step, status })
    }
}

/// The key of the platform provider and the provider it was made in.
pub struct CngKey {
    provider: Handle,
    key: Option<Handle>,
    name: Vec<u16>,
    public: PublicKey,
    /// Whether this value made the key in the provider, rather than opened one that was there.
    was_made_here: bool,
}

impl CngKey {
    /// Makes the key `name` in the platform provider, replacing one of that name: the qualification run's own key, under
    /// a name the app never uses. Only `Qualifying::create` calls it, and it refuses the name of a device key. The app
    /// makes its keys with `make_new`.
    pub(crate) fn create(name: &str) -> Result<Self, NotCreated> {
        Self::make(name, NCRYPT_OVERWRITE_KEY_FLAG)
    }

    /// Makes the key `name` in the platform provider and never over one: a name that has a key fails with `NTE_EXISTS`.
    pub fn make_new(name: &str) -> Result<Self, NotCreated> {
        Self::make(name, 0)
    }

    /// Opens the key `name` that the provider holds. Never makes one.
    pub fn open(name: &str) -> Result<Self, NotCreated> {
        let wide_name = wide(name);
        let provider = open_provider()?;
        let mut raw_key = 0;
        // SAFETY: the provider is open and the name null-terminated.
        let opened =
            unsafe { NCryptOpenKey(provider.raw(), &mut raw_key, wide_name.as_ptr(), 0, 0) };
        check("open the key", opened)?;
        let key = Handle::new(raw_key);
        let public = read_public(&key)?;
        Ok(Self {
            provider,
            key: Some(key),
            name: wide_name,
            public,
            was_made_here: false,
        })
    }

    /// Makes the key `name` with no export or archiving and the UI policy that forces the highest protection, and
    /// finalizes it. `flags` says whether a key of that name is replaced.
    fn make(name: &str, flags: u32) -> Result<Self, NotCreated> {
        let wide_name = wide(name);
        let provider = open_provider()?;
        let mut raw_key = 0;
        // SAFETY: the provider is open, the algorithm a constant, the name null-terminated.
        let created = unsafe {
            NCryptCreatePersistedKey(
                provider.raw(),
                &mut raw_key,
                NCRYPT_ECDSA_P256_ALGORITHM,
                wide_name.as_ptr(),
                0,
                flags,
            )
        };
        check("create the key", created)?;
        let key = Handle::new(raw_key);
        set_export_policy_none(&key)?;
        set_ui_policy(&key, &wide_name)?;
        // SAFETY: the key was created above and is not final yet.
        check("finalize the key", unsafe {
            NCryptFinalizeKey(key.raw(), 0)
        })?;
        let public = read_public(&key)?;
        Ok(Self {
            provider,
            key: Some(key),
            name: wide_name,
            public,
            was_made_here: true,
        })
    }

    pub fn public_key(&self) -> PublicKey {
        self.public.clone()
    }

    /// What the provider reports about the key, each fact read from the key. A fact that cannot be read counts against
    /// the key. The fact that the app generated the key is not the provider's to say: the record of the key holds it.
    pub fn facts(&self) -> ProviderFacts {
        let Some(key) = &self.key else {
            return refused_facts();
        };
        let export_flags = property_u32(key, NCRYPT_EXPORT_POLICY_PROPERTY);
        let export_mask = NCRYPT_ALLOW_EXPORT_FLAG | NCRYPT_ALLOW_PLAINTEXT_EXPORT_FLAG;
        let archive_mask = NCRYPT_ALLOW_ARCHIVING_FLAG | NCRYPT_ALLOW_PLAINTEXT_ARCHIVING_FLAG;
        ProviderFacts {
            provider: match property_u32(key, NCRYPT_IMPL_TYPE_PROPERTY) {
                Some(flags) if flags & NCRYPT_IMPL_HARDWARE_FLAG != 0 => ProviderKind::Hardware,
                Some(_) => ProviderKind::Software,
                None => ProviderKind::Unknown,
            },
            is_exportable: export_flags.is_none_or(|flags| flags & export_mask != 0),
            is_archivable: export_flags.is_none_or(|flags| flags & archive_mask != 0),
            asks_presence_each_use: ui_flags(key)
                .is_some_and(|flags| flags & NCRYPT_UI_FORCE_HIGH_PROTECTION_FLAG != 0),
        }
    }

    /// The key's facts with whether this value made the key (the qualification run does; a key opened from a record
    /// does not: its record says it).
    pub fn policy(&self) -> KeyPolicy {
        let facts = self.facts();
        KeyPolicy {
            provider: facts.provider,
            is_generated_in_provider: self.was_made_here,
            is_exportable: facts.is_exportable,
            is_archivable: facts.is_archivable,
            asks_presence_each_use: facts.asks_presence_each_use,
        }
    }

    /// Whether CNG refuses both blobs that hold the private key.
    pub fn refuses_private_export(&self) -> bool {
        let Some(key) = &self.key else { return true };
        [BCRYPT_PRIVATE_KEY_BLOB, NCRYPT_PKCS8_PRIVATE_KEY_BLOB]
            .into_iter()
            .all(|blob| export_status(key, blob) != SUCCESS)
    }

    /// Closes the key and opens it again by name, and says whether it is the same public key.
    pub fn reopen(&mut self) -> bool {
        self.key = None;
        let mut raw_key = 0;
        // SAFETY: the provider is open and the name null-terminated.
        let opened =
            unsafe { NCryptOpenKey(self.provider.raw(), &mut raw_key, self.name.as_ptr(), 0, 0) };
        if opened != SUCCESS {
            return false;
        }
        let key = Handle::new(raw_key);
        let is_same = read_public(&key).is_ok_and(|public| public == self.public);
        self.key = Some(key);
        is_same
    }

    /// Deletes the key from the provider.
    pub fn delete(&mut self) {
        if let Some(key) = self.key.take() {
            // SAFETY: on success CNG frees the handle it deletes, so it is given up here and not freed again; on
            // failure the handle stays open and is freed with the provider's objects at process end.
            unsafe { NCryptDeleteKey(key.into_raw(), 0) };
        }
    }

    /// One signature request: the digest, signed with the key, asking for the person's presence unless told not to.
    pub(crate) fn sign(&mut self, request: &SignRequest) -> Outcome {
        if request.key != self.public {
            return Outcome::Failed;
        }
        if self.key.is_none() && !self.reopen() {
            return Outcome::KeyInvalidated;
        }
        let Some(key) = &self.key else {
            return Outcome::KeyInvalidated;
        };
        let flags = if request.silent {
            NCRYPT_SILENT_FLAG
        } else {
            0
        };
        let mut signature = [0u8; 64];
        let mut length = 0u32;
        // SAFETY: the digest and the signature buffer are local arrays of the lengths given.
        let status = unsafe {
            NCryptSignHash(
                key.raw(),
                null(),
                request.digest.as_ptr(),
                request.digest.len() as u32,
                signature.as_mut_ptr(),
                signature.len() as u32,
                &mut length,
                flags,
            )
        };
        match status {
            SUCCESS if length == 64 => Outcome::Signed(signature.to_vec()),
            SUCCESS => Outcome::Failed,
            status::NTE_SILENT_CONTEXT => Outcome::SilentContext,
            status::NTE_USER_CANCELLED => Outcome::Cancelled,
            gone if status::is_key_gone(gone) => Outcome::KeyInvalidated,
            _ => Outcome::Failed,
        }
    }
}

/// The facts of a key that cannot be read: refused on every one.
fn refused_facts() -> ProviderFacts {
    ProviderFacts {
        provider: ProviderKind::Unknown,
        is_exportable: true,
        is_archivable: true,
        asks_presence_each_use: false,
    }
}

fn open_provider() -> Result<Handle, NotCreated> {
    let mut provider = 0;
    // SAFETY: the out pointer is a local, the provider name a constant wide string.
    let opened =
        unsafe { NCryptOpenStorageProvider(&mut provider, MS_PLATFORM_CRYPTO_PROVIDER, 0) };
    check("open the platform provider", opened)?;
    Ok(Handle::new(provider))
}

impl RawKey for CngKey {
    fn sign_raw(&mut self, request: &SignRequest) -> Outcome {
        self.sign(request)
    }
}

fn set_export_policy_none(key: &Handle) -> Result<(), NotCreated> {
    let policy = 0u32.to_le_bytes();
    // SAFETY: the key is open and not final; the value is a local four-byte array.
    let status = unsafe {
        NCryptSetProperty(
            key.raw(),
            NCRYPT_EXPORT_POLICY_PROPERTY,
            policy.as_ptr(),
            4,
            0,
        )
    };
    check("set the export policy", status)
}

fn set_ui_policy(key: &Handle, name: &[u16]) -> Result<(), NotCreated> {
    let description = wide("Agency desktop device key");
    let policy = NCRYPT_UI_POLICY {
        dwVersion: 1,
        dwFlags: NCRYPT_UI_FORCE_HIGH_PROTECTION_FLAG,
        pszCreationTitle: description.as_ptr(),
        pszFriendlyName: name.as_ptr(),
        pszDescription: description.as_ptr(),
    };
    // SAFETY: the key is open and not final; CNG copies the structure and the strings it points at during the call.
    let status = unsafe {
        NCryptSetProperty(
            key.raw(),
            NCRYPT_UI_POLICY_PROPERTY,
            (&raw const policy).cast::<u8>(),
            size_of::<NCRYPT_UI_POLICY>() as u32,
            0,
        )
    };
    check("set the UI policy", status)
}

fn property_u32(key: &Handle, property: windows_sys::core::PCWSTR) -> Option<u32> {
    let mut value = [0u8; 4];
    let mut length = 0u32;
    // SAFETY: the buffer is a local array of the length given.
    let status =
        unsafe { NCryptGetProperty(key.raw(), property, value.as_mut_ptr(), 4, &mut length, 0) };
    (status == SUCCESS && length == 4).then(|| u32::from_le_bytes(value))
}

/// The flags of the key's UI policy structure.
fn ui_flags(key: &Handle) -> Option<u32> {
    let mut length = 0u32;
    // SAFETY: a size query with no buffer.
    let sized = unsafe {
        NCryptGetProperty(
            key.raw(),
            NCRYPT_UI_POLICY_PROPERTY,
            null_mut(),
            0,
            &mut length,
            0,
        )
    };
    if sized != SUCCESS || (length as usize) < size_of::<NCRYPT_UI_POLICY>() {
        return None;
    }
    // A buffer of u64 is aligned for the structure, whose strings CNG writes after it.
    let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
    // SAFETY: the buffer holds at least `length` bytes.
    let read = unsafe {
        NCryptGetProperty(
            key.raw(),
            NCRYPT_UI_POLICY_PROPERTY,
            buffer.as_mut_ptr().cast(),
            length,
            &mut length,
            0,
        )
    };
    // SAFETY: the buffer is aligned and at least as large as the structure, which CNG filled in.
    (read == SUCCESS).then(|| unsafe { (*buffer.as_ptr().cast::<NCRYPT_UI_POLICY>()).dwFlags })
}

fn export_status(key: &Handle, blob: windows_sys::core::PCWSTR) -> i32 {
    let mut length = 0u32;
    // SAFETY: a size query with no buffer; the export key and parameter list are null.
    let sized =
        unsafe { NCryptExportKey(key.raw(), 0, blob, null(), null_mut(), 0, &mut length, 0) };
    if sized != SUCCESS {
        return sized;
    }
    let mut buffer = vec![0u8; length as usize];
    // SAFETY: the buffer holds `length` bytes.
    unsafe {
        NCryptExportKey(
            key.raw(),
            0,
            blob,
            null(),
            buffer.as_mut_ptr(),
            length,
            &mut length,
            0,
        )
    }
}

/// The public point of the key from its public blob: a header of the magic and the key size, then X and Y.
fn read_public(key: &Handle) -> Result<PublicKey, NotCreated> {
    let mut length = 0u32;
    // SAFETY: a size query with no buffer.
    let sized = unsafe {
        NCryptExportKey(
            key.raw(),
            0,
            BCRYPT_ECCPUBLIC_BLOB,
            null(),
            null_mut(),
            0,
            &mut length,
            0,
        )
    };
    check("size the public key", sized)?;
    let mut blob = vec![0u8; length as usize];
    // SAFETY: the buffer holds `length` bytes.
    let exported = unsafe {
        NCryptExportKey(
            key.raw(),
            0,
            BCRYPT_ECCPUBLIC_BLOB,
            null(),
            blob.as_mut_ptr(),
            length,
            &mut length,
            0,
        )
    };
    check("export the public key", exported)?;
    let malformed = NotCreated {
        step: "read the public key",
        status: 0,
    };
    let coordinates = blob
        .get(8..)
        .filter(|coordinates| coordinates.len() == 64)
        .ok_or(malformed)?;
    let mut point = vec![0x04];
    point.extend_from_slice(coordinates);
    PublicKey::try_from(format!("p256:{}", STANDARD.encode(point))).map_err(|_| malformed)
}
