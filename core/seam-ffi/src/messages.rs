// SPDX-License-Identifier: AGPL-3.0-only
//! Messages (seam-computer's side for the Mac; the shared limits and sync pages for the phone).
//! Protobuf messages as their bytes.

use prost::Message;
#[cfg(feature = "computer")]
use seam_computer::features::messages as m;
use seam_core::features::messages as rules;

use crate::{Result, invalid};

#[cfg(feature = "computer")]
/// A text written on the computer that the phone hasn't shown as sent yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum LocalText {
    /// Handed to the connected phone: it shows in its sync soon.
    Sending,
    /// "Will send when your phone is back".
    Waiting,
    /// Not sent: the phone wasn't back within the hour.
    NotSentTimedOut,
    /// Not sent: Seam is paused on the phone, or no phone is paired.
    NotSentOff,
    /// Not sent: longer than `MessageLimits.max_text`.
    NotSentTooLong,
    /// Not sent: to more than one number; group texts go from the phone.
    NotSentGroup,
}

#[cfg(feature = "computer")]
impl From<m::Local> for LocalText {
    fn from(l: m::Local) -> Self {
        match l {
            m::Local::Sending => Self::Sending,
            m::Local::Waiting => Self::Waiting,
            m::Local::NotSent(m::NotSent::TimedOut) => Self::NotSentTimedOut,
            m::Local::NotSent(m::NotSent::Off) => Self::NotSentOff,
            m::Local::NotSent(m::NotSent::TooLong) => Self::NotSentTooLong,
            m::Local::NotSent(m::NotSent::Group) => Self::NotSentGroup,
        }
    }
}

#[cfg(feature = "computer")]
#[derive(uniffi::Record)]
pub struct ThreadSummary {
    /// seam.v1.MessageThread, without its messages.
    pub thread: Vec<u8>,
    /// seam.v1.TextMessage: its newest, for the preview.
    pub last: Option<Vec<u8>>,
    pub unread: u32,
    pub local: Option<LocalText>,
}

#[cfg(feature = "computer")]
#[derive(uniffi::Record)]
pub struct Bubble {
    /// seam.v1.TextMessage.
    pub message: Vec<u8>,
    pub local: Option<LocalText>,
}

#[cfg(feature = "computer")]
#[derive(uniffi::Record)]
pub struct MessagesView {
    /// seam.v1.MessageSource; None until the phone's first sync this run.
    pub source: Option<Vec<u8>>,
    pub syncing: bool,
    /// Newest first.
    pub threads: Vec<ThreadSummary>,
    pub more: bool,
    pub open: Option<String>,
    /// The open conversation, oldest first.
    pub bubbles: Vec<Bubble>,
    pub loading_older: bool,
}

#[cfg(feature = "computer")]
impl From<m::View> for MessagesView {
    fn from(v: m::View) -> Self {
        Self {
            source: v.source.map(|s| s.encode_to_vec()),
            syncing: v.syncing,
            threads: v
                .threads
                .into_iter()
                .map(|t| ThreadSummary {
                    thread: t.thread.encode_to_vec(),
                    last: t.last.map(|l| l.encode_to_vec()),
                    unread: t.unread,
                    local: t.local.map(Into::into),
                })
                .collect(),
            more: v.more,
            open: v.open,
            bubbles: v
                .bubbles
                .into_iter()
                .map(|b| Bubble {
                    message: b.message.encode_to_vec(),
                    local: b.local.map(Into::into),
                })
                .collect(),
            loading_older: v.loading_older,
        }
    }
}

/// The limits both sides hold to.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MessageLimits {
    pub max_text: u32,
    pub threads_per_sync: u32,
    pub messages_per_page: u32,
}

#[uniffi::export]
pub fn message_limits() -> MessageLimits {
    MessageLimits {
        max_text: rules::MAX_TEXT as u32,
        threads_per_sync: rules::THREADS_PER_SYNC as u32,
        messages_per_page: rules::MESSAGES_PER_PAGE as u32,
    }
}

/// A `seam.v1.MessageSync` split into pieces that each fit one message, to send in order.
#[uniffi::export]
pub fn message_sync_pages(sync: Vec<u8>) -> Result<Vec<Vec<u8>>> {
    let sync = seam_core::proto::v1::MessageSync::decode(sync.as_slice())
        .map_err(|_| invalid("not a MessageSync"))?;
    Ok(rules::pages(sync)
        .iter()
        .map(Message::encode_to_vec)
        .collect())
}
