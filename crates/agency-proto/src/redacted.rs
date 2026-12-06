//! `Debug` for the types that hold a secret value: a token, a code, a push endpoint or its keys. A `{:?}`, an `unwrap`
//! or an `expect` on a value of one of them prints `<redacted>` in place of the secret.
//!
//! `debug_redacting!` lists every field of the type, the ones that are shown and the ones that are not, so that a field
//! added later does not compile until it is put in one of the two.
use std::fmt;

/// What `Debug` prints in place of a secret value.
pub struct Redacted;

impl fmt::Debug for Redacted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<redacted>")
    }
}

/// A `Debug` for `$name` that shows the fields in the first list and `<redacted>` for those in the second.
#[macro_export]
macro_rules! debug_redacting {
    ($name:ident { $($shown:ident),* $(,)? } redacts [$($hidden:ident),+ $(,)?]) => {
        impl ::std::fmt::Debug for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                let $name { $($shown,)* $($hidden: _,)+ } = self;
                f.debug_struct(stringify!($name))
                    $(.field(stringify!($shown), $shown))*
                    $(.field(stringify!($hidden), &$crate::redacted::Redacted))+
                    .finish()
            }
        }
    };
}
