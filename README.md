# twigmux

**Parallel AI coding, just tmux.**

Open Codex, Claude Code or Devin in a new pane. Each agent gets its own Git branch and worktree from your current commit. Your uncommitted edits stay put.

Every install includes the twigmux menu. By default, you keep your prefix, keybindings and status bar. The optional `--full` preset adds direct shortcuts and sets your prefix to **Ctrl+A**.

[![Pick a repo, open three agent panes and jump back to the original edit](docs/demo.gif)](docs/demo.mp4?raw=true)

[Watch the video](docs/demo.mp4?raw=true) · The demo runs each CLI with `--version` so you can see the branches without starting a chat.

## Quickstart

You'll need tmux 3.3+, Git, fzf and zsh. Sign in to whichever agent CLIs you use.

[Download the latest release](https://github.com/zeyu2001/twigmux/releases/latest), extract it, then run

```sh
./twigmux install
```

Enter the folder where you keep your repos. Start `tmux` or reload your tmux config.

## Open the menu

Press the prefix, release it, then press the menu key.

| Install | Open the menu | What changes |
| --- | --- | --- |
| `./twigmux install` | Your prefix (usually **Ctrl+B**), then **a** | Keeps your tmux setup. Uses **Shift+A** if **a** is taken. |
| `./twigmux install --full` | **Ctrl+A**, then **Shift+A** | Includes the same menu and [direct shortcuts](tmux/keys.txt). Backs up and replaces `~/.config/tmux/tmux.conf`. |

In a Git repo, press **c** in the menu to start Codex. Otherwise, pick a project with **p** first.

| In the menu | What happens |
| --- | --- |
| `c` · `a` · `Shift+D` | Start Codex, Claude Code or Devin |
| `p` | Pick a project |
| `w` | Jump to a worktree or its open pane |
| `n` | Create a named worktree |

With `--full`, you can also press **Ctrl+A** followed by any key in the table to skip the menu. Lowercase **a** launches Claude Code, **Shift+A** opens the menu, and **?** shows the shortcut guide.

To choose a different menu key, put `set -g @twigmux-key G` before the plugin loads. To see the active key, run `tmux show-option -gqv @twigmux-active-key`.

**Upgrading from v0.1.0?** Run `./twigmux install --full` with the new binary for the updated preset and guide. If you customized the old preset, run `./twigmux install` to add the menu while keeping your edits. Reload your config with **Ctrl+A**, then **r**.

## Why twigmux over [dmux](https://github.com/standardagents/dmux)?

If you already live in tmux, launching a coding agent should feel as natural as splitting a pane.

- **Keep your workflow.** The plugin adds one menu and keeps your prefix, keybindings, sessions and status bar.
- **Isolate each agent.** One shortcut creates a branch and worktree from your current commit, then opens the agent in a new pane. Your uncommitted edits stay put.
- **Keep your context.** Start in the same subdirectory with your usual CLI settings and supported model preferences.
- **No extra runtime.** twigmux ships as a single Rust binary. It needs no Node.js runtime or background service of its own.
- **Git stays in your hands.** Review, commit, merge and clean up however you normally would.

[dmux](https://github.com/standardagents/dmux) is a great choice if you want a dedicated interface for orchestrating agents. twigmux is for people who already have one they like — tmux.

<details>
<summary>Setup options and worktree cleanup</summary>

- On macOS, `brew install tmux git fzf` covers the terminal tools.
- Prefer source? With Rust 1.85+ installed, run `git clone https://github.com/zeyu2001/twigmux.git` and then `./twigmux/install`.
- Using TPM? Add `set -g @plugin 'zeyu2001/twigmux'` before TPM loads. This builds from source on first use.
- Change the picker with `./twigmux install --configure ~/Code ~/Work/api`. It searches folders two levels deep and accepts individual repos.
- The installer adds one `run-shell` line and backs up changed files in `~/.config/tmux/backups`. To manage your own dotfiles, load [twigmux.tmux](twigmux.tmux) directly with `run-shell ~/twigmux/twigmux.tmux` instead.
- Agents use their usual settings. twigmux also passes selected model preferences for Claude Code and trusted Codex projects. It doesn't copy credentials or untracked files.
- Closing a pane keeps the worktree. Check `git worktree list`, then run `git worktree remove <path>` when you're done. The branch stays.

</details>

[Changelog](CHANGELOG.md) · [Development and tests](CONTRIBUTING.md)
