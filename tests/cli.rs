//! Exercise the actual executable with disposable projects and no display.
use std::{fs, process::Command};

fn spring() -> Command {
    Command::new(env!("CARGO_BIN_EXE_spring-ide"))
}

#[test]
fn sqlite_batch_and_persistence() {
    let d = tempfile::tempdir().unwrap();
    let script = d.path().join("with spaces.sql");
    fs::write(
        &script,
        "CREATE TABLE t(v); INSERT INTO t VALUES ('a;b'); SELECT v, NULL FROM t;",
    )
    .unwrap();
    let out = spring()
        .current_dir(d.path())
        .arg("run")
        .arg(&script)
        .output()
        .unwrap();
    assert!(out.status.success(), "{:?}", out.stderr);
    assert!(String::from_utf8_lossy(&out.stdout).contains("a;b | NULL"));
    fs::write(&script, "SELECT * FROM t;").unwrap();
    let out = spring()
        .current_dir(d.path())
        .arg("run")
        .arg(&script)
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("a;b"));
    fs::write(&script, "SELECT missing FROM t;").unwrap();
    assert!(!spring()
        .current_dir(d.path())
        .arg("run")
        .arg(script)
        .output()
        .unwrap()
        .status
        .success());
}

#[test]
fn python_success_and_failure() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("script.py");
    fs::write(&file, "print(6 * 7)").unwrap();
    let run = || {
        spring()
            .current_dir(d.path())
            .arg("run")
            .arg(&file)
            .output()
            .unwrap()
    };
    let out = run();
    assert!(
        out.status.success(),
        "Install Python 3 for this test: {:?}",
        out.stderr
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "42");
    fs::write(file.as_path(), "raise SystemExit(2)").unwrap();
    assert!(!run().status.success());
}
