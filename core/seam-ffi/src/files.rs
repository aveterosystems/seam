// SPDX-License-Identifier: AGPL-3.0-only
//! Looking through the phone's files, the phone's side (seam_core::features::files): which paths
//! it may be asked for, a folder cut into pages, and what counts as a thumbnail. Protobuf messages
//! as their bytes.

use prost::Message;
use seam_core::features::files as rules;
use seam_core::proto::v1::{FilePath, FolderPage};

/// Said in the Hello by a device that shows its files, or looks through them.
#[uniffi::export]
pub fn files_capability() -> String {
    rules::CAPABILITY.to_owned()
}

/// Said in the Hello next to [`files_capability`] while Files is switched off on this phone, so the
/// computer lets go of what it holds.
#[uniffi::export]
pub fn files_off() -> String {
    rules::OFF.to_owned()
}

/// True if this `seam.v1.FilePath` can only name something below its volume (or is the top). The
/// phone still has to check where it really leads.
#[uniffi::export]
pub fn is_file_path(path: Vec<u8>) -> bool {
    FilePath::decode(path.as_slice()).is_ok_and(|p| rules::check_path(&p).is_ok())
}

/// The most thumbnails asked for at once.
#[uniffi::export]
pub fn max_thumbnails() -> u32 {
    rules::MAX_THUMBNAILS as u32
}

/// A thumbnail's longest side.
#[uniffi::export]
pub fn thumbnail_side() -> u32 {
    rules::THUMBNAIL_SIDE
}

/// True if this is a JPEG small enough to go as a thumbnail.
#[uniffi::export]
pub fn is_file_thumbnail(data: Vec<u8>) -> bool {
    rules::is_thumbnail(&data)
}

/// A folder's entries, kept while they're paged.
#[derive(uniffi::Object)]
pub struct FileListing(rules::Listing);

#[uniffi::export]
impl FileListing {
    /// `entries`: a `seam.v1.FolderPage` with every entry in it. `top`: they're the places. One
    /// that couldn't be asked for (its name isn't a file's) is left out.
    #[uniffi::constructor]
    pub fn new(entries: Vec<u8>, top: bool) -> Self {
        let page = FolderPage::decode(entries.as_slice()).unwrap_or_default();
        Self(rules::Listing::new(page.entries, top))
    }

    /// The `seam.v1.FolderPage` from this entry on: its offset, total and entries. The phone adds
    /// the ids.
    pub fn page(&self, offset: u32) -> Vec<u8> {
        FolderPage {
            offset,
            total: self.0.total() as u32,
            entries: self.0.page(offset as usize).to_vec(),
            ..Default::default()
        }
        .encode_to_vec()
    }
}
