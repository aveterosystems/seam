// SPDX-License-Identifier: AGPL-3.0-only
//! Arti's own log reaches the recorder: Arti's crates at info and up, filtered like everything
//! else.
//! Nothing else in the process is recorded.

use seam_diagnostics::{ArtiLayer, Limits, Recorder};
use tracing_subscriber::layer::SubscriberExt;

fn recorder() -> &'static Recorder {
    Box::leak(Box::new(Recorder::new(Limits {
        events: 100,
        bytes: 1 << 20,
        line: 400,
    })))
}

#[test]
fn records_arti_filtered_and_nothing_else() {
    let r = recorder();
    let subscriber = tracing_subscriber::registry().with(ArtiLayer::new(r));
    tracing::subscriber::with_default(subscriber, || {
        tracing::debug!(
            target: "tor_hsclient::connect",
            "Introduction to vww6ybal4bd7szmgncyruucpgfkqahzddi37ktceo3ah7ngmcopnpyyd.onion NACKed"
        );
        tracing::info!(target: "tor_dirmgr", "Marked consensus usable.");
        for _ in 0..3 {
            tracing::warn!(target: "tor_circmgr::hspool", "Too many circuits failed");
        }
        tracing::warn!(target: "tor_hsservice::publish", attempt = 3, "upload failed");
        tracing::debug!(target: "tor_proto::channel", "chatty and not about onion services");
        tracing::trace!(target: "tor_hsclient::connect", "too fine-grained");
        tracing::info!(
            target: "tor_hsclient::connect",
            "Introduction to vww6ybal4bd7szmgncyruucpgfkqahzddi37ktceo3ah7ngmcopnpyyd.onion failed"
        );
        tracing::info!(target: "hyper::client", "not Arti");
    });
    let out = r.export("");
    assert!(
        out.contains("arti INFO tor_dirmgr: Marked consensus usable."),
        "{out}"
    );
    assert!(
        out.contains("arti WARN tor_hsservice::publish: upload failed attempt=3"),
        "{out}"
    );
    assert!(
        out.contains("arti INFO tor_hsclient::connect: Introduction to [onion] failed"),
        "{out}"
    );
    assert_eq!(
        out.matches("Too many circuits failed").count(),
        1,
        "a repeated line once: {out}"
    );
    for absent in [
        "NACKed",
        "chatty",
        "too fine-grained",
        "not Arti",
        "vww6ybal",
    ] {
        assert!(!out.contains(absent), "{absent} in {out}");
    }
}

#[test]
fn a_line_that_comes_back_later_is_recorded_again() {
    let r = recorder();
    let subscriber =
        tracing_subscriber::registry().with(ArtiLayer::with_quiet(r, std::time::Duration::ZERO));
    tracing::subscriber::with_default(subscriber, || {
        for _ in 0..2 {
            tracing::warn!(target: "tor_circmgr::hspool", "Too many circuits failed");
        }
    });
    assert_eq!(r.export("").matches("Too many circuits failed").count(), 2);
}
