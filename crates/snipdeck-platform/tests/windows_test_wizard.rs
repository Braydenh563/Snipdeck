//! The Windows test wizard (`tools/windows-test`) on the PowerShell its `.bat` starts: Windows PowerShell 5.1.
//! Its own self test (every script parses, every step runs on a simulated desktop), then the parts that need a real
//! Windows: the compiled helper, and saving and putting back registry entries under a key of the test's own.
#![cfg(windows)]
#![allow(
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

use std::path::PathBuf;
use std::process::Command;

fn run(script: &[&str], args: &[&str]) {
    let mut file = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    file.extend(["..", "..", "tools", "windows-test"]);
    file.extend(script);
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&file)
        .args(args)
        // PowerShell 7 sets this for its children, and 5.1 then loads the wrong modules.
        .env_remove("PSModulePath")
        .output()
        .expect("powershell.exe starts");
    assert!(
        out.status.success(),
        "{} failed\n{}\n{}",
        file.display(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn the_wizards_self_test_passes_on_windows_powershell() {
    run(&["run-tests.ps1"], &["-SelfTest"]);
}

#[test]
fn the_parts_that_need_windows_work() {
    run(&["auto", "tests", "windows.ps1"], &[]);
}
