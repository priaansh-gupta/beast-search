#![forbid(unsafe_code)]

use bs_local::security::{SecurityPolicy, is_sensitive_path};
use bs_local::watch::{PriceSnapshot, StockStatus, TrackedItemState, WatchState, WatchStateStore};
use std::path::Path;
use std::sync::{Arc, Barrier};
use std::thread;
use tempfile::tempdir;

#[test]
fn concurrent_watch_state_saves_succeed_without_temp_file_leaks() {
    let dir = tempdir().unwrap();
    let state_path = dir.path().join("watch_state.json");
    let store = Arc::new(WatchStateStore::new(&state_path));

    let threads = 8usize;
    let iterations = 12usize;
    let barrier = Arc::new(Barrier::new(threads));

    let handles: Vec<_> = (0..threads)
        .map(|tid| {
            let store = Arc::clone(&store);
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                for iter in 0..iterations {
                    let mut state = WatchState::default();
                    let key = format!("sku-{tid}-{iter}");
                    state.items.insert(
                        key.clone(),
                        TrackedItemState {
                            key,
                            currency: "USD".to_string(),
                            atl_price_cents: Some((1000 + tid * 100 + iter) as u64),
                            last_price_cents: Some((1000 + tid * 100 + iter) as u64),
                            last_stock: StockStatus::InStock,
                            last_page_sha256: None,
                            last_page_excerpt: None,
                            last_page_extracted: None,
                            last_observed_at_unix: (1_700_000_000 + iter) as u64,
                            history: vec![PriceSnapshot {
                                price_cents: (1000 + tid * 100 + iter) as u64,
                                currency: "USD".to_string(),
                                stock: StockStatus::InStock,
                                observed_at_unix: (1_700_000_000 + iter) as u64,
                                url: None,
                            }],
                        },
                    );
                    store
                        .save(&state)
                        .expect("concurrent WatchStateStore::save must succeed");
                }
            })
        })
        .collect();

    for h in handles {
        h.join().expect("worker thread panicked");
    }

    // Final file must be valid JSON WatchState.
    let loaded = store
        .load()
        .expect("final watch_state.json must deserialize cleanly");
    assert_eq!(loaded.items.len(), 1);

    // No lingering .tmp files should remain in the state directory.
    let leftovers: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".tmp"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "expected zero leftover temp files, found {leftovers:?}"
    );
}

#[test]
fn watch_state_save_cleans_up_when_target_is_directory() {
    let dir = tempdir().unwrap();
    let target_dir = dir.path().join("watch_state_as_dir.json");
    std::fs::create_dir_all(&target_dir).unwrap();

    let store = WatchStateStore::new(&target_dir);
    let err = store.save(&WatchState::default());
    assert!(
        err.is_err(),
        "renaming temp file onto a directory should fail"
    );

    let leftovers: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".tmp"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "expected failed save to clean up temp file, found {leftovers:?}"
    );
}

#[test]
fn security_denylist_blocks_ide_and_mcp_configs() {
    let paths = [
        "/project/.mcp.json",
        "/home/user/.config/app/mcp_config.json",
        r"C:\Users\dev\AppData\Roaming\Claude\claude_desktop_config.json",
        r"C:\Users\dev\.vscode\globalStorage\cline_mcp_settings.json",
    ];
    for p in paths {
        assert!(is_sensitive_path(Path::new(p)), "expected denied: {p}");
    }
}

#[test]
fn security_denylist_blocks_cloud_and_cli_auth() {
    let paths = [
        "/home/user/.docker/config.json",
        "/home/user/.gcloud/credentials.db",
        "/home/user/.config/gcloud/application_default_credentials.json",
        "/home/user/.config/gh/hosts.yml",
        "/home/user/.codex/auth.json",
        "/home/user/.claude/.credentials.json",
        "/app/auth.json",
        "/app/token.json",
    ];
    for p in paths {
        assert!(is_sensitive_path(Path::new(p)), "expected denied: {p}");
    }
}

#[test]
fn security_denylist_blocks_local_app_secrets() {
    let paths = [
        "/home/user/.config/bs/config.toml",
        r"C:\Users\dev\AppData\Roaming\bs\config.toml",
        "/home/user/.config/beast-search/auth.enc",
        r"C:\Users\dev\AppData\Roaming\beast-search\auth_state.json",
        "/tmp/beast-search/auth",
    ];
    for p in paths {
        assert!(is_sensitive_path(Path::new(p)), "expected denied: {p}");
    }
}

#[test]
fn security_denylist_blocks_browser_dbs() {
    let paths = [
        r"C:\Users\dev\AppData\Local\Google\Chrome\User Data\Default\Login Data",
        r"C:\Users\dev\AppData\Local\Google\Chrome\User Data\Default\Cookies",
        r"C:\Users\dev\AppData\Local\Google\Chrome\User Data\Default\Cookies-journal",
        r"C:\Users\dev\AppData\Local\Google\Chrome\User Data\Default\Web Data",
        r"C:\Users\dev\AppData\Local\Google\Chrome\User Data\Default\History",
        "/home/user/.mozilla/firefox/profile/key4.db",
    ];
    for p in paths {
        assert!(is_sensitive_path(Path::new(p)), "expected denied: {p}");
    }
}

#[test]
fn security_denylist_blocks_infra_keys_dbs_and_wallets() {
    let paths = [
        "/infra/prod.tfstate",
        "/infra/prod.tfstate.backup",
        "/data/secrets.sqlite",
        "/certs/keystore.jks",
        "/certs/release.keystore",
        "/keys/server.ppk",
        "/vpn/corp.ovpn",
        "/keys/private.asc",
        "/keys/vault.gpg",
        "/crypto/wallet.dat",
    ];
    for p in paths {
        assert!(is_sensitive_path(Path::new(p)), "expected denied: {p}");
    }
}

#[test]
fn security_denylist_blocks_shell_histories_and_os_hives() {
    let paths = [
        "/home/user/.bash_history",
        "/home/user/.zsh_history",
        r"C:\Users\dev\AppData\Roaming\Microsoft\Windows\PowerShell\PSReadLine\ConsoleHost_history.txt",
        r"C:\Users\dev\NTUSER.DAT",
        r"C:\Windows\System32\config\SAM",
        r"C:\Windows\System32\config\SYSTEM",
    ];
    for p in paths {
        assert!(is_sensitive_path(Path::new(p)), "expected denied: {p}");
    }
}

#[test]
fn security_denylist_allows_normal_project_files() {
    let allowed = [
        "/repo/src/main.rs",
        "/repo/src/lib.rs",
        "/repo/README.md",
        "/repo/Cargo.toml",
        "/repo/config.toml",
        "/repo/src/history.rs",
        "/repo/src/system.rs",
        "/repo/src/cookies.ts",
        "/repo/src/auth.rs",
        "/repo/src/token.rs",
        "/repo/.docker/Dockerfile",
        "/repo/docs/guide.md",
        "/repo/tests/security_watch.rs",
    ];
    for p in allowed {
        assert!(!is_sensitive_path(Path::new(p)), "expected allowed: {p}");
    }
}

#[test]
fn security_policy_blocks_sensitive_files_inside_allowed_root() {
    let dir = tempdir().unwrap();
    let policy = SecurityPolicy::new(vec![dir.path().to_path_buf()]);

    let sensitive = dir.path().join("claude_desktop_config.json");
    std::fs::write(&sensitive, "{}").unwrap();
    assert!(policy.validate_path(&sensitive).is_err());

    let normal = dir.path().join("notes.md");
    std::fs::write(&normal, "hello").unwrap();
    assert!(policy.validate_path(&normal).is_ok());
}
