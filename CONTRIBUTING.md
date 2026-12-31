# Working on twigmux

Use stable Rust, Git, tmux, fzf, zsh, Python 3 and ShellCheck. The minimum Rust version is 1.85.

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
shellcheck install twigmux.tmux
./install --build
python3 -B tests/test_setup.py
python3 -B tests/shortcuts.py --plugin
python3 -B tests/shortcuts.py
```

The shortcut tests drive a real tmux client on a private socket. They use temporary homes, Git repositories and stand-ins for the agent CLIs. No accounts or API keys are needed.

## Releases

Update the package version in Cargo.toml, regenerate Cargo.lock with `cargo check`, and add a changelog entry. After CI passes on main, push an annotated tag matching the package version, such as `v0.1.0`.

CI verifies the tag, tests the three builds (Intel macOS under Rosetta) and installs the packed binary into a temporary home. The publish job uploads all three archives and SHA256SUMS to GitHub Releases. Only this job has write access.
