# tmux-worktrees

Press **Ctrl+A**, release, then press **c** for Codex or **a** for Claude Code. Each shortcut opens a new pane on its own Git branch and worktree. Keep the original checkout free for your editor or dev server.

**p** finds a project. **w** jumps back to a worktree and focuses its live pane when one exists. **?** opens the shortcut sheet.

## Install

For macOS with zsh, Git, tmux 3.3+, fzf, less and Python 3.11+. Install and sign in to the agent CLIs you use separately. No tmux plugins are needed.

```sh
brew install tmux fzf git python
git clone git@github.com:zeyu2001/tmux-worktrees.git
cd tmux-worktrees
./install
```

Choose your project locations, search depth and whether Apple Terminal should start tmux automatically. Review the detected projects before applying. Start a new server with `tmux` or reload an existing one with `tmux source-file ~/.config/tmux/tmux.conf`.

The installer copies files to `~/.config/tmux` and backs up changed files under `~/.config/tmux/backups`. If you already have a `~/.tmux.conf`, it takes priority. Add `source-file ~/.config/tmux/tmux.conf` there to load these bindings. Optional auto-start adds a guarded block to `~/.zlogin`. It skips SSH, nested tmux and noninteractive commands.

## Choose projects

Run **`./install --configure`** to change the picker without touching your keybindings. Answer **n** to “Keep these locations?” and enter one path per line. A primary Git checkout adds that repo. A folder of checkouts adds a search root. Press Enter on an empty line to finish. The picker reads the new list the next time you press **Ctrl+A p**.

| Option | Meaning |
|---|---|
| `--root DIR` | Search this folder. Repeat for multiple locations. |
| `--repo DIR` | Add one specific primary checkout. Repeat to build a shortlist. |
| `--depth N` | Scan 1–6 levels below roots. The default of 2 finds both `~/Work/app` and `~/Work/team/app`. |
| `--list` | Preview the full list without writing files. |
| `--yes` | Apply without prompts. Omitted locations keep the saved selection, initially `~/Work`. |
| `--auto-start` / `--no-auto-start` | Enable or disable Apple Terminal auto-start during a full install. |

Passing any locations replaces the saved list. Use only `--repo` to show just the named checkouts.

```sh
# Preview search results first.
./install --list --root ~/Code --root "$HOME/Side Projects" --depth 3

# Search two folders and include one extra repository.
./install --configure --yes --root ~/Code --root "$HOME/Side Projects" --repo ~/src/tools

# Or choose an explicit list.
./install --configure --yes --repo ~/Code/app --repo ~/Code/api
```

Locations stay in `~/.config/tmux/projects.json`. The file is local to your machine. The picker rescans on demand, merges duplicates, stops at Git checkouts and skips hidden directories, symlinks, `node_modules` and `*.worktrees` below each root. Linked worktrees belong in **w**. A missing folder is skipped until it returns.

## Shortcuts

Press **Ctrl+A** first. Lowercase letters are intentional. Mouse selection and scrolling are enabled.

| Key | Action |
|---|---|
| `c` / `a` | New Codex / Claude Code worktree and pane |
| `p` / `w` / `n` | Pick project / switch worktree / create named worktree |
| Arrows / Tab | Select a pane / return to the previous pane |
| `v` / `h` | Split left and right / top and bottom in the same directory |
| `z` / `e` / Shift+arrows | Zoom / tile / resize |
| `g` / `f` | Git status / search scrollback |
| `t` / `1`–`9` / `b` | New window / select window / last window |
| Space / `d` | Browse sessions / detach. Use `tmux attach` to return. |
| `[` | Copy mode. Select with `v` and copy with `y`. macOS uses pbcopy. |
| `x` / `r` / `?` | Confirm closing pane / reload / help |

## What a split shares

The branch starts at the current commit. For a repo at `~/Code/app`, checkouts live in `~/Code/app.worktrees/`. The launcher retains your relative subfolder if it exists there. Outside a repo, choose a project first. Closing an agent leaves a shell. Closing its pane leaves the branch and files in place.

The CLIs read their usual user settings. The helper passes selected model and reasoning preferences from local project settings, including Claude's `.claude/settings.local.json`. It checks project trust before reading Codex overrides. It never copies credentials, hooks, permission settings or environment files. Git supplies committed files, including project skills. Temporary conversation choices, uncommitted edits and installed dependencies stay with the original session or checkout. Worktrees share your system account, Git history and local services.

To remove a finished checkout, inspect `git worktree list` and its status first. Run `git worktree remove <path>` only for a clean checkout you no longer need. Its branch remains available.

## Test

```sh
python3 -B tests/test_setup.py
python3 -B tests/shortcuts.py
```

Both use temporary homes and repositories. The shortcut test drives a private tmux server through a pseudo-terminal and substitutes local stubs for both agents.
