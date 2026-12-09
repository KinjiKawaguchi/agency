//! CNG's status codes the adapter tells apart, as the signed 32-bit `SECURITY_STATUS` the functions return.
pub(crate) const SUCCESS: i32 = 0;
pub(crate) const NTE_BAD_KEYSET: i32 = 0x8009_0016_u32 as i32;
pub(crate) const NTE_EXISTS: i32 = 0x8009_000F_u32 as i32;
pub(crate) const NTE_NO_KEY: i32 = 0x8009_000D_u32 as i32;
pub(crate) const NTE_SILENT_CONTEXT: i32 = 0x8009_0022_u32 as i32;
pub(crate) const NTE_USER_CANCELLED: i32 = 0x8009_0036_u32 as i32;
pub(crate) const NTE_BAD_KEY_STATE: i32 = 0x8009_000B_u32 as i32;

/// Whether `status` says the key is gone or can no longer be used.
pub(crate) fn is_key_gone(status: i32) -> bool {
    matches!(status, NTE_BAD_KEYSET | NTE_NO_KEY | NTE_BAD_KEY_STATE)
}

/// Whether `status` says there is no key under the name asked for.
pub(crate) fn is_key_missing(status: i32) -> bool {
    matches!(status, NTE_BAD_KEYSET | NTE_NO_KEY)
}
