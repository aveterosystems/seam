// SPDX-License-Identifier: AGPL-3.0-only
//! The words under and about files: sizes, dates, how far one is, and why one didn't come.

use seam_computer::features::files::{Fault, Stage, TransferView};
use seam_core::proto::v1::{FileError, FilePath, FileSort};
use seam_looks::TimeWords;

use crate::model::{SystemTime, local};

pub fn count(n: usize) -> String {
    if n == 1 {
        return "1 item".into();
    }
    // Thousands apart, as the desktop's own file manager has them
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    format!("{out} items")
}

pub fn sort_word(s: FileSort) -> &'static str {
    match s {
        FileSort::Name => "Name",
        FileSort::Size => "Largest",
        _ => "Newest",
    }
}

const UNITS: [(f64, &str); 4] = [(1e12, "TB"), (1e9, "GB"), (1e6, "MB"), (1e3, "KB")];

/// One place under 10, whole from there: "4.1", "48".
fn amount(n: f64) -> String {
    if n >= 9.95 {
        return format!("{n:.0}");
    }
    let one = format!("{n:.1}");
    one.strip_suffix(".0").map(str::to_string).unwrap_or(one)
}

fn unit(bytes: u64) -> Option<(f64, &'static str)> {
    // 999,999 bytes is "1 MB", not "1000 KB"
    UNITS.into_iter().find(|(u, _)| bytes as f64 >= u * 0.9995)
}

/// "4.1 MB", "48 MB", "812 KB".
pub fn size(bytes: u64) -> String {
    match unit(bytes) {
        Some((u, "KB")) => format!("{:.0} KB", (bytes as f64 / u).max(1.0)),
        Some((u, word)) => format!("{} {word}", amount(bytes as f64 / u)),
        None if bytes == 1 => "1 byte".into(),
        None => format!("{bytes} bytes"),
    }
}

/// "Today 14:16", "Yesterday 17:48", "24 Dec 15:30", "3 Mar 2024". Empty when the phone doesn't
/// know.
pub fn date(ms: i64, now: i64) -> String {
    if ms <= 0 {
        return String::new();
    }
    let day = day(ms, now);
    match (local(ms), local(now)) {
        (Some(at), Some(n)) if at.year() != n.year() && SystemTime.days_between(ms, now) > 1 => day,
        _ => format!("{day} {}", SystemTime.time(ms)),
    }
}

/// The day alone, where there's no room for the time.
pub fn day(ms: i64, now: i64) -> String {
    if ms <= 0 {
        return String::new();
    }
    match SystemTime.days_between(ms, now) {
        0 => return "Today".into(),
        1 => return "Yesterday".into(),
        _ => {}
    }
    match (local(ms), local(now)) {
        (Some(at), Some(n)) if at.year() == n.year() => {
            at.format("%-d %b").unwrap_or_default().to_string()
        }
        _ => SystemTime.date(ms),
    }
}

/// Under a file's bar while it comes: "143 of 340 MB".
pub fn progress(t: &TransferView, connected: bool) -> String {
    match t.stage {
        Stage::WaitingForWifi => "Waits for Wi‑Fi".into(),
        Stage::Waiting if !connected => "Paused".into(),
        Stage::Waiting => "Waiting".into(),
        _ if t.got == 0 => "Starting".into(),
        _ => match unit(t.size) {
            Some((u, _)) => format!("{} of {}", amount(t.got as f64 / u), size(t.size)),
            None => format!("{} of {}", t.got, size(t.size)),
        },
    }
}

pub fn fraction(t: &TransferView) -> f64 {
    if t.size == 0 {
        return 0.0;
    }
    (t.got as f64 / t.size as f64).min(1.0)
}

/// Still on its way, so its row shows how far it is.
pub fn is_moving(t: &TransferView) -> bool {
    matches!(
        t.stage,
        Stage::Waiting | Stage::WaitingForWifi | Stage::Coming
    )
}

/// Why a file didn't come, and what can be done about it.
struct Failure {
    words: String,
    again: bool,
    save: bool,
}

fn failure(f: Fault, phone: &str) -> Failure {
    let again = |words: String| Failure {
        words,
        again: true,
        save: false,
    };
    match f {
        Fault::OnlySave => Failure {
            words: "can only be saved. Seam doesn't open this kind.".into(),
            again: false,
            save: true,
        },
        Fault::NoSpace => {
            again("needs more room. There isn't enough space on this computer.".into())
        }
        Fault::Disk => again("couldn't be written to this computer's disk.".into()),
        Fault::NoAnswer => again(format!("didn't come. {phone} stopped answering.")),
        Fault::Damaged => again("arrived damaged, so Seam didn't keep it.".into()),
        Fault::Phone(e) => match e {
            FileError::Changed => again(format!("changed on {phone} while it was coming.")),
            FileError::NotFound => Failure {
                words: format!("isn't on {phone} any more."),
                again: false,
                save: false,
            },
            FileError::Busy => again(format!("has to wait. {phone} is busy.")),
            FileError::NotAllowed | FileError::TurnedOff | FileError::NoPermission => {
                again(format!("didn't come. Files is off on {phone}."))
            }
            FileError::CantRead | FileError::Unspecified => {
                again(format!("can't be read on {phone}."))
            }
        },
    }
}

/// One line of the bar under the folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// None: about all of them.
    pub transfer: Option<u64>,
    pub words: String,
    pub again: bool,
    pub save: bool,
    pub moving: bool,
}

/// The bar under the folder: what the rows on screen can't say.
pub fn notices(
    transfers: &[TransferView],
    folder: &FilePath,
    connected: bool,
    phone: &str,
) -> Vec<Notice> {
    let mut out: Vec<Notice> = transfers
        .iter()
        .filter_map(|t| {
            let Stage::Failed(fault) = t.stage else {
                return None;
            };
            let f = failure(fault, phone);
            Some(Notice {
                transfer: Some(t.id),
                words: format!("“{}” {}", t.name, f.words),
                again: f.again,
                save: f.save,
                moving: false,
            })
        })
        .collect();
    let here = |t: &TransferView| {
        t.path.volume == folder.volume
            && t.path
                .names
                .split_last()
                .is_some_and(|(_, up)| up == folder.names)
    };
    for t in transfers.iter().filter(|t| is_moving(t) && !here(t)) {
        out.push(Notice {
            transfer: Some(t.id),
            words: format!("Getting “{}” · {}", t.name, progress(t, connected)),
            again: false,
            save: false,
            moving: true,
        });
    }
    if !connected
        && !out.iter().any(|n| n.moving)
        && transfers.iter().any(|t| t.stage == Stage::Waiting)
    {
        out.push(Notice {
            transfer: None,
            words: "Paused, will resume when your phone is back".into(),
            again: false,
            save: false,
            moving: false,
        });
    }
    out
}
