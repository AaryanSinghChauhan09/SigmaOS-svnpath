//! AAA integration tests for sigmaos-svnpath.
//!
//! Stubs `svn`/`svk` on PATH and compares observable behaviour with the
//! documented reference semantics (url extraction, trunk/tags/branches
//! substitution, chdir handling, `~/.svnpath` override, error paths).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("svnpath-test-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("bin")).unwrap();
    fs::create_dir_all(dir.join("wc")).unwrap();
    dir
}

fn stub(dir: &Path, name: &str, body: &str) {
    let p = dir.join("bin").join(name);
    fs::write(&p, format!("#!/bin/sh\n{}\n", body)).unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
}

fn run(dir: &Path, home: &Path, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
    let path = format!(
        "{}:{}",
        dir.join("bin").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = Command::new(env!("CARGO_BIN_EXE_svnpath"))
        .args(args)
        .current_dir(dir.join("wc"))
        .env("PATH", path)
        .env("HOME", home)
        .output()
        .unwrap();
    (out.stdout, out.stderr, out.status.code().unwrap_or(-1))
}

fn svn_url_fixture(dir: &Path) {
    stub(
        dir,
        "svn",
        "printf 'Path: .\\nURL: svn+ssh://h.example/svn/project/trunk\\n'",
    );
}

#[test]
fn test_plain_url() {
    // Arrange
    let dir = fixture("plain");
    svn_url_fixture(&dir);

    // Act
    let (out, err, rc) = run(&dir, &dir, &[]);

    // Assert
    assert_eq!(rc, 0);
    assert_eq!(out, b"svn+ssh://h.example/svn/project/trunk\n");
    assert!(err.is_empty());
}

#[test]
fn test_substitute_tags_branches_trunk() {
    // Arrange
    let dir = fixture("subst");
    svn_url_fixture(&dir);

    // Act & Assert — each wanted name replaces /trunk once
    for (wanted, expect) in [
        ("tags", "svn+ssh://h.example/svn/project/tags\n"),
        ("branches", "svn+ssh://h.example/svn/project/branches\n"),
        ("trunk", "svn+ssh://h.example/svn/project/trunk\n"),
    ] {
        let (out, _, rc) = run(&dir, &dir, &[wanted]);
        assert_eq!(rc, 0, "wanted={wanted}");
        assert_eq!(out, expect.as_bytes(), "wanted={wanted}");
    }
}

#[test]
fn test_svk_fallback() {
    // Arrange — no svn, only svk
    let dir = fixture("svk");
    stub(&dir, "svk", "printf 'Depot Path: depot//proj/branches\\n'");

    // Act
    let (out, _, rc) = run(&dir, &dir, &["tags"]);

    // Assert
    assert_eq!(rc, 0);
    assert_eq!(out, b"depot//proj/tags\n");
}

#[test]
fn test_unreadable_path_errno() {
    // Arrange
    let dir = fixture("badpath");
    svn_url_fixture(&dir);

    // Act
    let (_, err, rc) = run(&dir, &dir, &["tags", "/nonexistent-svnpath-dir"]);

    // Assert — ENOENT propagates as the exit status
    assert_eq!(rc, 2);
    assert_eq!(err, b"/nonexistent-svnpath-dir: unreadable\n");
}

#[test]
fn test_no_url_dies_255() {
    // Arrange — neither svn nor svk on PATH
    let dir = fixture("nourl");
    let path = format!("{}:/usr/bin:/bin", dir.join("empty").display());
    let _ = fs::create_dir_all(dir.join("empty"));

    // Act
    let out = Command::new(env!("CARGO_BIN_EXE_svnpath"))
        .args(["tags"])
        .current_dir(dir.join("wc"))
        .env("PATH", path)
        .env("HOME", &dir)
        .output()
        .unwrap();

    // Assert
    assert_eq!(out.status.code().unwrap(), 255);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("cannot get url at "), "stderr: {err}");
    assert!(err.contains(" line 77."), "stderr: {err}");
}

#[test]
fn test_dot_svnpath_override() {
    // Arrange — ~/.svnpath rewrites the host part
    let dir = fixture("override");
    svn_url_fixture(&dir);
    fs::write(
        dir.join(".svnpath"),
        "$url =~ s!h\\.example!mirror.example!;\n1;\n",
    )
    .unwrap();

    // Act
    let (out, _, rc) = run(&dir, &dir, &["tags"]);

    // Assert
    assert_eq!(rc, 0);
    assert_eq!(out, b"svn+ssh://mirror.example/svn/project/tags\n");
}

#[test]
fn test_dot_svnpath_skipped_without_wanted() {
    // Arrange — override file exists but no wanted arg: not required
    let dir = fixture("override-skip");
    svn_url_fixture(&dir);
    fs::write(dir.join(".svnpath"), "die 'should not run';\n").unwrap();

    // Act
    let (out, err, rc) = run(&dir, &dir, &[]);

    // Assert — plain url, no die
    assert_eq!(rc, 0);
    assert_eq!(out, b"svn+ssh://h.example/svn/project/trunk\n");
    assert!(err.is_empty());
}
