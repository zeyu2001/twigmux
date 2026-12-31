mod agents;
mod install;
mod projects;
mod session;

use anyhow::{Context, Result, bail, ensure};
use clap::{Parser, Subcommand};
use projects::Projects;
use session::Session;
use std::io::{self, IsTerminal, Write};
use std::os::unix::fs::DirBuilderExt;
use std::{
    env,
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Install the plugin or manage project folders
    Install(install::Args),
    /// List configured Git projects
    List,
    /// Pick a project
    Projects,
    /// Switch to a worktree
    Switch,
    /// Create a named worktree
    Create,
    /// Open Codex in a fresh worktree
    Codex,
    /// Open Claude Code in a fresh worktree
    Claude,
    /// Open Devin in a fresh worktree
    Devin,
}

fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").expect("Set HOME before running twigmux."))
}
fn clean(value: &str) -> String {
    value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}
fn run(cmd: &mut Command) -> Result<String> {
    let out = cmd
        .output()
        .with_context(|| format!("Could not run {}", cmd.get_program().to_string_lossy()))?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr);
        bail!(
            "{}",
            if msg.is_empty() {
                "Command failed."
            } else {
                msg.trim()
            }
        );
    }
    Ok(String::from_utf8(out.stdout)?.trim_end_matches('\n').into())
}
fn git(dir: &Path, args: &[&str]) -> Result<String> {
    run(Command::new("git").current_dir(dir).args(args))
}
fn prompt(question: &str) -> Result<String> {
    print!("{question}");
    io::stdout().flush()?;
    let mut text = String::new();
    ensure!(io::stdin().read_line(&mut text)? > 0, "Cancelled.");
    Ok(text.trim().into())
}
fn choose(title: &str, labels: &[String]) -> Result<usize> {
    ensure!(!labels.is_empty(), "No matching checkouts.");
    let mut cmd = Command::new("fzf");
    for (key, _) in env::vars_os() {
        if key.to_string_lossy().starts_with("FZF_DEFAULT_") {
            cmd.env_remove(key);
        }
    }
    let mut child = cmd
        .args([
            "--layout=reverse",
            "--no-multi",
            "--info=inline",
            "--prompt",
            &format!("{title} > "),
            "--header",
            "Type to filter    Enter to open    Esc to cancel",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("Install fzf to use the picker.")?;
    let mut input = child
        .stdin
        .take()
        .context("Could not send projects to fzf.")?;
    for (i, label) in labels.iter().enumerate() {
        if writeln!(input, "{:2}  {}", i + 1, clean(label)).is_err() {
            break;
        }
    }
    drop(input);
    let out = child.wait_with_output()?;
    if matches!(out.status.code(), Some(1 | 130)) {
        process::exit(0);
    }
    ensure!(out.status.success(), "The picker could not open.");
    let n: usize = std::str::from_utf8(&out.stdout)?
        .split_whitespace()
        .next()
        .context("No selection.")?
        .parse()?;
    ensure!((1..=labels.len()).contains(&n), "Invalid selection.");
    Ok(n - 1)
}

fn worktrees(path: &Path) -> Result<Vec<(PathBuf, String)>> {
    let data = git(path, &["worktree", "list", "--porcelain", "-z"])?;
    let mut trees = vec![];
    for block in data.split("\0\0") {
        let fields: Vec<_> = block.split('\0').collect();
        if fields
            .iter()
            .any(|s| *s == "bare" || s.starts_with("prunable"))
        {
            continue;
        }
        let Some(dir) = fields.iter().find_map(|s| s.strip_prefix("worktree ")) else {
            continue;
        };
        let Ok(dir) = Path::new(dir).canonicalize() else {
            continue;
        };
        let branch = fields
            .iter()
            .find_map(|s| s.strip_prefix("branch refs/heads/"))
            .map(str::to_owned)
            .unwrap_or_else(|| {
                format!(
                    "detached-{}",
                    fields
                        .iter()
                        .find_map(|s| s.strip_prefix("HEAD "))
                        .unwrap_or("")
                        .chars()
                        .take(8)
                        .collect::<String>()
                )
            });
        trees.push((dir, branch));
    }
    ensure!(!trees.is_empty(), "No available checkouts.");
    Ok(trees)
}

fn action(command: Action) -> Result<()> {
    ensure!(
        env::var_os("HOME").is_some_and(|v| Path::new(&v).is_absolute()),
        "Set HOME to an absolute path."
    );
    let agent = match command {
        Action::Install(args) => return install::install(args),
        Action::List => {
            for path in Projects::read()?.scan() {
                println!("{}", path.display());
            }
            return Ok(());
        }
        Action::Codex => Some("codex"),
        Action::Claude => Some("claude"),
        Action::Devin => Some("devin"),
        _ => None,
    };
    let session = if agent.is_some() {
        None
    } else {
        Some(Session::attached()?)
    };
    let cwd = env::current_dir()?;
    let current = if matches!(command, Action::Projects) {
        Projects::read()?.choose()?
    } else {
        match git(&cwd, &["rev-parse", "--show-toplevel"]) {
            Ok(dir) => PathBuf::from(dir).canonicalize()?,
            Err(_) => Projects::read()?.choose()?,
        }
    };
    let trees = worktrees(&current)?;
    let base = &trees[0].0;
    if matches!(command, Action::Projects | Action::Switch) {
        let index = if matches!(command, Action::Projects) {
            trees
                .iter()
                .position(|(p, _)| p == &current)
                .context("Checkout unavailable.")?
        } else {
            let labels = trees
                .iter()
                .map(|(p, b)| {
                    format!(
                        "{} {b}    {}",
                        if p == &current { "*" } else { " " },
                        p.display()
                    )
                })
                .collect::<Vec<_>>();
            choose("Worktree", &labels)?
        };
        let (path, branch) = &trees[index];
        return session
            .context("Missing tmux session.")?
            .open(path, base, branch);
    }
    let branch = if let Some(name) = agent {
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?;
        format!(
            "{name}-{}-{:06x}",
            now.as_secs(),
            now.subsec_nanos() & 0xffffff
        )
    } else {
        println!("New branch from the current commit. Leave blank to cancel.");
        prompt("Branch > ")?
    };
    if branch.is_empty() {
        return Ok(());
    }
    ensure!(
        branch.as_bytes()[0].is_ascii_alphanumeric() || branch.starts_with('_'),
        "Start the branch name with a letter, number or underscore."
    );
    ensure!(
        branch
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_./-".contains(c)),
        "Invalid branch name."
    );
    git(&current, &["check-ref-format", "--branch", &branch])?;
    let mut dir = base.as_os_str().to_owned();
    dir.push(".worktrees");
    let parent = PathBuf::from(dir);
    let path = parent.join(branch.replace('/', "-"));
    ensure!(
        !parent.is_symlink() && !path.is_symlink() && !path.try_exists()?,
        "Destination exists or is a link. Choose another name."
    );
    let commit = git(&current, &["rev-parse", "--verify", "HEAD^{commit}"])?;
    if !parent.try_exists()? {
        std::fs::DirBuilder::new().mode(0o700).create(&parent)?;
    }
    println!(
        "Creating {branch} from {}",
        commit.chars().take(9).collect::<String>()
    );
    run(Command::new("git")
        .current_dir(&current)
        .args(["worktree", "add", "--no-track", "-b", &branch])
        .arg(&path)
        .arg(commit))?;
    if let Some(tm) = session {
        return tm.open(&path, base, &branch);
    }
    let relative = cwd.strip_prefix(&current).unwrap_or(Path::new(""));
    agents::launch(
        agent.context("Missing agent.")?,
        base,
        &current,
        &path,
        relative,
    )
}

fn main() {
    let command = Cli::parse().command;
    let popup = !matches!(command, Action::List | Action::Install(_));
    if let Err(err) = action(command) {
        eprintln!("{}", clean(&format!("{err:#}")));
        if popup && io::stdin().is_terminal() {
            let _ = prompt("Press Enter to close.");
        }
        process::exit(1);
    }
}
