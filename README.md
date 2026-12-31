# twigmux

**Parallel AI coding, just tmux.**

Open Codex, Claude Code or Devin in a new pane. Each agent gets its own Git branch and worktree from your current commit. Your uncommitted edits stay put.

twigmux adds one menu to your existing tmux setup. You keep your prefix, keybindings and status bar.

[![Pick a repo, open three agent panes and jump back to the original edit](docs/demo.gif)](docs/demo.mp4?raw=true)

[Watch the video](docs/demo.mp4?raw=true) · The demo runs each CLI with `--version` so you can see the branches without starting a chat.

## Quickstart

You'll need tmux 3.3+, Git, fzf and zsh. Sign in to whichever agent CLIs you use.

[Download the latest release](https://github.com/zeyu2001/twigmux/releases/latest), extract it, then run

```sh
./twigmux install
```

Enter the folder where you keep your repos. Start `tmux` or reload your tmux config.

Press your prefix (**Ctrl+B** by default), release it, then press **a**. In a Git repo, press **c** to start Codex. Otherwise, pick a project with **p** first.

| In the menu | What happens |
| --- | --- |
| `c` · `a` · `Shift+D` | Start Codex, Claude Code or Devin |
| `p` | Pick a project |
| `w` | Jump to a worktree or its open pane |
| `n` | Create a named worktree |

If `a` is taken, try `Shift+A`. To choose another key, put `set -g @twigmux-key G` before the plugin loads.

## Why use this over [dmux](https://github.com/standardagents/dmux)?

If you're in `src/api`, your agent opens in that subfolder in its own checkout. You talk to it in the pane and merge with Git as usual. Pick dmux if you'd like a dashboard to track agents, send a prompt to several at once or manage pull requests.

<details>
<summary>Setup options and worktree cleanup</summary>

- On macOS, `brew install tmux git fzf` covers the terminal tools.
- Prefer source? With Rust 1.85+ installed, run `git clone https://github.com/zeyu2001/twigmux.git` and then `./twigmux/install`.
- Using TPM? Add `set -g @plugin 'zeyu2001/twigmux'` before TPM loads. This builds from source on first use.
- Change the picker with `./twigmux install --configure ~/Code ~/Work/api`. It searches folders two levels deep and accepts individual repos.
- The installer adds one `run-shell` line and backs up changed files in `~/.config/tmux/backups`. To manage your own dotfiles, load [twigmux.tmux](twigmux.tmux) directly with `run-shell ~/twigmux/twigmux.tmux` instead.
- Want the full Ctrl+A setup and [direct shortcuts](tmux/keys.txt)? Run `./twigmux install --full`. This replaces `~/.config/tmux/tmux.conf`.
- Agents use their usual settings. twigmux also passes selected model preferences for Claude Code and trusted Codex projects. It doesn't copy credentials or untracked files.
- Closing a pane keeps the worktree. Check `git worktree list`, then run `git worktree remove <path>` when you're done. The branch stays.

</details>

[Changelog](CHANGELOG.md) · [Development and tests](CONTRIBUTING.md)
