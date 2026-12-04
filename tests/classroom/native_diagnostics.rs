use std::{fs, process::Command};

#[cfg(windows)]
#[test]
fn local_board_storage_uses_the_portable_directory_and_finds_earlier_drafts() {
    let home = tempfile::tempdir().unwrap();
    let portable = tempfile::tempdir().unwrap();
    let cache = portable.path().join("cache");
    let legacy = cache.join("rnote").join("drafts");
    fs::create_dir_all(&legacy).unwrap();
    fs::write(legacy.join("legacy.rnote"), b"").unwrap();
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "native_diagnostics::check_portable_folders",
            "--ignored",
            "--nocapture",
        ])
        .env("USERPROFILE", home.path())
        .env("OLA_WHITEBOARD_DATA_DIR", portable.path())
        .env("XDG_CACHE_HOME", &cache)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(portable.path().join("drafts").is_dir());
    assert!(!home.path().join(".olabn").exists());
    assert!(legacy.join("legacy.rnote").is_file());
}

#[cfg(windows)]
#[test]
#[ignore = "run in a child process with an isolated portable directory"]
fn check_portable_folders() {
    use gtk4::gio::prelude::FileExt;
    let expected = std::path::PathBuf::from(std::env::var_os("OLA_WHITEBOARD_DATA_DIR").unwrap());
    assert_eq!(
        crate::env::default_board_folder().unwrap().path(),
        Some(expected.clone())
    );
    let drafts = crate::env::drafts_dir().unwrap();
    assert_eq!(drafts, expected.join("drafts"));
    let new = drafts.join("new.olabn");
    fs::write(&new, b"").unwrap();
    let found = crate::utils::find_drafts();
    assert!(found.contains(&new));
    assert!(found.iter().any(|path| path.ends_with("legacy.rnote")));
}

#[test]
fn diagnostics_survive_an_uncaught_panic() {
    let home = tempfile::tempdir().unwrap();
    #[cfg(windows)]
    let portable = tempfile::tempdir().unwrap();
    #[cfg(windows)]
    let data_path = portable.path().to_path_buf();
    #[cfg(not(windows))]
    let data_path = home.path().join(".olabn");
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "native_diagnostics::record_logs_and_panic",
            "--ignored",
            "--nocapture",
        ])
        .env("HOME", home.path())
        .env("USERPROFILE", home.path())
        .env("OLA_WHITEBOARD_DATA_DIR", &data_path)
        .env_remove("RUST_LOG")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let dir = data_path.join("logs");
    let [log]: [_; 1] = fs::read_dir(dir)
        .expect("the whiteboard must create logs in its data directory")
        .map(|file| file.unwrap().path())
        .collect::<Vec<_>>()
        .try_into()
        .expect("one log file for this run");
    let text = fs::read_to_string(log).unwrap();
    assert!(text.contains("Whiteboard diagnostics test"));
    assert!(text.contains("Whiteboard GTK warning"));
    assert!(text.contains("Whiteboard panic test"));
    assert!(text.contains("native_diagnostics::record_logs_and_panic"));
    #[cfg(windows)]
    assert!(!home.path().join(".olabn").exists());
}

#[test]
#[ignore = "run in a child process with an isolated user profile"]
fn record_logs_and_panic() {
    crate::diagnostics::init().unwrap();
    tracing::info!("Whiteboard diagnostics test");
    gtk4::glib::g_warning!("OlaWhiteboardTest", "Whiteboard GTK warning");
    panic!("Whiteboard panic test");
}
