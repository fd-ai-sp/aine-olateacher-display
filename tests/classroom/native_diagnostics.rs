use std::{fs, process::Command};

#[cfg(windows)]
#[test]
fn local_board_storage_uses_the_profile_and_finds_portable_drafts() {
    let home = tempfile::tempdir().unwrap();
    let cache = home.path().join("portable-cache");
    let legacy = cache.join("rnote").join("drafts");
    fs::create_dir_all(&legacy).unwrap();
    fs::write(legacy.join("legacy.rnote"), b"").unwrap();
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "native_diagnostics::check_profile_folders",
            "--ignored",
            "--nocapture",
        ])
        .env("USERPROFILE", home.path())
        .env("XDG_CACHE_HOME", &cache)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(home.path().join(".olabn").join("drafts").is_dir());
    assert!(legacy.join("legacy.rnote").is_file());
}

#[cfg(windows)]
#[test]
#[ignore = "run in a child process with an isolated user profile"]
fn check_profile_folders() {
    use gtk4::gio::prelude::FileExt;
    let expected = std::env::home_dir().unwrap().join(".olabn");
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
fn diagnostics_survive_an_uncaught_panic_in_an_isolated_profile() {
    let home = tempfile::tempdir().unwrap();
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "native_diagnostics::record_logs_and_panic",
            "--ignored",
            "--nocapture",
        ])
        .env("HOME", home.path())
        .env("USERPROFILE", home.path())
        .env_remove("RUST_LOG")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let dir = home.path().join(".olabn").join("logs");
    let [log]: [_; 1] = fs::read_dir(dir)
        .expect("the whiteboard must create .olabn/logs in the current user's home")
        .map(|file| file.unwrap().path())
        .collect::<Vec<_>>()
        .try_into()
        .expect("one log file for this run");
    let text = fs::read_to_string(log).unwrap();
    assert!(text.contains("Whiteboard diagnostics test"));
    assert!(text.contains("Whiteboard GTK warning"));
    assert!(text.contains("Whiteboard panic test"));
    assert!(text.contains("native_diagnostics::record_logs_and_panic"));
}

#[test]
#[ignore = "run in a child process with an isolated user profile"]
fn record_logs_and_panic() {
    crate::diagnostics::init().unwrap();
    tracing::info!("Whiteboard diagnostics test");
    gtk4::glib::g_warning!("OlaWhiteboardTest", "Whiteboard GTK warning");
    panic!("Whiteboard panic test");
}
