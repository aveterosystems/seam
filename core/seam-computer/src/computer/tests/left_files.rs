// SPDX-License-Identifier: AGPL-3.0-only
//! Files an earlier run left on disk go at start even when nothing else can.

use super::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn files_from_an_earlier_run_go_even_if_the_store_doesnt_open() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("state.bin"), b"not a store").unwrap();
    let left = dir.path().join("Files.noindex/abc/left.pdf");
    std::fs::create_dir_all(left.parent().unwrap()).unwrap();
    std::fs::write(&left, b"from a crash").unwrap();
    let (snapshots, mut rx) = watch::channel(None);
    let os = Os {
        keys: Arc::new(Keys::default()),
        pasteboard: Arc::new(Board::default()),
        notifications: Arc::new(Quiet),
        battery: Arc::new(Quiet),
        same_wifi: Arc::new(Quiet),
        listener: Arc::new(Watch(snapshots)),
    };
    let settings = Settings {
        folder: dir.path().to_owned(),
        app_version: "test".into(),
        platform: "macos".into(),
        legacy: Legacy::default(),
    };
    let tor = Arc::new(Tor::default());
    let computer = Computer::start_on(&tokio::runtime::Handle::current(), settings, os, tor);
    until(&mut rx, |s| s.health == Health::Unreadable).await;
    assert!(!left.exists());
    drop(computer);
}
