#![forbid(unsafe_code)]
//! Live-trial CLI smoke suite (`#[ignore]`, runnable on demand):
//! `cargo test -p bs-cli --test live_smoke -- --ignored --nocapture`

use std::process::Command;

#[test]
#[ignore = "live network smoke matrix"]
fn live_smoke_matrix() {
    let bin = env!("CARGO_BIN_EXE_bs");
    let out = Command::new(bin)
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
