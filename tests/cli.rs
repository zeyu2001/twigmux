use std::{
    fs,
    process::{Command, Output},
};
use tempfile::tempdir;

fn invoke(args: &[&str]) -> Output {
    let home = tempdir().unwrap();
    Command::new(env!("CARGO_BIN_EXE_twigmux"))
        .args(args)
        .env("HOME", home.path())
        .env_remove("TMUX")
        .output()
        .unwrap()
}

#[test]
fn version_matches_manifest() {
    let out = invoke(&["--version"]);
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap().trim(),
        concat!("twigmux ", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn missing_tmux_is_actionable() {
    let out = invoke(&["projects"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("inside tmux"));
}

#[test]
fn preview_is_read_only_and_skips_linked_worktrees() {
    let home = tempdir().unwrap();
    let root = home.path().join("Code");
    fs::create_dir_all(root.join("app/.git")).unwrap();
    fs::write(root.join("app/.git/HEAD"), "ref: refs/heads/main").unwrap();
    fs::create_dir_all(root.join("other")).unwrap();
    fs::write(
        root.join("other/.git"),
        "gitdir: ../app/.git/worktrees/other",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_twigmux"))
        .args(["install", "--list", "~/Code"])
        .env("HOME", home.path())
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap().trim(),
        "1 project found.\n  ~/Code/app"
    );
    assert!(!home.path().join(".config").exists());
}

#[test]
fn invalid_project_depth_fails_before_install() {
    for depth in ["0", "7"] {
        let out = invoke(&["install", "--yes", "--depth", depth]);
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("--depth"));
    }
}
