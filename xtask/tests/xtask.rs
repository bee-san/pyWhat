//! The tasks as commands: `cargo xtask <task>` runs the xtask binary.

use std::process::Command;

fn xtask(args: &[&str], dir: &std::path::Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

/// A directory of its own for a test, outside the repository.
fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("xtask-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn rarity_score_runs_from_anywhere() {
    // Like cargo xtask rarity-score --database, from another directory. The output is
    // UTF-8 whatever the locale, so the names that are not ASCII are as they are
    let dir = temp_dir("rarity");
    let output = xtask(&["rarity-score", "--database"], &dir);
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("PGP Public Key"));
    assert!(stdout.contains("Bitcoin (\u{20bf}) Wallet Address"));
}

#[test]
fn rarity_score_errors() {
    let dir = temp_dir("rarity-errors");
    for args in [&["rarity-score"][..], &["rarity-score", "^(abc$"]] {
        let output = xtask(args, &dir);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.starts_with("usage: cargo xtask rarity-score"),
            "{stderr}"
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn tasks() {
    let dir = temp_dir("tasks");
    let output = xtask(&[], &dir);
    assert_eq!(output.status.code(), Some(2));
    let usage = String::from_utf8(output.stderr).unwrap();
    for task in [
        "rarity-score",
        "format-regex",
        "file-signatures",
        "tlds",
        "bench-corpus",
    ] {
        assert!(usage.contains(task), "{task}");
        let help = xtask(&[task, "--help"], &dir);
        assert!(help.status.success(), "{task}");
        let help = String::from_utf8(help.stdout).unwrap();
        assert!(
            help.starts_with(&format!("usage: cargo xtask {task} [-h]")),
            "{help}"
        );
    }
    let output = xtask(&["format-regex", "x"], &dir);
    assert_eq!(output.status.code(), Some(2));
    let output = xtask(&["nope"], &dir);
    assert_eq!(output.status.code(), Some(2));
    std::fs::remove_dir_all(&dir).unwrap();
}
