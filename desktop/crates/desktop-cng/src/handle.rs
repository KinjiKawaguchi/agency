//! An open CNG object that is freed when it goes out of scope.
use windows_sys::Win32::Security::Cryptography::{NCRYPT_HANDLE, NCryptFreeObject};

/// A provider or key handle. Freed once, here; a key that is deleted gives its handle up with `into_raw`.
pub(crate) struct Handle(NCRYPT_HANDLE);

impl Handle {
    pub(crate) fn new(raw: NCRYPT_HANDLE) -> Self {
        Self(raw)
    }

    pub(crate) fn raw(&self) -> NCRYPT_HANDLE {
        self.0
    }

    /// The raw handle, which the caller now owns (`NCryptDeleteKey` frees the handle it deletes).
    pub(crate) fn into_raw(self) -> NCRYPT_HANDLE {
        let raw = self.0;
        std::mem::forget(self);
        raw
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: `self.0` is a handle CNG gave this value and nothing else frees it.
        unsafe {
            NCryptFreeObject(self.0);
        }
    }
}
