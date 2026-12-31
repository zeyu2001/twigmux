use crate::{git, run};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{env, path::Path, process::Command};

pub struct Session {
    socket: String,
    id: String,
    client: String,
}

impl Session {
    pub fn attached() -> Result<Self> {
        let raw = env::var("TMUX").context("Open the picker inside tmux.")?;
        let mut parts = raw.rsplitn(3, ',');
        let n = parts.next().unwrap().parse::<u32>()?;
        let socket = parts
            .nth(1)
            .filter(|v| v.starts_with('/'))
            .context("Missing tmux socket.")?;
        let mut session = Self {
            socket: socket.into(),
            id: format!("${n}"),
            client: String::new(),
        };
        let clients = session.tm(&["list-clients", "-t", &session.id, "-F", "#{client_tty}"])?;
        ensure!(
            clients.lines().count() == 1,
            "Use the picker with one client attached to this session."
        );
        session.client = clients;
        Ok(session)
    }

    fn tm(&self, args: &[&str]) -> Result<String> {
        run(Command::new("tmux").args(["-S", &self.socket]).args(args))
    }

    fn switch(&self, target: &str) -> Result<()> {
        self.tm(&["switch-client", "-c", &self.client, "-t", target])?;
        Ok(())
    }

    pub fn open(&self, path: &Path, base: &Path, branch: &str) -> Result<()> {
        for line in self
            .tm(&["list-panes", "-a", "-F", "#{pane_id}\t#{pane_current_path}"])?
            .lines()
        {
            let Some((pane, dir)) = line.split_once('\t') else {
                continue;
            };
            let cwd = Path::new(dir);
            if cwd == path
                || (cwd.starts_with(path)
                    && git(cwd, &["rev-parse", "--show-toplevel"])
                        .is_ok_and(|p| Path::new(&p) == path))
            {
                return self.switch(pane);
            }
        }
        let key = format!("{:x}", Sha256::digest(path.as_os_str().as_encoded_bytes()));
        let sessions = self.tm(&[
            "list-sessions",
            "-F",
            "#{session_id}\t#{@checkout_key}\t#{session_path}",
        ])?;
        for line in sessions.lines() {
            let fields: Vec<_> = line.splitn(3, '\t').collect();
            if let [id, saved, dir] = fields.as_slice() {
                if *saved == key || (saved.is_empty() && Path::new(dir) == path) {
                    return if *id == self.id {
                        Ok(())
                    } else {
                        self.switch(id)
                    };
                }
            }
        }
        fn label(name: &str, n: usize) -> String {
            name.chars()
                .take(n)
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '_' {
                        c
                    } else {
                        '-'
                    }
                })
                .collect()
        }
        let project = base.file_name().unwrap_or_default().to_string_lossy();
        let name = format!(
            "{}-{}-{}",
            label(&project, 18),
            label(branch, 22),
            &key[..5]
        );
        let target = self.tm(&[
            "new-session",
            "-d",
            "-P",
            "-F",
            "#{session_id}",
            "-c",
            path.to_str().context("Invalid path.")?,
            "-s",
            &name,
        ])?;
        self.tm(&["set-option", "-t", &target, "@checkout_key", &key])?;
        self.switch(&target)
    }
}
