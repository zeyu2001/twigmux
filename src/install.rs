use crate::{
    home,
    projects::{self, Projects},
    prompt,
};
use anyhow::{Context, Result, ensure};

use std::{
    env, fs,
    io::{self, IsTerminal, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

const PLUGIN: &str = include_str!("../twigmux.tmux");
const LOAD: &str = r#"run-shell '"$HOME/.config/tmux/twigmux/twigmux.tmux"'"#;
const FULL: &str = include_str!("../tmux/tmux.conf");
const SOURCE_FULL: &str = "source-file ~/.config/tmux/tmux.conf";
// Keep the original preset's command path working in already-open panes.
// Menu actions and direct shortcuts always run the same installed binary.
const SHORTCUT: &str = r#"#!/bin/sh
exec "$HOME/.config/tmux/twigmux/worktrees" "$@"
"#;
const AUTO: &str = include_str!("../tmux/terminal.zsh");
// Keep existing login markers so an upgrade won't start tmux twice.
const START: &str = "# >>> tmux-worktrees >>>";
const END: &str = "# <<< tmux-worktrees <<<";

#[derive(clap::Args)]
#[command(
    about = "Add twigmux to tmux. Pass folders or individual checkouts to set the project list."
)]
pub(crate) struct Args {
    #[arg(value_name = "DIR")]
    paths: Vec<String>,
    /// Include the Ctrl+A preset and direct shortcuts. Ctrl+A then Shift+A opens the menu
    #[arg(long, conflicts_with_all=["configure","list"])]
    full: bool,
    /// Change only the project list
    #[arg(long)]
    configure: bool,
    /// Preview projects without changing your settings
    #[arg(long)]
    list: bool,
    /// Search this folder for projects (repeatable)
    #[arg(long, value_name = "DIR")]
    root: Vec<String>,
    /// Add this primary checkout (repeatable)
    #[arg(long, value_name = "DIR")]
    repo: Vec<String>,
    /// How many levels to scan (default 2)
    #[arg(long, value_parser=clap::value_parser!(u8).range(1..=6))]
    depth: Option<u8>,
    /// Start tmux in new Apple Terminal tabs
    #[arg(long, conflicts_with_all=["no_auto_start","configure","list"])]
    auto_start: bool,
    /// Remove the Apple Terminal startup block
    #[arg(long, conflicts_with_all=["configure","list"])]
    no_auto_start: bool,
    /// Skip prompts and back up any files that change
    #[arg(short, long)]
    yes: bool,
}

fn selection(args: &Args, interactive: bool) -> Result<Projects> {
    if !args.paths.is_empty() || !args.root.is_empty() || !args.repo.is_empty() {
        let mut result = Projects::empty(args.depth.unwrap_or(2));
        for v in &args.paths {
            result.add(v, None)?;
        }
        for v in &args.root {
            result.add(v, Some(false))?;
        }
        for v in &args.repo {
            result.add(v, Some(true))?;
        }
        return Ok(result);
    }
    let mut current = Projects::read()?;
    if let Some(n) = args.depth {
        current.depth = n;
    }
    if interactive && (args.configure || !projects::config().exists()) {
        let previous = current
            .roots
            .iter()
            .chain(&current.repos)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        loop {
            let answer = prompt(&format!("Where do you keep your repos? [{previous}] "))?;
            if answer.is_empty() {
                break;
            }
            let mut next = Projects::empty(current.depth);
            match next.add(&answer, None) {
                Ok(()) => return Ok(next),
                Err(err) => println!("{err}"),
            }
        }
    }
    Ok(current)
}

fn config_file() -> PathBuf {
    let legacy = home().join(".tmux.conf");
    if legacy.exists() || legacy.is_symlink() {
        return legacy;
    }
    let default = home().join(".config/tmux/tmux.conf");
    if let Some(xdg) = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        let file = xdg.join("tmux/tmux.conf");
        if file.exists() || file.is_symlink() || !default.exists() {
            return file;
        }
    }
    default
}

fn startup(original: &str, enabled: bool) -> Result<String> {
    let block = if enabled {
        format!("{START}\n{}\n{END}\n", AUTO.trim_end())
    } else {
        String::new()
    };
    ensure!(
        original.matches(START).count() == original.matches(END).count()
            && original.matches(START).count() <= 1,
        "Check the tmux markers in ~/.zlogin."
    );
    if let Some((before, rest)) = original.split_once(START) {
        let (_, after) = rest
            .split_once(END)
            .context("Unexpected login marker order.")?;
        return Ok(format!(
            "{before}{block}{}",
            after.strip_prefix('\n').unwrap_or(after)
        ));
    }
    if original.contains(AUTO.trim_end()) {
        return Ok(if enabled {
            original.into()
        } else {
            original
                .replacen(AUTO, "", 1)
                .replacen(AUTO.trim_end(), "", 1)
        });
    }
    Ok(append(original, &block))
}
fn append(text: &str, extra: &str) -> String {
    if text.is_empty() || text.ends_with('\n') || extra.is_empty() {
        format!("{text}{extra}")
    } else {
        format!("{text}\n{extra}")
    }
}
fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    ensure!(
        !path.is_symlink() && (!path.try_exists()? || path.is_file()),
        "Refusing to replace {}. For a symlinked tmux config, use the plugin directly.",
        path.display()
    );
    if path.exists() {
        Ok(Some(fs::read(path)?))
    } else {
        Ok(None)
    }
}
struct Change {
    file: PathBuf,
    before: Option<Vec<u8>>,
    after: Vec<u8>,
    mode: u32,
}

fn plan(args: &Args, projects: &Projects, config: &Path) -> Result<Vec<Change>> {
    let base = home().join(".config/tmux");
    let login = home().join(".zlogin");
    let mut changes = vec![];
    let mut add = |file: PathBuf, after: Vec<u8>, mode: Option<u32>| -> Result<()> {
        let before = read(&file)?;
        let current = if before.is_some() {
            file.metadata()?.permissions().mode() & 0o777
        } else {
            0o600
        };
        let mode = mode.unwrap_or(current);
        if before.as_ref() != Some(&after) || current != mode {
            changes.push(Change {
                file,
                before,
                after,
                mode,
            });
        }
        Ok(())
    };
    add(
        projects::config(),
        format!("{}\n", serde_json::to_string_pretty(projects)?).into_bytes(),
        Some(0o600),
    )?;
    if args.configure {
        return Ok(changes);
    }
    for name in ["tmux", "fzf", "git", "/bin/zsh"] {
        let found = env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|p| {
            p.join(name)
                .metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        });
        ensure!(found, "Install {name} before running twigmux.");
    }
    let dir = base.join("twigmux");
    ensure!(!dir.is_symlink(), "Check the plugin directory.");
    add(
        dir.join("worktrees"),
        fs::read(env::current_exe()?)?,
        Some(0o700),
    )?;
    add(
        dir.join("twigmux.tmux"),
        PLUGIN.as_bytes().to_vec(),
        Some(0o700),
    )?;
    let full = base.join("tmux.conf");
    let existing = String::from_utf8(read(config)?.unwrap_or_default())?;
    let sources_full = config != full && existing.lines().any(|s| s.trim() == SOURCE_FULL);
    if args.full {
        add(
            base.join("worktrees"),
            SHORTCUT.as_bytes().to_vec(),
            Some(0o700),
        )?;
        add(
            base.join("keys.txt"),
            include_bytes!("../tmux/keys.txt").to_vec(),
            Some(0o600),
        )?;
        // Load after binding lowercase a to Claude so the menu selects Shift+A.
        add(
            full.clone(),
            append(FULL, &format!("{LOAD}\n")).into_bytes(),
            Some(0o600),
        )?;
        if full != config {
            let updated: String = existing
                .split_inclusive('\n')
                .filter(|s| s.trim() != LOAD)
                .collect();
            let updated = if sources_full {
                updated
            } else {
                append(&updated, &format!("{SOURCE_FULL}\n"))
            };
            add(config.to_owned(), updated.into_bytes(), None)?;
        }
    } else {
        let has_menu = |text: &str| text.lines().any(|s| s.trim() == LOAD);
        let preset_loads_menu =
            sources_full && fs::read_to_string(&full).is_ok_and(|text| has_menu(&text));
        if !has_menu(&existing) && !preset_loads_menu {
            add(
                config.to_owned(),
                append(&existing, &format!("{LOAD}\n")).into_bytes(),
                None,
            )?;
        }
    }
    if args.auto_start || args.no_auto_start {
        let old = String::from_utf8(read(&login)?.unwrap_or_default())?;
        let new = startup(&old, args.auto_start)?;
        if old != new {
            add(login, new.into_bytes(), None)?;
        }
    }
    Ok(changes)
}

fn apply(changes: Vec<Change>, interactive: bool) -> Result<bool> {
    if changes.is_empty() {
        println!("Already up to date.");
        return Ok(true);
    }
    let saved: Vec<_> = changes.iter().filter(|c| c.before.is_some()).collect();
    if interactive
        && (!saved.is_empty() || changes.iter().any(|c| c.file == home().join(".zlogin")))
    {
        for c in &changes {
            println!("Update {}", projects::compact(&c.file));
        }
        let response = prompt("Back up existing files and continue? [y/N] ")?;
        if !matches!(response.to_ascii_lowercase().as_str(), "y" | "yes") {
            return Ok(false);
        }
    }
    if !saved.is_empty() {
        let backups = home().join(".config/tmux/backups");
        ensure!(!backups.is_symlink(), "Check the backup directory.");
        fs::create_dir_all(&backups)?;
        let backup = tempfile::Builder::new()
            .prefix("twigmux-")
            .tempdir_in(backups)?
            .keep();
        fs::set_permissions(&backup, fs::Permissions::from_mode(0o700))?;
        for c in saved {
            let name = c.file.file_name().context("Invalid backup filename.")?;
            let mut path = backup.join(name);
            if path.exists() {
                path = backup.join(format!("original-{}", name.to_string_lossy()));
            }
            fs::copy(&c.file, path)?;
        }
        println!("Backup saved in {}", projects::compact(&backup));
    }
    for c in changes {
        let parent = c.file.parent().context("Invalid installation path.")?;
        fs::create_dir_all(parent)?;
        let mut stage = tempfile::NamedTempFile::new_in(parent)?;
        stage.write_all(&c.after)?;
        stage
            .as_file()
            .set_permissions(fs::Permissions::from_mode(c.mode))?;
        ensure!(
            read(&c.file)? == c.before,
            "File changed while installing: {}",
            c.file.display()
        );
        stage.persist(c.file)?;
    }
    Ok(true)
}

pub(crate) fn install(args: Args) -> Result<()> {
    let interactive = !args.yes && !args.list;
    ensure!(
        !interactive || io::stdin().is_terminal(),
        "Pass --yes for a noninteractive setup."
    );
    let projects = selection(&args, interactive)?;
    let found = projects.scan();
    let n = found.len();
    println!("{n} project{} found.", if n == 1 { "" } else { "s" });
    if args.list || args.configure {
        for p in &found {
            println!("  {}", projects::compact(p));
        }
    }
    if args.list {
        return Ok(());
    }
    let config = config_file();
    if !apply(plan(&args, &projects, &config)?, interactive)? {
        return Ok(());
    }
    if args.configure {
        println!("Reopen the project picker to see your changes.");
    } else {
        if env::var_os("TMUX").is_some() {
            println!(
                "Reload with tmux source-file {}",
                projects::compact(&config)
            );
        } else {
            println!("Start tmux in a Git repo.");
        }
        if args.full {
            println!(
                "Press Ctrl+A then Shift+A for the menu, a for Claude Code or ? for shortcuts."
            );
        } else {
            println!("Press your tmux prefix, then a to open twigmux. If a is taken, use Shift+A.");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_block_round_trips() {
        let before = "# custom settings\n";
        let login = startup(before, true).unwrap();
        assert_eq!(startup(&login, true).unwrap(), login);
        assert_eq!(startup(&login, false).unwrap(), before);
    }

    #[test]
    fn invalid_markers_are_rejected() {
        assert!(startup(START, true).is_err());
        assert!(startup(&format!("{END}\n{START}"), false).is_err());
    }
}
