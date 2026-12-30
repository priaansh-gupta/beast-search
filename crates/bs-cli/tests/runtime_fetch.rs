#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use bs_cli::runtime_fetch::{
    CURRENT_POINTER_FILE, CurrentAssetPointer, Ed25519ManifestVerifier, RUNTIME_FETCH_NOTICE,
    RuntimeAssetEntry, RuntimeFetchOptions, asset_version_dir, current_pointer_path,
    fetch_manifest_assets_with_env, fetch_runtime_asset, is_asset_fetch_enabled,
    read_current_pointer, resolve_models_cache_dir_from, should_emit_fetch_notice,
    should_emit_fetch_notice_with_env, should_skip_runtime_fetch,
    should_skip_runtime_fetch_with_env, verify_ed25519_detached, verify_manifest_signature,
    write_current_pointer,
};
use bs_core::download_verify::sha256_file_hex;
use bs_core::error::{BeastError, Result};
use bs_core::local_runtime::{
    COMPACT_EXTRACT_ASSET_NAME, STATIC_EMBED_ASSET_NAME, probe_runtime_assets_status,
};
use bs_core::traits::{FetchRequest, FetchResponse, Fetcher};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier};

const DIGEST_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const DIGEST_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const TEST_SIGNING_SEED: [u8; 32] = [0x42; 32];
const OTHER_SIGNING_SEED: [u8; 32] = [0x99; 32];

struct CountingPanicFetcher {
    calls: AtomicUsize,
}

impl CountingPanicFetcher {
    const fn new() -> Self {
        Self {
            calls: AtomicUsize::new(0),
        }
    }

    fn call_count(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl Fetcher for CountingPanicFetcher {
    async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Err(BeastError::Config(format!(
            "unexpected network fetch in offline test for {}",
            req.url
        )))
    }
}

fn to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn block_on<F: std::future::Future>(fut: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime")
        .block_on(fut)
}

#[test]
fn cache_path_resolution_precedence_matches_bs_core_paths() {
    let cases = [
        (
            "linux",
            Some("/custom/bs-cache"),
            Some("/xdg/cache"),
            Some("C:\\Users\\dev\\AppData\\Local"),
            Some("/home/dev"),
            PathBuf::from("/custom/bs-cache").join("models"),
        ),
        (
            "linux",
            Some("   "),
            Some("/xdg/cache"),
            None,
            Some("/home/dev"),
            PathBuf::from("/xdg/cache")
                .join("beast-search")
                .join("models"),
        ),
        (
            "windows",
            None,
            None,
            Some("C:\\Users\\dev\\AppData\\Local"),
            Some("C:\\Users\\dev"),
            PathBuf::from("C:\\Users\\dev\\AppData\\Local")
                .join("beast-search")
                .join("models"),
        ),
        (
            "windows",
            None,
            None,
            None,
            Some("C:\\Users\\dev"),
            PathBuf::from("C:\\Users\\dev")
                .join("AppData")
                .join("Local")
                .join("beast-search")
                .join("models"),
        ),
        (
            "macos",
            None,
            None,
            None,
            Some("/Users/dev"),
            PathBuf::from("/Users/dev")
                .join("Library")
                .join("Caches")
                .join("beast-search")
                .join("models"),
        ),
        (
            "linux",
            None,
            None,
            None,
            Some("/home/dev"),
            PathBuf::from("/home/dev")
                .join(".cache")
                .join("beast-search")
                .join("models"),
        ),
    ];

    for (os, bs_cache, xdg_cache, local_app, home, expected) in cases {
        let via_fetch = resolve_models_cache_dir_from(os, bs_cache, xdg_cache, local_app, home);
        let via_core =
            bs_core::paths::resolve_models_dir_from(os, bs_cache, xdg_cache, local_app, home);
        assert_eq!(via_fetch, expected);
        assert_eq!(via_fetch, via_core);
    }
}

#[test]
fn skip_logic_respects_flags_bs_offline_and_ci_env() {
    assert!(!should_skip_runtime_fetch(false, false, None));
    assert!(!should_skip_runtime_fetch(false, false, Some("")));
    assert!(!should_skip_runtime_fetch(false, false, Some("0")));
    assert!(!should_skip_runtime_fetch(false, false, Some("false")));

    assert!(should_skip_runtime_fetch(true, false, None));
    assert!(should_skip_runtime_fetch(false, true, None));
    assert!(should_skip_runtime_fetch(false, false, Some("1")));
    assert!(should_skip_runtime_fetch(false, false, Some("true")));
    assert!(should_skip_runtime_fetch(false, false, Some("TRUE")));
    assert!(should_skip_runtime_fetch(false, false, Some("yes")));
    assert!(should_skip_runtime_fetch(false, false, Some("on")));

    // BS_OFFLINE truthy and falsy values.
    assert!(!should_skip_runtime_fetch_with_env(
        false, false, None, None
    ));
    assert!(!should_skip_runtime_fetch_with_env(
        false,
        false,
        Some("0"),
        None
    ));
    assert!(!should_skip_runtime_fetch_with_env(
        false,
        false,
        Some("false"),
        None
    ));
    for truthy in ["1", "true", "TRUE", "yes", "Yes", "on", " ON "] {
        assert!(
            should_skip_runtime_fetch_with_env(false, false, Some(truthy), None),
            "expected BS_OFFLINE={truthy:?} to skip fetch"
        );
    }
}

#[test]
fn quiet_notice_suppression_rules() {
    assert_eq!(
        RUNTIME_FETCH_NOTICE,
        "Fetching local runtime assets (~30 MB)..."
    );
    assert!(should_emit_fetch_notice(false, false, None, true));
    assert!(should_emit_fetch_notice(false, false, Some("0"), true));

    assert!(!should_emit_fetch_notice(true, false, None, true));
    assert!(!should_emit_fetch_notice(false, true, None, true));
    assert!(!should_emit_fetch_notice(false, false, Some("1"), true));
    assert!(!should_emit_fetch_notice(false, false, Some("true"), true));
    assert!(!should_emit_fetch_notice(false, false, None, false));

    for truthy in ["1", "true", "yes", "on"] {
        assert!(!should_emit_fetch_notice_with_env(
            false,
            false,
            Some(truthy),
            None,
            true
        ));
    }
}

#[test]
fn ed25519_detached_manifest_verification_accepts_valid_and_rejects_tampered_or_unknown() {
    let manifest = br#"{"version":"0.5.0","assets":[{"name":"static-embed","filename":"model.safetensors","url":"https://huggingface.co/minishlab/potion-base-8M/resolve/main/model.safetensors","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}]}"#;
    let signing_key = SigningKey::from_bytes(&TEST_SIGNING_SEED);
    let verifying_key = signing_key.verifying_key();
    let pub_bytes = verifying_key.to_bytes();
    let pub_hex = to_hex(&pub_bytes);

    let sig: Signature = signing_key.sign(manifest);
    let sig_bytes = sig.to_bytes();

    let verifier = Ed25519ManifestVerifier::from_public_key_bytes(&pub_bytes).expect("valid key");
    let hex_verifier =
        Ed25519ManifestVerifier::from_public_key_hex(&pub_hex).expect("valid hex key");

    // Valid signature accepted via trait, helper, and verify_manifest_signature.
    assert!(Verifier::verify(&verifier, manifest, &sig).is_ok());
    assert!(verify_ed25519_detached(&pub_bytes, manifest, &sig_bytes).is_ok());
    assert!(verify_manifest_signature(manifest, Some(&sig_bytes), true, Some(&verifier)).is_ok());
    assert!(
        verify_manifest_signature(manifest, Some(&sig_bytes), true, Some(&hex_verifier)).is_ok()
    );

    // Optional signature omitted when not required -> allowed.
    assert!(verify_manifest_signature(manifest, None, false, None).is_ok());

    // Required signature missing -> fail closed.
    assert!(verify_manifest_signature(manifest, None, true, Some(&verifier)).is_err());

    // No trusted key configured -> fail closed even if a signature is supplied.
    assert!(verify_manifest_signature(manifest, Some(&sig_bytes), true, None).is_err());
    assert!(verify_manifest_signature(manifest, Some(&sig_bytes), false, None).is_err());

    // Tampered manifest rejected.
    let mut tampered_manifest = manifest.to_vec();
    tampered_manifest[12] ^= 0x01;
    assert!(
        verify_manifest_signature(&tampered_manifest, Some(&sig_bytes), true, Some(&verifier))
            .is_err()
    );

    // Tampered signature rejected.
    let mut tampered_sig = sig_bytes;
    tampered_sig[0] ^= 0x80;
    assert!(
        verify_manifest_signature(manifest, Some(&tampered_sig), true, Some(&verifier)).is_err()
    );

    // Truncated / empty / oversized signatures rejected.
    assert!(verify_manifest_signature(manifest, Some(&[]), true, Some(&verifier)).is_err());
    assert!(
        verify_manifest_signature(manifest, Some(&sig_bytes[..32]), true, Some(&verifier)).is_err()
    );
    let mut too_long = sig_bytes.to_vec();
    too_long.push(0);
    assert!(verify_manifest_signature(manifest, Some(&too_long), true, Some(&verifier)).is_err());

    // Signature from an unknown key rejected.
    let unknown_key = SigningKey::from_bytes(&OTHER_SIGNING_SEED);
    let unknown_sig = unknown_key.sign(manifest).to_bytes();
    assert!(
        verify_manifest_signature(manifest, Some(&unknown_sig), true, Some(&verifier)).is_err()
    );

    // Weak / small-order identity public key rejected.
    let mut identity = [0u8; 32];
    identity[0] = 1;
    assert!(Ed25519ManifestVerifier::from_public_key_bytes(&identity).is_err());
    assert!(Ed25519ManifestVerifier::from_public_key_hex("deadbeef").is_err());
}

#[test]
fn debug_formatting_redacts_trusted_public_key_bytes() {
    let signing_key = SigningKey::from_bytes(&TEST_SIGNING_SEED);
    let pub_bytes = signing_key.verifying_key().to_bytes();
    let full_hex = to_hex(&pub_bytes);

    let verifier = Ed25519ManifestVerifier::from_public_key_bytes(&pub_bytes).expect("valid key");
    let verifier_dbg = format!("{verifier:?}");
    assert!(verifier_dbg.contains("[REDACTED]"));
    assert!(!verifier_dbg.contains(&full_hex));

    let opts = RuntimeFetchOptions {
        trusted_public_key: Some(pub_bytes),
        ..RuntimeFetchOptions::default()
    };
    let opts_dbg = format!("{opts:?}");
    assert!(opts_dbg.contains("[REDACTED]"));
    assert!(!opts_dbg.contains(&full_hex));
}

#[test]
fn bs_offline_env_skips_manifest_fetch_with_zero_network_calls() {
    let dir = tempfile::tempdir().expect("tempdir");
    let models_dir = dir.path().join("models");
    let manifest = br#"{"version":"0.5.0","assets":[{"name":"static-embed","filename":"model.safetensors","url":"https://huggingface.co/minishlab/potion-base-8M/resolve/main/model.safetensors","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}]}"#;
    let fetcher = CountingPanicFetcher::new();
    let opts = RuntimeFetchOptions {
        models_dir: models_dir.clone(),
        require_signature: true,
        ..RuntimeFetchOptions::default()
    };

    for truthy in ["1", "true", "yes", "on"] {
        let fetched = block_on(fetch_manifest_assets_with_env(
            manifest,
            None,
            None,
            &opts,
            &fetcher,
            Some(truthy),
            None,
        ))
        .expect("BS_OFFLINE skips cleanly without signature error or network");
        assert!(fetched.is_empty());
    }
    assert_eq!(fetcher.call_count(), 0);
    assert!(!models_dir.exists());
}

#[test]
fn atomic_current_pointer_swap_and_layout() {
    let dir = tempfile::tempdir().expect("tempdir");
    let models_dir = dir.path().join("models");

    assert_eq!(
        current_pointer_path(&models_dir, "core").unwrap(),
        models_dir.join("core").join(CURRENT_POINTER_FILE)
    );
    assert_eq!(
        asset_version_dir(&models_dir, "core", &DIGEST_A.to_ascii_uppercase()).unwrap(),
        models_dir.join("core").join(DIGEST_A)
    );
    assert!(read_current_pointer(&models_dir, "core").unwrap().is_none());

    let first = CurrentAssetPointer {
        asset: "core".into(),
        version: "1.0.0".into(),
        sha256: DIGEST_A.to_ascii_uppercase(),
        filename: "bundle.bin".into(),
        path: models_dir.join("core").join(DIGEST_A).join("bundle.bin"),
        source_url: "https://example.com/core-1.bin".into(),
        etag: Some("\"v1\"".into()),
    };
    let pointer_path = write_current_pointer(&models_dir, &first).unwrap();
    assert!(pointer_path.is_file());

    let loaded_first = read_current_pointer(&models_dir, "core")
        .unwrap()
        .expect("pointer present");
    assert_eq!(loaded_first.sha256, DIGEST_A);
    assert_eq!(loaded_first.version, "1.0.0");

    let second = CurrentAssetPointer {
        asset: "core".into(),
        version: "1.1.0".into(),
        sha256: DIGEST_B.into(),
        filename: "bundle.bin".into(),
        path: models_dir.join("core").join(DIGEST_B).join("bundle.bin"),
        source_url: "https://example.com/core-2.bin".into(),
        etag: Some("\"v2\"".into()),
    };
    write_current_pointer(&models_dir, &second).unwrap();

    let loaded_second = read_current_pointer(&models_dir, "core")
        .unwrap()
        .expect("pointer present");
    assert_eq!(loaded_second.sha256, DIGEST_B);
    assert_eq!(loaded_second.version, "1.1.0");
    assert_eq!(loaded_second.etag.as_deref(), Some("\"v2\""));

    let entries: Vec<_> = std::fs::read_dir(models_dir.join("core"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(entries, vec![CURRENT_POINTER_FILE.to_string()]);

    assert!(asset_version_dir(&models_dir, "../escape", DIGEST_A).is_err());
    assert!(current_pointer_path(&models_dir, "a/b").is_err());
    let mut bad = second;
    bad.filename = "../evil.bin".into();
    assert!(write_current_pointer(&models_dir, &bad).is_err());
}

#[test]
fn current_json_reconciles_one_to_one_with_probe_runtime_assets_status() {
    let dir = tempfile::tempdir().expect("tempdir");
    let models_dir = dir.path().join("models");

    // Empty/nonexistent models dir reports honest unready state.
    let empty = probe_runtime_assets_status(&models_dir);
    assert!(!empty.ready);
    assert!(!empty.static_embed_ready);
    assert!(!empty.compact_extract_ready);
    assert!(empty.last_error.is_none());

    // Pre-populate verified static-embed asset on disk matching its SHA-256.
    let payload = b"static-embed-verified-test-payload";
    let tmp_file = dir.path().join("seed.bin");
    std::fs::write(&tmp_file, payload).expect("write seed");
    let real_sha = sha256_file_hex(&tmp_file).expect("hash seed");

    let version_dir = asset_version_dir(&models_dir, STATIC_EMBED_ASSET_NAME, &real_sha).unwrap();
    std::fs::create_dir_all(&version_dir).expect("mkdir version dir");
    let asset_file = version_dir.join("model.safetensors");
    std::fs::write(&asset_file, payload).expect("write asset file");

    let entry = RuntimeAssetEntry {
        name: STATIC_EMBED_ASSET_NAME.into(),
        filename: "model.safetensors".into(),
        url: "https://huggingface.co/minishlab/potion-base-8M/resolve/main/model.safetensors"
            .into(),
        mirrors: vec![],
        sha256: real_sha.clone(),
        max_bytes: None,
    };
    let manifest_json = serde_json::json!({
        "version": "0.5.0",
        "assets": [entry],
    });
    let manifest_bytes = serde_json::to_vec(&manifest_json).unwrap();
    let signing_key = SigningKey::from_bytes(&TEST_SIGNING_SEED);
    let sig_bytes = signing_key.sign(&manifest_bytes).to_bytes();

    let fetcher = CountingPanicFetcher::new();
    let opts = RuntimeFetchOptions {
        models_dir: models_dir.clone(),
        require_signature: true,
        trusted_public_key: Some(signing_key.verifying_key().to_bytes()),
        quiet: true,
        ..RuntimeFetchOptions::default()
    };

    // Cached SHA-verified asset is reused with zero network calls and writes current.json.
    let pointers = block_on(fetch_manifest_assets_with_env(
        &manifest_bytes,
        Some(&sig_bytes),
        None,
        &opts,
        &fetcher,
        None,
        None,
    ))
    .expect("verified cached asset activates");
    assert_eq!(fetcher.call_count(), 0);
    assert_eq!(pointers.len(), 1);
    assert_eq!(pointers[0].asset, STATIC_EMBED_ASSET_NAME);
    assert_eq!(pointers[0].sha256, real_sha);

    let status = probe_runtime_assets_status(&models_dir);
    assert!(status.ready);
    assert!(status.static_embed_ready);
    assert!(!status.compact_extract_ready);
    assert_eq!(status.version, "0.5.0");
    assert!(status.bytes >= payload.len() as u64);
    assert!(status.last_error.is_none());

    // Removing the active file causes probe_runtime_assets_status to report broken pointer.
    std::fs::remove_file(&asset_file).expect("remove asset file");
    let broken = probe_runtime_assets_status(&models_dir);
    assert!(!broken.ready);
    assert!(!broken.static_embed_ready);
    assert!(broken.last_error.is_some());

    // Tampered current.json filename (path traversal) fails closed in status probe.
    let pointer_path = current_pointer_path(&models_dir, STATIC_EMBED_ASSET_NAME).unwrap();
    let bad_pointer = serde_json::json!({
        "asset": STATIC_EMBED_ASSET_NAME,
        "version": "0.5.0",
        "sha256": real_sha,
        "filename": "../escape.bin",
        "path": asset_file,
        "source_url": "https://example.com/model.safetensors"
    });
    std::fs::write(&pointer_path, bad_pointer.to_string()).expect("write bad pointer");
    let tampered = probe_runtime_assets_status(&models_dir);
    assert!(!tampered.ready);
    assert!(!tampered.static_embed_ready);
    assert!(tampered.last_error.is_some());
}

#[test]
fn compact_extract_no_go_is_skipped_cleanly_and_reported_not_ready() {
    assert!(!is_asset_fetch_enabled(COMPACT_EXTRACT_ASSET_NAME));
    assert!(!is_asset_fetch_enabled("compact_extract"));
    assert!(is_asset_fetch_enabled(STATIC_EMBED_ASSET_NAME));

    let dir = tempfile::tempdir().expect("tempdir");
    let models_dir = dir.path().join("models");
    let compact_entry = RuntimeAssetEntry {
        name: COMPACT_EXTRACT_ASSET_NAME.into(),
        filename: "needle3.cact".into(),
        url: "https://huggingface.co/Cactus-Compute/needle3/resolve/main/needle3.cact".into(),
        mirrors: vec![],
        sha256: DIGEST_A.into(),
        max_bytes: None,
    };
    let manifest_bytes = serde_json::to_vec(&serde_json::json!({
        "version": "0.5.0",
        "assets": [compact_entry],
    }))
    .unwrap();
    let signing_key = SigningKey::from_bytes(&TEST_SIGNING_SEED);
    let sig_bytes = signing_key.sign(&manifest_bytes).to_bytes();

    let fetcher = CountingPanicFetcher::new();
    let opts = RuntimeFetchOptions {
        models_dir: models_dir.clone(),
        require_signature: true,
        trusted_public_key: Some(signing_key.verifying_key().to_bytes()),
        quiet: true,
        ..RuntimeFetchOptions::default()
    };

    // Manifest containing only compact-extract skips cleanly with zero network calls.
    let fetched = block_on(fetch_manifest_assets_with_env(
        &manifest_bytes,
        Some(&sig_bytes),
        None,
        &opts,
        &fetcher,
        None,
        None,
    ))
    .expect("compact-extract NO-GO skips cleanly");
    assert!(fetched.is_empty());
    assert_eq!(fetcher.call_count(), 0);
    assert!(
        read_current_pointer(&models_dir, COMPACT_EXTRACT_ASSET_NAME)
            .unwrap()
            .is_none()
    );

    let status = probe_runtime_assets_status(&models_dir);
    assert!(!status.compact_extract_ready);
    assert!(!status.ready);
    assert!(status.last_error.is_none());

    // Direct single-asset fetch for compact-extract also refuses to download.
    let direct_err = block_on(fetch_runtime_asset(
        &compact_entry,
        "0.5.0",
        &models_dir,
        1024,
        &fetcher,
    ))
    .expect_err("direct compact-extract fetch must fail closed");
    assert!(direct_err.to_string().contains("disabled"));
    assert_eq!(fetcher.call_count(), 0);
}
