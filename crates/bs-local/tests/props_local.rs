#![forbid(unsafe_code)]
//! Deterministic property-style fuzz tests for `bs-local` (`is_sensitive_path`
//! denylist and `FileFilter` extension matching).

use std::path::Path;

use bs_local::{FileFilter, is_sensitive_path};

struct Rng(u64);

impl Rng {
    const fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn next_usize(&mut self, upper: usize) -> usize {
        if upper == 0 {
            return 0;
        }
        (self.next_u64() as usize) % upper
    }

    fn choose<'a, T>(&mut self, slice: &'a [T]) -> &'a T {
        &slice[self.next_usize(slice.len())]
    }
}

const PATH_PREFIXES: &[&str] = &[
    "",
    "/",
    "//",
    "C:\\",
    "c:/",
    "\\\\?\\C:\\",
    "\\\\?\\UNC\\server\\share\\",
    "\\\\server\\share\\",
    ".\\",
    "../",
];

const PATH_SEGMENTS: &[&str] = &[
    "",
    ".",
    "..",
    "app",
    "src",
    "日本語",
    "📁",
    "a:b",
    ".env",
    ".ENV",
    ".env.local",
    ".env.production.",
    ".env::$DATA",
    ".git",
    ".GIT",
    ".ssh",
    "id_rsa",
    "ID_ED25519",
    "credentials.json",
    "CREDENTIALS.JSON ",
    "server.PEM",
    "private.Key",
    "mcp_config.json",
    "ntuser.dat",
    "main.rs",
    "README.md",
];

#[test]
fn sensitive_path_denylist_never_panics_on_arbitrary_path_shapes() {
    let mut rng = Rng::new(0xB5_10_CA_10_01);

    for _ in 0..600 {
        let mut raw = String::from(*rng.choose(PATH_PREFIXES));
        let depth = rng.next_usize(8);
        for i in 0..depth {
            if i > 0 {
                raw.push(if rng.next_usize(2) == 0 { '/' } else { '\\' });
            }
            raw.push_str(rng.choose(PATH_SEGMENTS));
        }
        let _ = is_sensitive_path(Path::new(&raw));
    }
}

#[test]
fn sensitive_path_denylist_blocks_sensitive_names_case_insensitively() {
    let sensitive_files = [
        ".env",
        ".ENV",
        ".Env.Local",
        ".envrc",
        "ID_RSA",
        "id_ed25519",
        "Credentials.JSON",
        "SECRETS.YAML",
        "MCP_CONFIG.JSON",
        "Claude_Desktop_Config.json",
        "AUTH.JSON",
        "TOKEN.JSON",
        "NTUSER.DAT",
        "server.PEM",
        "priv.KEY",
        "vault.KDBX",
        "terraform.TFSTATE",
        "client.OVPN",
    ];

    for prefix in ["/", "C:\\app\\", "\\\\?\\C:\\app\\", "/home/user/proj/"] {
        for name in sensitive_files {
            let full = format!("{prefix}{name}");
            assert!(
                is_sensitive_path(Path::new(&full)),
                "expected sensitive path to be blocked: {full:?}"
            );
        }
    }

    // Windows trailing dots/spaces and NTFS ADS suffixes.
    for tricky in [
        r"C:\app\.env.",
        r"C:\app\.env ",
        r"C:\app\.env::$DATA",
        r"C:\app\ID_RSA::$DATA",
        r"\\?\C:\Users\dev\.SSH\config",
        r"/repo/.GIT/HEAD",
    ] {
        assert!(
            is_sensitive_path(Path::new(tricky)),
            "expected tricky sensitive path to be blocked: {tricky:?}"
        );
    }

    // Ordinary project files remain allowed.
    for safe in [
        "/repo/src/main.rs",
        "C:\\repo\\README.md",
        "/repo/docs/guide.txt",
        "/repo/assets/logo.png",
    ] {
        assert!(
            !is_sensitive_path(Path::new(safe)),
            "unexpected false positive on safe path: {safe:?}"
        );
    }
}

#[test]
fn file_filter_extension_matching_handles_unicode_and_empty_inputs() {
    let empty_filter = FileFilter::default();
    assert!(empty_filter.is_empty());
    assert!(empty_filter.matches_path_ext(Path::new("")));
    assert!(empty_filter.matches_path_ext(Path::new("no_extension")));
    assert!(empty_filter.matches_path_ext(Path::new("日本語/資料.PDF")));

    let mixed_filter = FileFilter {
        extensions: vec![
            "".to_string(),
            "  ".to_string(),
            ".RS".to_string(),
            " md ".to_string(),
            "日本語".to_string(),
        ],
        ..Default::default()
    };
    let norm = mixed_filter.normalized();
    assert_eq!(norm.extensions, vec!["rs", "md", "日本語"]);

    assert!(norm.matches_path_ext(Path::new("src/lib.rs")));
    assert!(norm.matches_path_ext(Path::new("src/LIB.RS")));
    assert!(norm.matches_path_ext(Path::new("docs/README.Md")));
    assert!(norm.matches_path_ext(Path::new("dir/file.日本語")));
    assert!(!norm.matches_path_ext(Path::new("")));
    assert!(!norm.matches_path_ext(Path::new("Makefile")));
    assert!(!norm.matches_path_ext(Path::new("file.🚀")));

    let mut rng = Rng::new(0xB5_10_CA_10_02);
    let ext_pool = [
        "",
        ".",
        ".RS",
        "rs",
        "md",
        "txt",
        "日本語",
        "🚀",
        "PDF",
        "  ",
    ];
    for _ in 0..300 {
        let count = rng.next_usize(4);
        let extensions: Vec<String> = (0..count)
            .map(|_| (*rng.choose(&ext_pool)).to_string())
            .collect();
        let filter = FileFilter {
            extensions,
            ..Default::default()
        }
        .normalized();
        let name = format!("file.{}", rng.choose(&ext_pool));
        let _ = filter.matches_path_ext(Path::new(&name));
        let _ = filter.matches_size(rng.next_u64());
        let _ = filter.matches_mime(rng.choose(&ext_pool));
    }
}
