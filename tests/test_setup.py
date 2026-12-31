"""Exercise fresh installs, repeated installs and picker configuration outside a real home."""

import json
import os
import pty
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "target/release/twigmux"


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
        return self.run_tool(BIN, "install", "--yes", *args, **kw)

    def repo(self, name):
        folder = self.home / name
        self.run_tool("git", "init", "--quiet", folder)
        return folder

    def projects(self):
        return set(self.run_tool(BIN, "list").splitlines())

    def interactive(self, answers, *args):
        master, slave = pty.openpty()
        try:
            os.write(master, answers.encode())
            output = subprocess.run(
                [BIN, "install", *args],
                cwd=self.home, env=self.env, stdin=slave, capture_output=True, timeout=5,
            )
            self.assertEqual(output.returncode, 0, output.stderr)
            return output.stdout.decode()
        finally:
            os.close(master)
            os.close(slave)

    def test_first_run(self):
        a = self.repo("New folder/Group/nested")
        out = self.interactive("~/missing\n~/New folder\n")
        self.assertEqual(out.count("Where do you keep"), 2)
        self.assertEqual(self.projects(), {str(a)})
        self.assertFalse((self.home / ".zlogin").exists())
        self.assertTrue((self.dest / "twigmux/worktrees").exists())
        self.assertEqual(self.run_tool(self.dest / "twigmux/worktrees", "list"), str(a))
        self.assertIn("Already up to date", self.interactive(""))

    def test_keep_existing_tmux_config(self):
        a = self.repo("Code/app")
        conf = self.home / ".tmux.conf"
        original = "set -g prefix C-g\nbind a display-message mine"
        conf.write_text(original)
        self.interactive("\nn\n")
        self.assertEqual(conf.read_text(), original)
        self.assertFalse(self.dest.exists())
        self.interactive("\ny\n")
        self.assertTrue(conf.read_text().startswith(original + "\nrun-shell "))
        self.assertEqual(conf.read_text().count("twigmux.tmux"), 1)
        self.assertEqual(next((self.dest / "backups").glob("*/.tmux.conf")).read_text(), original)
        self.assertIn("Already up to date", self.install())
        self.assertEqual(self.projects(), {str(a)})
        self.assertFalse((self.dest / "tmux.conf").exists())

    def test_full_includes_menu_and_direct_shortcuts(self):
        message = self.install("--full")
        self.assertIn("Ctrl+A then Shift+A", message)
        self.assertIn("Shift+A", (self.dest / "keys.txt").read_text())
        config = (self.dest / "tmux.conf").read_text()
        self.assertEqual(config.count("twigmux.tmux"), 1)
        self.assertLess(config.index("bind a "), config.index("twigmux.tmux"))
        self.assertTrue(os.access(self.dest / "twigmux/twigmux.tmux", os.X_OK))
        version = self.run_tool(BIN, "--version")
        for launcher in ("worktrees", "twigmux/worktrees"):
            self.assertEqual(self.run_tool(self.dest / launcher, "--version"), version)
        self.assertIn("Already up to date", self.install("--full"))
        self.assertIn("Already up to date", self.install())

    def test_upgrade_full_and_keep_custom_config(self):
        self.dest.mkdir(parents=True)
        config = self.dest / "tmux.conf"
        original = "set -g prefix C-a\nbind a display-message claude\n# local edit\n"
        config.write_text(original)
        self.install()
        self.assertTrue(config.read_text().startswith(original))
        self.assertEqual(config.read_text().count("twigmux.tmux"), 1)
        self.install("--full")
        self.assertEqual(config.read_text().count("twigmux.tmux"), 1)
        self.assertIn("Already up to date", self.install("--full"))

    def test_full_keeps_one_loader_with_legacy_config(self):
        legacy = self.home / ".tmux.conf"
        legacy.write_text("# keep this\n")
        self.install()
        self.assertIn("twigmux.tmux", legacy.read_text())
        self.install("--full")
        self.assertEqual(legacy.read_text(), "# keep this\nsource-file ~/.config/tmux/tmux.conf\n")
        self.assertIn("Already up to date", self.install())
        self.assertIn("Already up to date", self.install("--full"))
        self.assertEqual((self.dest / "tmux.conf").read_text().count("twigmux.tmux"), 1)

    def test_interactive_paths_and_cancellation(self):
        old = self.repo("Work/old")
        a = self.repo("New folder/group/nested")
        b = self.repo("New folder/direct")
        c = self.repo("External/repo")
        self.interactive("\n")
        self.assertEqual(self.projects(), {str(old)})
        self.interactive("~/New folder\nn\n", "--configure")
        self.assertEqual(self.projects(), {str(old)})
        self.interactive("~/New folder\ny\n", "--configure")
        self.assertEqual(self.projects(), {str(a), str(b)})
        self.install("--configure", "~/New folder", "~/External/repo", "--depth", "1")
        self.assertEqual(self.projects(), {str(b), str(c)})
        selection = json.loads((self.dest / "projects.json").read_text())
        self.assertEqual(selection["repos"], ["~/External/repo"])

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
