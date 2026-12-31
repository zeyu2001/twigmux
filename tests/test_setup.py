"""Exercise fresh installs, repeated installs and picker configuration outside a real home."""

import json
import os
import pty
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class Setup(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.home = Path(temp.name).resolve()
        self.dest = self.home / ".config/tmux"
        self.env = dict(
            os.environ,
            HOME=str(self.home),
            XDG_CONFIG_HOME=str(self.home / ".config"),
            GIT_CONFIG_NOSYSTEM="1",
        )
        self.env.pop("TMUX", None)

    def run_tool(self, *args, ok=True):
        r = subprocess.run(
            args,
            env=self.env,
            cwd=self.home,
            text=True,
            capture_output=True,
            stdin=subprocess.DEVNULL,
            timeout=10,
        )
        self.assertEqual(r.returncode == 0, ok, r.stdout + r.stderr)
        return r.stdout.strip()

    def install(self, *args, **kw):
        return self.run_tool(sys.executable, ROOT / "install", "--yes", *args, **kw)

    def repo(self, name):
        folder = self.home / name
        self.run_tool("git", "init", "--quiet", folder)
        return folder

    def projects(self):
        return set(self.run_tool(self.dest / "worktrees", "list").splitlines())

    def test_interactive_paths_and_cancellation(self):
        self.repo("Work/old")
        a = self.repo("New folder/group/nested")
        b = self.repo("New folder/direct")
        c = self.repo("External/repo")

        def interactive(accept):
            master, slave = pty.openpty()
            try:
                os.write(
                    master, ("n\n~/New folder\n~/External/repo\n\n1\n" + accept + "\n").encode()
                )
                result = subprocess.run(
                    [sys.executable, ROOT / "install", "--configure"],
                    cwd=self.home,
                    env=self.env,
                    stdin=slave,
                    capture_output=True,
                    timeout=6,
                )
                self.assertEqual(result.returncode, 0, result.stderr)
            finally:
                os.close(master)
                os.close(slave)

        self.install()
        original = (self.dest / "projects.json").read_bytes()
        interactive("n")
        self.assertEqual(original, (self.dest / "projects.json").read_bytes())
        interactive("y")
        self.assertEqual(self.projects(), {str(b), str(c)})
        self.assertNotIn(str(a), self.projects())

    def test_default_and_live_refresh(self):
        direct = self.repo("Work/direct")
        nested = self.repo("Work/group/new thing")
        self.repo("Work/group/extra/deep")
        self.repo("Work/direct/nested")
        self.repo("Work/.hidden")
        linked = self.home / "Work/group/linked"
        linked.mkdir()
        (linked / ".git").write_text("gitdir: ../elsewhere")
        self.repo("Work/repo.worktrees/unwanted")
        (self.home / "Work/alias").symlink_to(self.repo("outside"))
        self.install()
        self.assertEqual(self.projects(), {str(direct), str(nested)})
        late = self.repo("Work/more")
        self.assertIn(str(late), self.projects())
        self.assertEqual((self.dest / "projects.json").stat().st_mode & 0o777, 0o600)

    def test_multiple_roots_and_explicit_repos(self):
        a = self.repo("Team A/org/app")
        b = self.repo("Team B/app")
        c = self.repo("outside/literal $(touch bad)")
        self.repo("Team B/group/deep/app")
        self.install("--root", "~/Team A", "--root", self.home / "Team B", "--repo", a, "--repo", c)
        self.assertEqual(self.projects(), set(map(str, (a, b, c))))
        self.assertFalse((self.home / "bad").exists())
        self.install("--configure", "--root", "Team B", "--depth", "1")
        self.assertEqual(self.projects(), {str(b)})
        self.install("--configure", "--repo", c)
        self.assertEqual(self.projects(), {str(c)})
        self.repo("outside/other")
        self.assertEqual(self.projects(), {str(c)})
        self.assertEqual(json.loads((self.dest / "projects.json").read_text())["roots"], [])

    def test_invalid_path_and_preview_leave_home_untouched(self):
        self.repo("Work/project")
        self.assertIn("~/Work/project", self.install("--list"))
        self.install("--root", "missing", ok=False)
        self.install("--repo", "Work", ok=False)
        self.install("--depth", "0", ok=False)
        self.assertFalse(self.dest.exists())

    def test_backup_reconfigure_and_startup(self):
        self.dest.mkdir(parents=True)
        f = self.dest / "tmux.conf"
        f.write_text("original")
        login = self.home / ".zlogin"
        login.write_text("# personal settings\n")
        self.install("--auto-start")
        self.assertEqual(next((self.dest / "backups").glob("*/tmux.conf")).read_text(), "original")
        self.assertIn("Already up to date", self.install("--auto-start"))
        self.assertEqual(login.read_text().count("tmux new-session"), 1)
        self.install("--no-auto-start")
        self.assertEqual(login.read_text(), "# personal settings\n")
        f.write_text("custom edits")
        self.install("--configure", "--repo", self.repo("elsewhere"))
        self.assertEqual(f.read_text(), "custom edits")

    def test_protect_symlink_and_reject_invalid_config(self):
        self.dest.mkdir(parents=True)
        existing = self.home / "original"
        existing.write_text("keep")
        (self.dest / "tmux.conf").symlink_to(existing)
        self.install(ok=False)
        self.assertEqual(existing.read_text(), "keep")
        self.assertFalse((self.dest / "projects.json").exists())
        (self.dest / "projects.json").write_text('{"roots":"~/Work"}')
        self.install("--list", ok=False)


if __name__ == "__main__":
    unittest.main()
