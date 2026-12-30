#![forbid(unsafe_code)]
//! Offline unit & integration tests for `bs_core::auth` and `bs_cli::auth_cli`.

use std::collections::HashMap;
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Mutex;

use bs_cli::auth_cli::{
    auth_error_envelope, format_auth_error_human, handle_auth_remove, handle_auth_set,
    handle_auth_status, handle_auth_verify, read_secret_from_sources,
};
use bs_core::auth::{
    ACCOUNT_HASH_HEX_LEN, AUTH_ENC_MAGIC, AuthConfig, AuthError, BURNER_WARNING,
    ChaCha20Poly1305Cipher, CipherBackend, DefaultUnavailableKeyring, KeyringBackend,
    MAX_SECRET_BYTES, PLAINTEXT_STORAGE_WARNING, SUPPORTED_AUTH_PLATFORMS, SecretString,
    SetAuthOptions, StorageMode, UnavailableCipher, account_hash, auth_status,
    encrypted_secret_path, generate_master_key, generate_nonce, hmac_sha256_hex,
    list_auth_statuses, metadata_path, normalize_platform, open_auth_enc, plaintext_secret_path,
    remove_auth, seal_auth_enc, set_auth, set_auth_encrypted, verify_auth_record, wipe_bytes,
};
use bs_core::paths::{resolve_auth_dir_from, resolve_models_dir_from};
use serde_json::Value;
use tempfile::TempDir;

#[derive(Default)]
struct MockKeyring {
    available: bool,
    entries: Mutex<HashMap<(String, String), String>>,
}

impl MockKeyring {
    fn available() -> Self {
        Self {
            available: true,
            entries: Mutex::new(HashMap::new()),
        }
    }
}

impl KeyringBackend for MockKeyring {
    fn is_available(&self) -> bool {
        self.available
    }

    fn store_secret(
        &self,
        service: &str,
        account: &str,
        secret: &SecretString,
    ) -> Result<(), AuthError> {
        if !self.available {
            return Err(AuthError::KeyringUnavailable("mock offline".to_string()));
        }
        let val = secret
            .expose_secret()
            .map_err(|e| AuthError::InvalidInput(e.to_string()))?
            .to_string();
        self.entries
            .lock()
            .expect("lock mock keyring")
            .insert((service.to_string(), account.to_string()), val);
        Ok(())
    }

    fn load_secret(&self, service: &str, account: &str) -> Result<Option<SecretString>, AuthError> {
        if !self.available {
            return Err(AuthError::KeyringUnavailable("mock offline".to_string()));
        }
        let guard = self.entries.lock().expect("lock mock keyring");
        Ok(guard
            .get(&(service.to_string(), account.to_string()))
            .cloned()
            .map(SecretString::new))
    }

    fn delete_secret(&self, service: &str, account: &str) -> Result<bool, AuthError> {
        if !self.available {
            return Err(AuthError::KeyringUnavailable("mock offline".to_string()));
        }
        Ok(self
            .entries
            .lock()
            .expect("lock mock keyring")
            .remove(&(service.to_string(), account.to_string()))
            .is_some())
    }
}

#[test]
fn supported_platforms_and_burner_warning() {
    assert_eq!(
        SUPPORTED_AUTH_PLATFORMS,
        &["x", "instagram", "linkedin", "facebook", "tiktok"]
    );
    let warn_lower = BURNER_WARNING.to_ascii_lowercase();
    assert!(warn_lower.contains("burner"));
    assert!(warn_lower.contains("terms of service"));

    assert_eq!(normalize_platform("X").unwrap(), "x");
    assert_eq!(normalize_platform("twitter").unwrap(), "x");
    assert_eq!(normalize_platform("insta").unwrap(), "instagram");
    assert_eq!(normalize_platform("LinkedIn").unwrap(), "linkedin");
    assert_eq!(normalize_platform("facebook").unwrap(), "facebook");
    assert_eq!(normalize_platform("tiktok").unwrap(), "tiktok");

    assert!(matches!(
        normalize_platform("youtube"),
        Err(AuthError::UnsupportedPlatform(_))
    ));
    assert!(matches!(
        normalize_platform("yt"),
        Err(AuthError::UnsupportedPlatform(_))
    ));
    assert!(matches!(
        normalize_platform("../x"),
        Err(AuthError::UnsupportedPlatform(_))
    ));
}

#[test]
fn hmac_sha256_matches_rfc_4231_vectors() {
    // Test Case 1
    let key1 = vec![0x0bu8; 20];
    assert_eq!(
        hmac_sha256_hex(&key1, b"Hi There"),
        "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
    );

    // Test Case 2
    assert_eq!(
        hmac_sha256_hex(b"Jefe", b"what do ya want for nothing?"),
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );

    // Test Case 3
    let key3 = vec![0xaau8; 20];
    let data3 = vec![0xddu8; 50];
    assert_eq!(
        hmac_sha256_hex(&key3, &data3),
        "773ea91e36800e46854db8ebd09181a72959098b3ef8c122d9635514ced565fe"
    );

    // Test Case 4
    let key4: Vec<u8> = (1u8..=25u8).collect();
    let data4 = vec![0xcdu8; 50];
    assert_eq!(
        hmac_sha256_hex(&key4, &data4),
        "82558a389a443c0ea4cc819899f2083a85f0faa3e578f8077a2e3ff46729665b"
    );

    // Test Case 6 (key longer than 64-byte block size)
    let key6 = vec![0xaau8; 131];
    assert_eq!(
        hmac_sha256_hex(
            &key6,
            b"Test Using Larger Than Block-Size Key - Hash Key First"
        ),
        "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
    );

    // Test Case 7 (both key and message longer than 64-byte block size)
    assert_eq!(
        hmac_sha256_hex(
            &key6,
            b"This is a test using a larger than block-size key and a larger than block-size data. The key needs to be hashed before being used by the HMAC algorithm."
        ),
        "9b09ffa71b942fcb27635fbcd5b0e944bfdc63644f0713938a7f51535c3a35e2"
    );
}

#[test]
fn account_hash_and_secret_redaction() {
    let raw = "auth_token=super_secret_cookie_value_999";
    let secret = SecretString::new(raw);
    assert_eq!(format!("{secret:?}"), "[REDACTED]");
    assert_eq!(format!("{secret}"), "[REDACTED]");

    let hash_a = account_hash(secret.as_bytes());
    let hash_b = account_hash(raw.as_bytes());
    assert_eq!(hash_a, hash_b);
    assert_eq!(hash_a.len(), ACCOUNT_HASH_HEX_LEN);
    assert!(
        hash_a
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    );
    assert!(!hash_a.contains("super_secret"));

    let mut scratch = b"sensitive-bytes".to_vec();
    wipe_bytes(&mut scratch);
    assert!(scratch.iter().all(|&b| b == 0));

    let mut cleared = SecretString::new("clear-me");
    cleared.clear();
    assert!(cleared.is_empty());
}

#[test]
fn accept_tos_is_enforced_before_storage() {
    let dir = TempDir::new().expect("tempdir");
    let secret = SecretString::new("burner_cookie=abc123");
    let keyring = DefaultUnavailableKeyring;

    let err = set_auth(
        dir.path(),
        "x",
        &secret,
        SetAuthOptions {
            accept_tos: false,
            allow_plaintext_auth_file: true,
        },
        &keyring,
    )
    .expect_err("must reject missing --accept-tos");

    assert!(matches!(err, AuthError::TosNotAccepted { .. }));
    assert_eq!(err.code(), "TOS_NOT_ACCEPTED");
    assert!(!metadata_path(dir.path(), "x").exists());
    assert!(!plaintext_secret_path(dir.path(), "x").exists());

    let env = auth_error_envelope(&err);
    assert_eq!(env.error.code, "TOS_NOT_ACCEPTED");
    assert!(!env.error.retryable);
    assert!(env.error.hint.to_ascii_lowercase().contains("burner"));
}

#[test]
fn fails_closed_with_keyring_unavailable_by_default() {
    let dir = TempDir::new().expect("tempdir");
    let secret = SecretString::new("sessionid=never_write_this_secret");
    let keyring = DefaultUnavailableKeyring;

    let err = handle_auth_set(
        dir.path(),
        "instagram",
        &secret,
        true,
        false,
        true,
        &keyring,
    )
    .expect_err("must fail closed without keyring");

    assert!(matches!(err, AuthError::KeyringUnavailable(_)));
    assert_eq!(err.code(), "KEYRING_UNAVAILABLE");
    assert!(!metadata_path(dir.path(), "instagram").exists());
    assert!(!plaintext_secret_path(dir.path(), "instagram").exists());

    let env = auth_error_envelope(&err);
    let val = env.to_json_value();
    assert_eq!(val["error"]["code"], "KEYRING_UNAVAILABLE");
    assert_eq!(val["error"]["retryable"], false);
    assert!(
        val["error"]["hint"]
            .as_str()
            .expect("hint")
            .contains("--allow-plaintext-auth-file")
    );
    assert!(!env.to_json_string().contains("never_write_this_secret"));

    let human = format_auth_error_human(&err);
    assert!(human.contains("KEYRING_UNAVAILABLE"));
    assert!(human.contains("hint:"));
}

#[test]
fn plaintext_fallback_round_trip_and_zero_secret_leaks() {
    let dir = TempDir::new().expect("tempdir");
    let raw_secret = "li_at=ULTRA_SECRET_LINKEDIN_COOKIE_VALUE_42";
    let secret = SecretString::new(raw_secret);
    let keyring = DefaultUnavailableKeyring;

    // set
    let set_json = handle_auth_set(dir.path(), "linkedin", &secret, true, true, true, &keyring)
        .expect("plaintext opt-in should succeed");
    assert!(!set_json.contains(raw_secret));
    let set_val: Value = serde_json::from_str(&set_json).expect("valid set json");
    assert_eq!(set_val["platform"], "linkedin");
    assert_eq!(set_val["configured"], true);
    assert_eq!(set_val["storage_mode"], "plaintext_file");
    assert_eq!(set_val["account_hash"], account_hash(raw_secret.as_bytes()));
    assert_eq!(set_val["warning"], BURNER_WARNING);
    assert!(
        set_val["storage_warning"]
            .as_str()
            .expect("storage_warning")
            .contains("plaintext local file")
    );
    assert!(PLAINTEXT_STORAGE_WARNING.contains("plaintext"));

    // Confirm metadata file on disk contains zero raw secret bytes.
    let meta_raw =
        fs::read_to_string(metadata_path(dir.path(), "linkedin")).expect("read metadata");
    assert!(!meta_raw.contains(raw_secret));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(plaintext_secret_path(dir.path(), "linkedin"))
            .expect("secret metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }

    // status (single + list + Debug)
    let status_struct = auth_status(dir.path(), "linkedin").expect("status struct");
    assert!(!format!("{status_struct:?}").contains(raw_secret));
    assert!(status_struct.configured);
    assert_eq!(status_struct.storage_mode, StorageMode::PlaintextFile);

    let status_json = handle_auth_status(dir.path(), Some("linkedin"), true).expect("status json");
    assert!(!status_json.contains(raw_secret));
    let status_val: Value = serde_json::from_str(&status_json).expect("valid status json");
    assert_eq!(status_val["platform"], "linkedin");
    assert_eq!(status_val["configured"], true);
    assert_eq!(status_val["account_hash"], set_val["account_hash"]);
    assert_eq!(status_val["storage_mode"], "plaintext_file");
    assert_eq!(status_val["warning"], BURNER_WARNING);

    let all_statuses = list_auth_statuses(dir.path());
    assert_eq!(all_statuses.len(), SUPPORTED_AUTH_PLATFORMS.len());
    assert!(!format!("{all_statuses:?}").contains(raw_secret));

    // verify
    let verify_json =
        handle_auth_verify(dir.path(), "linkedin", true, &keyring).expect("verify ok");
    assert!(!verify_json.contains(raw_secret));
    let verify_val: Value = serde_json::from_str(&verify_json).expect("valid verify json");
    assert_eq!(verify_val["valid"], true);
    assert_eq!(verify_val["storage_mode"], "plaintext_file");

    // remove
    let remove_json =
        handle_auth_remove(dir.path(), "linkedin", true, &keyring).expect("remove ok");
    let remove_val: Value = serde_json::from_str(&remove_json).expect("valid remove json");
    assert_eq!(remove_val["removed"], true);
    assert_eq!(remove_val["removed_metadata"], true);
    assert_eq!(remove_val["removed_plaintext_file"], true);
    assert!(!metadata_path(dir.path(), "linkedin").exists());
    assert!(!plaintext_secret_path(dir.path(), "linkedin").exists());

    // post-remove status
    let after = auth_status(dir.path(), "linkedin").expect("after remove status");
    assert!(!after.configured);
    assert_eq!(after.storage_mode, StorageMode::None);
    assert_eq!(after.account_hash, None);
}

#[test]
fn verify_detects_tampered_secret_and_tampered_metadata() {
    let dir = TempDir::new().expect("tempdir");
    let keyring = DefaultUnavailableKeyring;
    let secret = SecretString::new("tiktok_session=orig_value");

    set_auth(
        dir.path(),
        "tiktok",
        &secret,
        SetAuthOptions {
            accept_tos: true,
            allow_plaintext_auth_file: true,
        },
        &keyring,
    )
    .expect("set ok");

    // Tamper with plaintext secret file.
    fs::write(
        plaintext_secret_path(dir.path(), "tiktok"),
        b"tampered_value",
    )
    .expect("overwrite secret");
    let err = verify_auth_record(dir.path(), "tiktok", &keyring).expect_err("must detect tamper");
    assert!(matches!(err, AuthError::VerificationFailed { .. }));

    // Restore secret and tamper with metadata account_hash.
    fs::write(
        plaintext_secret_path(dir.path(), "tiktok"),
        b"tiktok_session=orig_value",
    )
    .expect("restore secret");
    let mut meta: Value = serde_json::from_str(
        &fs::read_to_string(metadata_path(dir.path(), "tiktok")).expect("read meta"),
    )
    .expect("parse meta");
    meta["account_hash"] = Value::String("0000000000000000".to_string());
    fs::write(
        metadata_path(dir.path(), "tiktok"),
        serde_json::to_vec(&meta).expect("encode meta"),
    )
    .expect("write tampered meta");
    let err = verify_auth_record(dir.path(), "tiktok", &keyring).expect_err("must detect mac fail");
    assert!(matches!(err, AuthError::VerificationFailed { .. }));
}

#[test]
fn mock_keyring_backend_round_trip_and_fail_closed_verify() {
    let dir = TempDir::new().expect("tempdir");
    let secret_raw = "c_user=1234;xs=secret_fb_cookie";
    let secret = SecretString::new(secret_raw);

    // Seed a stale plaintext file first; switching to active keyring should wipe it.
    let stale_keyring = DefaultUnavailableKeyring;
    set_auth(
        dir.path(),
        "facebook",
        &secret,
        SetAuthOptions {
            accept_tos: true,
            allow_plaintext_auth_file: true,
        },
        &stale_keyring,
    )
    .expect("seed plaintext");
    assert!(plaintext_secret_path(dir.path(), "facebook").exists());

    let keyring = MockKeyring::available();
    let status = set_auth(
        dir.path(),
        "facebook",
        &secret,
        SetAuthOptions {
            accept_tos: true,
            allow_plaintext_auth_file: false,
        },
        &keyring,
    )
    .expect("keyring set ok");
    assert_eq!(status.storage_mode, StorageMode::Keyring);
    assert!(status.storage_warning.is_none());
    assert!(!plaintext_secret_path(dir.path(), "facebook").exists());

    let verified = verify_auth_record(dir.path(), "facebook", &keyring).expect("keyring verify ok");
    assert!(verified.valid);
    assert_eq!(verified.storage_mode, StorageMode::Keyring);

    // If keyring disappears later, verify fails closed with KEYRING_UNAVAILABLE.
    let offline = DefaultUnavailableKeyring;
    let err = verify_auth_record(dir.path(), "facebook", &offline)
        .expect_err("must fail closed when keyring disappears");
    assert!(matches!(err, AuthError::KeyringUnavailable(_)));

    let removed = remove_auth(dir.path(), "facebook", &keyring).expect("keyring remove ok");
    assert!(removed.removed);
    assert!(removed.removed_keyring_entry);
    assert!(removed.removed_metadata);
}

#[test]
fn read_secret_from_sources_handles_stdin_env_and_validation() {
    // --stdin trims trailing CRLF
    let s = read_secret_from_sources(true, None, Cursor::new(b"token_xyz\r\n"), |_| None)
        .expect("stdin ok");
    assert_eq!(s.expose_secret().unwrap(), "token_xyz");

    // --from-env via injected lookup (no unsafe set_var in Edition 2024)
    let s = read_secret_from_sources(false, Some("BS_TEST_TOKEN"), Cursor::new(b""), |k| {
        (k == "BS_TEST_TOKEN").then(|| "env_secret_123".to_string())
    })
    .expect("env ok");
    assert_eq!(s.expose_secret().unwrap(), "env_secret_123");

    // Mutually exclusive
    assert!(matches!(
        read_secret_from_sources(true, Some("VAR"), Cursor::new(b"x"), |_| Some("y".into())),
        Err(AuthError::InvalidInput(_))
    ));

    // Neither provided
    assert!(matches!(
        read_secret_from_sources(false, None, Cursor::new(b""), |_| None),
        Err(AuthError::InvalidInput(_))
    ));

    // Empty stdin
    assert!(matches!(
        read_secret_from_sources(true, None, Cursor::new(b"   \r\n"), |_| None),
        Err(AuthError::EmptyCredential)
    ));

    // Oversized stdin
    let huge = vec![b'a'; MAX_SECRET_BYTES + 1];
    assert!(matches!(
        read_secret_from_sources(true, None, Cursor::new(huge), |_| None),
        Err(AuthError::CredentialTooLarge { .. })
    ));

    // UnavailableCipher trait contract
    let cipher = UnavailableCipher;
    assert_eq!(cipher.name(), "unavailable");
    assert!(matches!(
        cipher.encrypt(b"k", b"n", b"pt", b"aad"),
        Err(AuthError::CipherError(_))
    ));
    assert!(matches!(
        cipher.decrypt(b"k", b"n", b"ct", b"aad"),
        Err(AuthError::CipherError(_))
    ));
}

#[test]
fn chacha20poly1305_aead_roundtrip_and_tamper_fails() {
    let cipher = ChaCha20Poly1305Cipher;
    assert_eq!(cipher.name(), "chacha20poly1305");
    let key = generate_master_key().expect("master key");
    let nonce = generate_nonce().expect("nonce");
    let pt = b"auth_token=chacha_roundtrip_secret_99";
    let aad = b"beast-search:test:v1";

    let mut ct = cipher.encrypt(&key[..], &nonce, pt, aad).expect("encrypt");
    assert_ne!(ct.as_slice(), pt);
    assert_eq!(cipher.decrypt(&key[..], &nonce, &ct, aad).unwrap(), pt);

    // Flip a bit in the ciphertext / tag -> must fail authentication
    let last = ct.len() - 1;
    ct[last] ^= 0x01;
    assert!(matches!(
        cipher.decrypt(&key[..], &nonce, &ct, aad),
        Err(AuthError::CipherError(_))
    ));
}

#[test]
fn encrypted_file_mode_roundtrip_tamper_and_remove() {
    let dir = TempDir::new().expect("tempdir");
    let keyring = MockKeyring::available();
    let cipher = ChaCha20Poly1305Cipher;
    let raw_secret = "x_session=ENCRYPTED_AT_REST_SECRET_777";
    let secret = SecretString::new(raw_secret);

    let status = set_auth_encrypted(
        dir.path(),
        "x",
        &secret,
        SetAuthOptions {
            accept_tos: true,
            allow_plaintext_auth_file: false,
        },
        &keyring,
        &cipher,
    )
    .expect("encrypted set ok");
    assert_eq!(status.storage_mode, StorageMode::EncryptedFile);
    assert!(status.storage_warning.is_none());

    let enc_path = encrypted_secret_path(dir.path(), "x");
    assert!(enc_path.is_file());
    let mut blob = fs::read(&enc_path).expect("read auth.enc");
    assert_eq!(&blob[..4], AUTH_ENC_MAGIC);
    // Raw secret must never appear inside auth.enc or metadata JSON
    assert!(
        !blob
            .windows(raw_secret.len())
            .any(|w| w == raw_secret.as_bytes())
    );
    let meta_raw = fs::read_to_string(metadata_path(dir.path(), "x")).expect("read meta");
    assert!(!meta_raw.contains(raw_secret));

    let verified = verify_auth_record(dir.path(), "x", &keyring).expect("verify ok");
    assert!(verified.valid);
    assert_eq!(verified.storage_mode, StorageMode::EncryptedFile);

    // Tamper with auth.enc -> verify must fail
    let last = blob.len() - 1;
    blob[last] ^= 0xff;
    fs::write(&enc_path, &blob).expect("write tampered");
    assert!(matches!(
        verify_auth_record(dir.path(), "x", &keyring),
        Err(AuthError::CipherError(_))
    ));

    // Envelope AAD binds platform name
    let key = generate_master_key().expect("key");
    let sealed = seal_auth_enc(&key, "x", &secret, &cipher).expect("seal");
    assert!(matches!(
        open_auth_enc(&key, "instagram", &sealed, &cipher),
        Err(AuthError::CipherError(_))
    ));

    // Remove deletes auth.enc and metadata
    let removed = remove_auth(dir.path(), "x", &keyring).expect("remove ok");
    assert!(removed.removed);
    assert!(removed.removed_metadata);
    assert!(removed.removed_plaintext_file);
    assert!(!enc_path.exists());
    assert!(!metadata_path(dir.path(), "x").exists());
}

#[test]
fn auth_config_debug_redacts_secret_and_master_key() {
    let raw_secret = "DO_NOT_EXPOSE_THIS_CREDENTIAL_4242";
    let key = generate_master_key().expect("master key");
    let key_needle = format!("{}, {}, {}, {}", key[0], key[1], key[2], key[3]);
    let cfg = AuthConfig {
        platform: "linkedin".to_string(),
        auth_dir: PathBuf::from("/tmp/auth"),
        storage_mode: StorageMode::EncryptedFile,
        accept_tos: true,
        allow_plaintext_auth_file: false,
        secret: Some(SecretString::new(raw_secret)),
        master_key: Some(key),
    };
    let rendered = format!("{cfg:?}");
    assert!(!rendered.contains(raw_secret));
    assert!(!rendered.contains(&key_needle));
    assert!(rendered.contains("[REDACTED]"));
}

#[test]
fn canonical_paths_helpers_match_w05_w14_contract() {
    assert_eq!(
        resolve_models_dir_from(
            "linux",
            Some("/bs/cache"),
            Some("/xdg/cache"),
            None,
            Some("/home/u")
        ),
        PathBuf::from("/bs/cache").join("models")
    );
    assert_eq!(
        resolve_models_dir_from("linux", None, Some("/xdg/cache"), None, Some("/home/u")),
        PathBuf::from("/xdg/cache")
            .join("beast-search")
            .join("models")
    );
    assert_eq!(
        resolve_auth_dir_from(None, Some("/home/u")),
        PathBuf::from("/home/u").join(".beast-search").join("auth")
    );
}
