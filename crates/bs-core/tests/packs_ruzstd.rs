#![forbid(unsafe_code)]
//! Integration tests for pure-Rust `ruzstd` Tier-A pack loading, security guards,
//! and live verification of bundled `sources/packs_tier_a/*.zst` archives.

use std::fs;
use std::path::{Path, PathBuf};

use bs_core::download_verify::sha256_hex;
use bs_core::packs::{
    PackEntry, PackError, PackManifest, PackTier, TIER_A_MAX_COMPRESSED_BYTES,
    TIER_A_SPDX_ALLOWLIST, TierAPackIndex, TierAPackRecord, ZSTD_MAGIC, decode_zstd_pack_bytes,
    fetch_tier_b_pack, has_zstd_magic, is_allowed_tier_a_spdx, is_valid_pin,
    load_tier_a_pack_bytes, load_tier_a_pack_from_dir, parse_pack_manifest_toml,
    resolve_tier_a_dir, tier_b_cache_path, validate_pack_manifest, validate_tier_a_index,
    verify_tier_a_bundle_dir,
};
use ruzstd::encoding::{CompressionLevel, compress_to_vec};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn tier_a_dir() -> PathBuf {
    repo_root().join("sources").join("packs_tier_a")
}

#[test]
fn real_ruzstd_roundtrip_single_and_multiblock() {
    let small = br#"{"name":"beast-search","tier":"a","ok":true}"#;
    for level in [CompressionLevel::Fastest, CompressionLevel::Uncompressed] {
        let compressed = compress_to_vec(&small[..], level);
        assert!(has_zstd_magic(&compressed));
        assert_eq!(&compressed[..4], ZSTD_MAGIC);

        let sha = sha256_hex(&compressed);
        let decoded =
            decode_zstd_pack_bytes(&compressed, TIER_A_MAX_COMPRESSED_BYTES, 1024, Some(&sha))
                .expect("ruzstd decode must succeed");
        assert_eq!(decoded, small);
    }

    // Multi-block payload (> 256 KiB, spanning multiple 128 KiB Zstd blocks).
    let mut big = Vec::with_capacity(300_000);
    for i in 0..10_000u32 {
        big.extend_from_slice(format!("line-{i:05}-beast-search-ruzstd\n").as_bytes());
    }
    let big_zst = compress_to_vec(&big[..], CompressionLevel::Fastest);
    assert!(big_zst.len() < big.len());
    let big_decoded =
        load_tier_a_pack_bytes(&big_zst, TIER_A_MAX_COMPRESSED_BYTES).expect("decode multi-block");
    assert_eq!(big_decoded, big);

    // Multi-frame stream (two concatenated Zstd frames).
    let frame1 = compress_to_vec(&b"hello "[..], CompressionLevel::Fastest);
    let frame2 = compress_to_vec(&b"world!"[..], CompressionLevel::Fastest);
    let mut combined = Vec::with_capacity(frame1.len() + frame2.len());
    combined.extend_from_slice(&frame1);
    combined.extend_from_slice(&frame2);
    let joined =
        load_tier_a_pack_bytes(&combined, TIER_A_MAX_COMPRESSED_BYTES).expect("decode multi-frame");
    assert_eq!(joined, b"hello world!");
}

#[test]
fn rejects_non_zstd_magic_and_trailing_garbage() {
    for bad in [
        &b""[..],
        &b"\x28\xb5\x2f"[..],
        &b"BSPK\x01\x00\x00\x00\x00\x04test"[..],
        &b"{\"raw\":true}"[..],
        &b"\x1f\x8b\x08\x00gzip"[..],
    ] {
        let err = load_tier_a_pack_bytes(bad, TIER_A_MAX_COMPRESSED_BYTES)
            .expect_err("must reject magic");
        assert!(
            matches!(err, PackError::InvalidZstdMagic),
            "expected InvalidZstdMagic for {bad:?}, got {err:?}"
        );
    }

    let mut with_garbage = compress_to_vec(&b"valid"[..], CompressionLevel::Fastest);
    with_garbage.extend_from_slice(b"junk");
    let err = load_tier_a_pack_bytes(&with_garbage, TIER_A_MAX_COMPRESSED_BYTES)
        .expect_err("must reject trailing garbage");
    assert!(matches!(err, PackError::InvalidZstdMagic));
}

#[test]
fn rejects_decompression_bomb_and_compressed_size_cap() {
    let payload = vec![b'Z'; 512 * 1024];
    let zst = compress_to_vec(&payload[..], CompressionLevel::Fastest);
    assert!(zst.len() < 4096, "synthetic bomb must compress tightly");

    let err = decode_zstd_pack_bytes(&zst, TIER_A_MAX_COMPRESSED_BYTES, 1024, None)
        .expect_err("bomb must be rejected");
    assert!(matches!(err, PackError::DecompressionBomb { .. }));

    // Compressed byte cap rejection.
    let err = decode_zstd_pack_bytes(&zst, zst.len() - 1, 1024 * 1024, None)
        .expect_err("compressed cap must reject");
    assert!(matches!(err, PackError::TierACeilingExceeded { .. }));
}

#[test]
fn rejects_bad_sha256_and_tampered_payload() {
    let payload = b"integrity-check-payload-for-ruzstd";
    let zst = compress_to_vec(&payload[..], CompressionLevel::Fastest);
    let good_sha = sha256_hex(&zst);

    // Wrong digest rejected.
    let err = decode_zstd_pack_bytes(
        &zst,
        TIER_A_MAX_COMPRESSED_BYTES,
        4096,
        Some(&"a".repeat(64)),
    )
    .expect_err("wrong sha must fail");
    assert!(matches!(err, PackError::Sha256Mismatch { .. }));

    // Malformed digest rejected.
    let err = decode_zstd_pack_bytes(&zst, TIER_A_MAX_COMPRESSED_BYTES, 4096, Some("not-hex"))
        .expect_err("invalid sha hex must fail");
    assert!(matches!(err, PackError::Sha256Mismatch { .. }));

    // Flipped byte against valid SHA rejected.
    let mut tampered = zst;
    *tampered.last_mut().expect("non-empty") ^= 0x01;
    let err = decode_zstd_pack_bytes(
        &tampered,
        TIER_A_MAX_COMPRESSED_BYTES,
        4096,
        Some(&good_sha),
    )
    .expect_err("tampered payload must fail");
    assert!(matches!(err, PackError::Sha256Mismatch { .. }));
}

#[test]
fn enforces_spdx_pins_unsafe_paths_and_aggregate_ceiling() {
    for ok in TIER_A_SPDX_ALLOWLIST {
        assert!(is_allowed_tier_a_spdx(ok));
    }
    for bad in [
        "MIT",
        "Apache-2.0",
        "GPL-3.0-only",
        "LGPL-3.0",
        "CC-BY-4.0",
        "NOASSERTION",
    ] {
        assert!(!is_allowed_tier_a_spdx(bad));
    }

    assert!(is_valid_pin(
        "mnfst/awesome-free-llm-apis@6e244868c39cc2b2bad6006959caa4f32472a2fc"
    ));
    assert!(!is_valid_pin(
        "mnfst/awesome-free-llm-apis@0000000000000000000000000000000000000000"
    ));
    assert!(!is_valid_pin(
        "placeholder/startup-launch-list@baab1a636451433e20eb93a53d324dfa41ffe3d8"
    ));

    // Unsafe traversal filename in index rejected.
    let bad_index = TierAPackIndex {
        index_version: 1,
        tier_a_max_compressed_bytes: TIER_A_MAX_COMPRESSED_BYTES,
        packs: vec![TierAPackRecord {
            id: "escape".to_string(),
            file: "../escape.zst".to_string(),
            spdx: "CC0-1.0".to_string(),
            pin: "owner/repo@0123456789abcdef0123456789abcdef01234567".to_string(),
            domain: "docs".to_string(),
            compressed_bytes: 100,
            compressed_sha256: "a".repeat(64),
            decompressed_bytes: 200,
            decompressed_sha256: "b".repeat(64),
            format: Some("json".to_string()),
        }],
    };
    assert!(matches!(
        validate_tier_a_index(&bad_index),
        Err(PackError::UnsafeBundlePath { .. })
    ));

    // Disallowed SPDX in index rejected.
    let bad_spdx_index = TierAPackIndex {
        index_version: 1,
        tier_a_max_compressed_bytes: TIER_A_MAX_COMPRESSED_BYTES,
        packs: vec![TierAPackRecord {
            id: "bad-spdx".to_string(),
            file: "bad.zst".to_string(),
            spdx: "MIT".to_string(),
            pin: "owner/repo@0123456789abcdef0123456789abcdef01234567".to_string(),
            domain: "docs".to_string(),
            compressed_bytes: 100,
            compressed_sha256: "a".repeat(64),
            decompressed_bytes: 200,
            decompressed_sha256: "b".repeat(64),
            format: Some("json".to_string()),
        }],
    };
    assert!(matches!(
        validate_tier_a_index(&bad_spdx_index),
        Err(PackError::DisallowedSpdx { .. })
    ));

    // Aggregate Tier-A compressed bytes > 15 MiB rejected across two packs.
    let half_plus_one = (TIER_A_MAX_COMPRESSED_BYTES / 2) + 1;
    let over_manifest = PackManifest {
        manifest_version: 1,
        tier_a_max_compressed_bytes: TIER_A_MAX_COMPRESSED_BYTES,
        packs: vec![
            PackEntry {
                id: "p1".to_string(),
                tier: PackTier::TierA,
                spdx: "CC0-1.0".to_string(),
                pin: "owner/one@0123456789abcdef0123456789abcdef01234567".to_string(),
                pin_verified: true,
                domain: "docs".to_string(),
                refresh_url: None,
                sha256: None,
                ttl_secs: None,
                mirrors: vec![],
                bundle_path: None,
                compressed_bytes: Some(half_plus_one),
                compressed_sha256: None,
                decompressed_bytes: None,
                notes: None,
            },
            PackEntry {
                id: "p2".to_string(),
                tier: PackTier::TierA,
                spdx: "Unlicense".to_string(),
                pin: "owner/two@abcdef0123456789abcdef0123456789abcdef01".to_string(),
                pin_verified: true,
                domain: "maps".to_string(),
                refresh_url: None,
                sha256: None,
                ttl_secs: None,
                mirrors: vec![],
                bundle_path: None,
                compressed_bytes: Some(half_plus_one),
                compressed_sha256: None,
                decompressed_bytes: None,
                notes: None,
            },
        ],
    };
    assert!(matches!(
        validate_pack_manifest(&over_manifest),
        Err(PackError::TierACeilingExceeded { .. })
    ));
}

#[test]
fn repo_pack_manifest_and_bundled_tier_a_zst_packs_verify_under_15_mib() {
    let manifest_raw = fs::read_to_string(repo_root().join("sources").join("pack_manifest.toml"))
        .expect("read sources/pack_manifest.toml");
    let manifest = parse_pack_manifest_toml(&manifest_raw).expect("parse manifest");
    validate_pack_manifest(&manifest).expect("validate manifest");

    let dir = tier_a_dir();
    assert_eq!(resolve_tier_a_dir(Some(&dir)), Some(dir.clone()));

    let report = verify_tier_a_bundle_dir(&dir).expect("verify all bundled Tier-A .zst packs");
    assert_eq!(report.pack_count, 10, "expected 10 active Tier-A packs");
    assert!(report.total_compressed_bytes > 0);
    assert!(
        report.total_compressed_bytes <= TIER_A_MAX_COMPRESSED_BYTES,
        "aggregate Tier-A compressed bytes {} exceeded 15 MiB ({})",
        report.total_compressed_bytes,
        TIER_A_MAX_COMPRESSED_BYTES
    );

    // Every manifest Tier-A pack must be present in the verified bundle.
    for entry in manifest.packs.iter().filter(|p| p.tier == PackTier::TierA) {
        assert!(
            report.pack_ids.contains(&entry.id),
            "missing Tier-A bundle for {}",
            entry.id
        );
    }

    // Spot-check real decoded content from key packs.
    let free_llm = load_tier_a_pack_from_dir(&dir, "awesome-free-llm-apis", 4 * 1024 * 1024)
        .expect("decode awesome-free-llm-apis");
    let free_llm_json: serde_json::Value =
        serde_json::from_slice(&free_llm).expect("valid JSON for awesome-free-llm-apis");
    assert!(free_llm_json.get("providers").is_some());

    let blue_oak = load_tier_a_pack_from_dir(&dir, "blue-oak-council", 4 * 1024 * 1024)
        .expect("decode blue-oak-council");
    let blue_oak_json: serde_json::Value =
        serde_json::from_slice(&blue_oak).expect("valid JSON for blue-oak-council");
    assert!(blue_oak_json.get("ratings").is_some());

    let airports = load_tier_a_pack_from_dir(&dir, "ourairports", 8 * 1024 * 1024)
        .expect("decode ourairports");
    let airports_text = String::from_utf8(airports).expect("utf8 CSV");
    assert!(airports_text.starts_with("id,ident,type,name,"));

    let books = load_tier_a_pack_from_dir(&dir, "mind-expanding-books", 4 * 1024 * 1024)
        .expect("decode mind-expanding-books");
    let books_text = String::from_utf8(books).expect("utf8 markdown");
    assert!(books_text.contains("CC0"));

    // Clear errors for missing dir / missing pack.
    assert!(matches!(
        load_tier_a_pack_from_dir(&dir, "nonexistent-pack", 1024),
        Err(PackError::TierAPackMissing { .. })
    ));
    let missing_dir =
        std::env::temp_dir().join(format!("bs_missing_tier_a_{}", std::process::id()));
    assert!(matches!(
        verify_tier_a_bundle_dir(&missing_dir),
        Err(PackError::TierADirMissing { .. })
    ));
}

#[tokio::test]
async fn tier_b_offline_fallback_and_sha_check() {
    let dir = std::env::temp_dir().join(format!("bs_packs_ruzstd_tb_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir");

    let payload = br#"{"tier":"b","offline":true}"#;
    let good_sha = sha256_hex(payload);

    let entry = PackEntry {
        id: "demo-tier-b".to_string(),
        tier: PackTier::TierB,
        spdx: "MIT".to_string(),
        pin: "owner/repo@abcdef0123456789abcdef0123456789abcdef01".to_string(),
        pin_verified: true,
        domain: "threat_feeds".to_string(),
        refresh_url: Some("https://example.com/list.json".to_string()),
        sha256: Some(good_sha.clone()),
        ttl_secs: Some(3600),
        mirrors: vec![],
        bundle_path: None,
        compressed_bytes: None,
        compressed_sha256: None,
        decompressed_bytes: None,
        notes: None,
    };

    assert!(matches!(
        fetch_tier_b_pack(&entry, &dir, None, true).await,
        Err(PackError::OfflineCacheMiss { .. })
    ));

    let cached = tier_b_cache_path(&dir, &entry.id);
    fs::write(&cached, payload).expect("write cache");
    let hit = fetch_tier_b_pack(&entry, &dir, None, true)
        .await
        .expect("cached hit");
    assert!(hit.offline_fallback);
    assert_eq!(hit.sha256.as_deref(), Some(good_sha.as_str()));

    // Corrupt cached file must fail SHA-256 verification.
    fs::write(&cached, b"tampered").expect("corrupt cache");
    assert!(matches!(
        fetch_tier_b_pack(&entry, &dir, None, true).await,
        Err(PackError::DownloadVerify { .. })
    ));

    let _ = fs::remove_dir_all(&dir);
}
