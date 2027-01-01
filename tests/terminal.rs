//! The `agent` command from the outside, with a fake `agy` first in the PATH.
#![cfg(unix)]

use std::{fs, os::unix::fs::symlink, path::Path, process::Stdio, time::Duration};
use tokio::{process::Command, time::timeout};

#[tokio::test]
async fn closed_input_ends_the_run_and_a_hard_stop_is_never_sent() {
    let bin = Path::new(env!("CARGO_TARGET_TMPDIR")).join("bin");
    fs::create_dir_all(&bin).unwrap();
    let agy = bin.join("agy");
    let _ = fs::remove_file(&agy);
    symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake_agent.py"),
        &agy,
    )
    .unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());

    let run = Command::new(env!("CARGO_BIN_EXE_decisionstamp"))
        .args(["agent", ".", "clean up"])
        .env("PATH", path)
        // A call to Gemini would fail at this closed port and print a second error.
        .env("GEMINI_API_KEY", "fake")
        .env("HTTPS_PROXY", "http://127.0.0.1:1")
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = timeout(Duration::from_secs(10), run)
        .await
        .expect("it kept asking after the input closed")
        .unwrap();

    let errors = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(errors.contains("input closed"), "{errors}");
    assert_eq!(errors.lines().count(), 1, "{errors}");
}
