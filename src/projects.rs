use crate::home;
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Projects {
    pub roots: Vec<String>,
    pub repos: Vec<String>,
    pub depth: u8,
}

pub fn config() -> PathBuf {
    home().join(".config/tmux/projects.json")
}

pub fn expand(value: &str) -> PathBuf {
    if value == "~" {
        home()
    } else if let Some(rest) = value.strip_prefix("~/") {
        home().join(rest.trim_start_matches('/'))
    } else {
        PathBuf::from(value)
    }
}

pub fn compact(path: &Path) -> String {
    // macOS may expose the same home via /var and /private/var.
    let root = home();
    let relative = path
        .strip_prefix(&root)
        .ok()
        .or_else(|| path.strip_prefix(root.canonicalize().ok()?).ok());
    match relative {
        Some(suffix) if suffix.as_os_str().is_empty() => "~".into(),
        Some(suffix) => format!("~/{}", suffix.display()),
        None => path.display().to_string(),
    }
}

fn primary(path: &Path) -> bool {
    let git = path.join(".git");
    !git.is_symlink() && git.join("HEAD").is_file()
}

fn walk(path: &Path, depth: u8, found: &mut BTreeSet<PathBuf>) {
    if primary(path) {
        found.insert(path.to_owned());
        return;
    }
    if depth == 0 || path.join(".git").exists() {
        return;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || name.ends_with(".worktrees") || name == "node_modules" {
            continue;
        }
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            walk(&entry.path(), depth - 1, found);
        }
    }
}

impl Projects {
    pub fn empty(depth: u8) -> Self {
        Self {
            roots: vec![],
            repos: vec![],
            depth,
        }
    }

    pub fn read() -> Result<Self> {
        let file = config();
        if !file.try_exists()? {
            let root = ["~/Work", "~/Code", "~/Projects", "~/Developer"]
                .into_iter()
                .find(|p| expand(p).is_dir())
                .unwrap_or("~/Work");
            return Ok(Self {
                roots: vec![root.into()],
                ..Self::empty(2)
            });
        }
        let value: Self = serde_json::from_slice(&fs::read(&file)?)
            .with_context(|| format!("Check {}", file.display()))?;
        ensure!(
            (1..=6).contains(&value.depth),
            "Search depth must be between 1 and 6."
        );
        ensure!(
            !value.roots.is_empty() || !value.repos.is_empty(),
            "Choose a folder or repository."
        );
        for path in value.roots.iter().chain(&value.repos) {
            ensure!(
                !path.contains(char::is_control) && expand(path).is_absolute(),
                "Use an absolute path or ~/ in projects.json."
            );
        }
        Ok(value)
    }

    pub fn add(&mut self, input: &str, kind: Option<bool>) -> Result<()> {
        ensure!(
            !input.is_empty() && !input.contains(char::is_control),
            "Invalid path."
        );
        let path = expand(input)
            .canonicalize()
            .with_context(|| format!("Can't open {input}"))?;
        ensure!(path.is_dir(), "Expected a directory at {input}.");
        let repo = primary(&path);
        if kind == Some(true) && !repo {
            bail!("Expected a primary Git checkout at {input}.");
        }
        let dest = if kind.unwrap_or(repo) {
            &mut self.repos
        } else {
            &mut self.roots
        };
        let name = compact(&path);
        if !dest.contains(&name) {
            dest.push(name);
        }
        Ok(())
    }

    pub fn scan(&self) -> Vec<PathBuf> {
        let mut found = BTreeSet::new();
        for root in &self.roots {
            if let Ok(path) = expand(root).canonicalize() {
                walk(&path, self.depth, &mut found);
            }
        }
        for path in &self.repos {
            if let Ok(p) = expand(path).canonicalize() {
                if primary(&p) {
                    found.insert(p);
                }
            }
        }
        let mut sorted: Vec<_> = found.into_iter().collect();
        sorted.sort_by_cached_key(|p| p.to_string_lossy().to_lowercase());
        sorted
    }

    pub fn choose(&self) -> Result<PathBuf> {
        let paths = self.scan();
        ensure!(
            !paths.is_empty(),
            "No Git projects found. Run ./install --configure to choose a folder."
        );
        let root = match self.roots.as_slice() {
            [one] if self.repos.is_empty() => expand(one).canonicalize().ok(),
            _ => None,
        };
        let labels = paths
            .iter()
            .map(|p| {
                root.as_ref()
                    .and_then(|r| p.strip_prefix(r).ok())
                    .filter(|s| !s.as_os_str().is_empty())
                    .map_or_else(|| compact(p), |s| s.display().to_string())
            })
            .collect::<Vec<_>>();
        let i = crate::choose("Project", &labels)?;
        Ok(paths[i].clone())
    }
}
