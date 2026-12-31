use crate::home;
use anyhow::Result;
use serde_json::{Map, Value};
use std::env;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

fn settings(folder: &Path, file: &str) -> Map<String, Value> {
    let path = folder.join(file);
    if folder.is_symlink()
        || path.is_symlink()
        || !path
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= 1_048_576)
    {
        return Map::new();
    }
    let Ok(s) = fs::read_to_string(&path) else {
        return Map::new();
    };
    let data: Option<Map<String, Value>> = if file.ends_with(".toml") {
        toml::from_str(&s).ok()
    } else {
        serde_json::from_str(&s).ok()
    };
    data.unwrap_or_default()
}

fn trusted(current: &Path, base: &Path) -> bool {
    let folder = env::var_os("CODEX_HOME")
        .filter(|p| !p.is_empty())
        .map_or_else(|| home().join(".codex"), Into::into);
    let data = settings(&folder, "config.toml");
    [current, base]
        .iter()
        .find_map(|p| data.get("projects")?.get(p.to_str()?))
        .is_some_and(|entry| entry["trust_level"] == "trusted")
}

// Pass only local model preferences. The CLI reads committed settings itself.
fn preferences(agent: &str, base: &Path, current: &Path, destination: &Path) -> Vec<String> {
    let (folder, files): (_, &[&str]) = match agent {
        "codex" if trusted(current, base) => (".codex", &["config.toml"]),
        "claude" => (".claude", &["settings.json", "settings.local.json"]),
        _ => return vec![],
    };
    let mut extra = Map::new();
    for file in files {
        let target = settings(&destination.join(folder), file);
        let mut src = settings(&current.join(folder), file);
        let relative = Path::new(folder).join(file);
        if current != base
            && base.join(&relative).is_file()
            && Command::new("git")
                .current_dir(base)
                .args(["ls-files", "--error-unmatch", "--"])
                .arg(&relative)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.code() == Some(1))
        {
            for (key, value) in settings(&base.join(folder), file) {
                src.entry(key).or_insert(value);
            }
        }
        extra.retain(|k, _| !target.contains_key(k));
        extra.extend(src.into_iter().filter(|(k, v)| target.get(k) != Some(v)));
    }
    extra.retain(|k, v| {
        if k == "alwaysThinkingEnabled" {
            return agent == "claude" && v.is_boolean();
        }
        let Some(s) = v.as_str() else { return false };
        if s.is_empty() || s.len() > 151 {
            return false;
        }
        let allowed = match (agent, k.as_str()) {
            (_, "model") if s.as_bytes()[0].is_ascii_alphanumeric() => "_./:[]-",
            (
                "codex",
                "model_reasoning_effort"
                | "plan_mode_reasoning_effort"
                | "model_reasoning_summary"
                | "model_verbosity"
                | "service_tier",
            )
            | ("claude", "effortLevel" | "outputStyle" | "language")
                if s.len() <= 60 =>
            {
                " ._-"
            }
            _ => return false,
        };
        s.chars()
            .all(|c| c.is_ascii_alphanumeric() || allowed.contains(c))
    });
    if agent == "claude" {
        return if extra.is_empty() {
            vec![]
        } else {
            vec!["--settings".into(), Value::Object(extra).to_string()]
        };
    }
    let mut args = vec![];
    if let Some(Value::String(model)) = extra.remove("model") {
        args.extend(["--model".into(), model]);
    }
    for (k, v) in extra {
        args.extend(["-c".into(), format!("{k}={v}")]);
    }
    args
}

pub fn launch(
    agent: &str,
    base: &Path,
    current: &Path,
    destination: &Path,
    relative: &Path,
) -> Result<()> {
    let args = preferences(agent, base, current, destination);
    let nested = destination.join(relative);
    let start = if nested.is_dir() && nested.canonicalize()? == nested {
        &nested
    } else {
        destination
    };
    let command = match agent {
        "codex" => {
            r#"if command -v codex >/dev/null; then codex "$@"; elif command -v fnm >/dev/null; then fnm exec --using default codex "$@"; else echo "Install Codex CLI to use this shortcut."; fi"#
        }
        "claude" => r#"claude "$@""#,
        "devin" => r#"devin "$@""#,
        _ => unreachable!(),
    };
    println!("Worktree: {}", crate::clean(&destination.to_string_lossy()));
    let err = Command::new("/bin/zsh")
        .current_dir(start)
        .env("PWD", start)
        .args(["-lic", &format!("{command}; exec /bin/zsh -i"), "twigmux"])
        .args(args)
        .exec();
    Err(err.into())
}
