#![forbid(unsafe_code)]
//! Live-trial CLI smoke suite (opt-in via `--features live-tests`):
//! `cargo test -p bs-cli --features live-tests --test live_smoke -- --nocapture`

#[test]
fn live_smoke_binary_is_built() {
    let bin = std::path::Path::new(env!("CARGO_BIN_EXE_bs"));
    assert!(
        bin.is_file(),
        "expected built bs binary at {}",
        bin.display()
    );
}

#[cfg(feature = "live-tests")]
#[test]
fn live_smoke_matrix() {
    let bin = env!("CARGO_BIN_EXE_bs");
    let out = std::process::Command::new(bin)
        .args(["bench", "--smoke"])
        .output()
        .expect("spawn bs bench --smoke");

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    println!("{stdout}");
    if !stderr.trim().is_empty() {
        eprintln!("{stderr}");
    }
    assert!(
        out.status.success(),
        "bs bench --smoke failed with status {:?}",
        out.status.code()
    );
}
