// SPDX-License-Identifier: AGPL-3.0-only
//! Generated Protobuf types: the shared protocol and the core's own saved state.

/// `protocol/seam/v1`, the same schema the apps and the relay use.
pub mod v1 {
    include!(concat!(env!("OUT_DIR"), "/seam.v1.rs"));
}

/// The sealed state blob (proto/state.proto). Never leaves the device.
pub(crate) mod state {
    include!(concat!(env!("OUT_DIR"), "/seam.state.v1.rs"));
}

// These hold names, keys and pictures, which never print, even in a panic message
macro_rules! prints_nothing_private {
    ($($message:ident { $($field:ident),* })*) => {$(
        impl std::fmt::Debug for v1::$message {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct(stringify!($message))
                    $(.field(stringify!($field), &self.$field))*
                    .finish_non_exhaustive()
            }
        }
    )*};
}
prints_nothing_private! {
    FilePath {}
    FileEntry { folder, size }
    FileStart { request_id, transfer_id, size, error }
    ThumbnailPage { request_id }
}
