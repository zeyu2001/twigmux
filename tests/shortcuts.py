import fcntl
import json
import os
import pty
import struct
import subprocess as sp
import sys
import tempfile
import termios
import threading
import time
from pathlib import Path

os.umask(0o077)
base = Path(__file__).resolve().parents[1]
tool_path = os.environ["PATH"]
with tempfile.TemporaryDirectory(prefix="tmuxtest-") as tmp:
    home = Path(tmp).resolve()
    tmp = str(home)
    repo = home / "My projects" / "Group" / "A fixture"
    repo.mkdir(parents=True)
    (home / ".config").mkdir()
    (home / "tools").mkdir()

    for name in ["claude", "codex"]:
        stub = home / "tools" / name
        stub.write_text("""#!/usr/bin/env python3
from pathlib import Path
import sys, json, os
out=Path.home()/Path(sys.argv[0]).name
out.with_suffix('.args').write_text(json.dumps(sys.argv[1:]))
out.with_suffix('.location').write_text(os.getcwd())
""")
        stub.chmod(0o700)
    (home / ".zshrc").write_text('PROMPT="ok> "\nexport PATH="$HOME/tools:$TOOLS_PATH"\n')
    os.environ.update(
        HOME=tmp,
        XDG_CONFIG_HOME=tmp + "/.config",
        ZDOTDIR=tmp,
        TERM="xterm-256color",
        SHELL="/bin/zsh",
        TOOLS_PATH=tool_path,
        PATH=tmp + "/tools:" + tool_path,
        GIT_CONFIG_NOSYSTEM="1",
    )
    os.environ.pop("TMUX", None)
    os.environ.pop("CODEX_HOME", None)
    os.environ.pop("CLAUDE_CONFIG_DIR", None)
    os.chdir(repo)

    def run(*args):
        p = sp.run(args, stdin=sp.DEVNULL, capture_output=True, text=True, timeout=8)
        if p.returncode:
            raise RuntimeError((p.stderr + p.stdout)[:360])
        return p.stdout.strip()

    def git(*a):
        return run("git", *a)

    git("init", "-q", "-b", "main")
    run(sys.executable, base / "install", "--yes", "--root", home / "My projects", "--depth", "2")
    assert run(home / ".config/tmux/worktrees", "list") == str(repo)
    (repo / "tracked").write_text("original")
    (repo / ".agents/skills/test-skill").mkdir(parents=True)
    (repo / ".agents/skills/test-skill/SKILL.md").write_text("test skill")
    (repo / ".claude").mkdir()
    (repo / ".claude/skills").symlink_to("../.agents/skills")
    (repo / ".claude/settings.json").write_text('{"model":"sonnet"}')
    (repo / "nested").mkdir()
    (repo / "nested/README").write_text("nested project")
    git("add", "tracked", ".agents", ".claude", "nested")
    git("-c", "user.email=local@example.invalid", "-c", "user.name=Test", "commit", "-qm", "test")
    (repo / "tracked").write_text("dirty")
    (repo / "untracked").write_text("private")
    (home / ".codex").mkdir()
    (home / ".codex/config.toml").write_text(
        f'model = "base"\n[projects."{repo}"]\ntrust_level = "trusted"\n'
    )
    (repo / ".codex").mkdir()
    (repo / ".codex/config.toml").write_text(
        'model = "test-model"\nmodel_reasoning_effort = "xhigh"\napproval_policy = "never"\n[hooks]\nkey="ignored"\n'
    )
    (repo / ".claude/settings.local.json").write_text(
        json.dumps(
            dict(
                model="opus[1m]",
                effortLevel="high",
                alwaysThinkingEnabled=True,
                env={"SECRET": "ignored"},
                permissions={"allow": ["Bash"]},
                outputStyle="$(touch /tmp/should-not-be-run)",
                hooks={"ignored": True},
            )
        )
    )

    def tm(*a):
        return run("tmux", "-S", tmp + "/socket", *a)

    def current(fmt):
        return tm("display-message", "-p", fmt)

    def wait(f, name, delay=4):
        stop = time.monotonic() + delay
        while time.monotonic() < stop:
            if f():
                return
            time.sleep(0.07)
        raise RuntimeError(name)

    ttydata = bytearray()
    master = pid = None

    def key(v):
        os.write(master, v)

    def shortcut(v):
        key(b"\001" + v)

    def drain():
        try:
            while True:
                x = os.read(master, 8192)
                if not x:
                    break
                ttydata.extend(x)
        except OSError:
            pass

    def selected():
        return tm(
            "list-panes",
            "-a",
            "-F",
            "#{pane_id} #{pane_active} #{window_active} #{session_attached}",
        )

    def isc(id):
        return (id + " 1 1 1") in selected()

    try:
        tm("new-session", "-d", "-x", "176", "-y", "47", "-s", "test", "-c", str(repo))
        tm("source-file", "-n", str(home / ".config/tmux/tmux.conf"))
        print(
            "prefix",
            tm("show-options", "-gv", "prefix"),
            "mouse",
            tm("show-options", "-gv", "mouse"),
            flush=True,
        )
        assert tm("show-options", "-gv", "prefix") == "C-a"
        assert tm("show-options", "-gv", "history-limit") == "50000"
        assert not "error" in tm("show-messages").lower()
        pid, master = pty.fork()
        if pid == 0:
            fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", 47, 176, 0, 0))
            os.execlp("tmux", "tmux", "-S", tmp + "/socket", "attach-session", "-t", "test")
        threading.Thread(target=drain, daemon=True).start()
        wait(lambda: isc("%0"), "attach")
        time.sleep(0.18)
        shortcut(b"c")
        wait(lambda: (home / "codex.location").exists(), "Codex shortcut")
        p1 = Path((home / "codex.location").read_text().strip())
        assert json.loads((home / "codex.args").read_text()) == [
            "--model",
            "test-model",
            "-c",
            'model_reasoning_effort="xhigh"',
        ]
        assert not (p1 / ".codex/config.toml").exists()
        assert (p1 / ".agents/skills/test-skill/SKILL.md").read_text() == "test skill"
        assert (
            p1 != repo
            and (p1 / "tracked").read_text() == "original"
            and not (p1 / "untracked").exists()
        )
        print("Codex split created from committed state", flush=True)
        shortcut(b"\t")
        wait(lambda: isc("%0"), "previous pane")
        shortcut(b"a")
        wait(lambda: (home / "claude.location").exists(), "Claude shortcut")
        p2 = Path((home / "claude.location").read_text().strip())
        args = json.loads((home / "claude.args").read_text())
        assert (
            len(args) == 2
            and args[0] == "--settings"
            and json.loads(args[1])
            == dict(model="opus[1m]", effortLevel="high", alwaysThinkingEnabled=True)
        )
        assert not (p2 / ".claude/settings.local.json").exists()
        assert (p2 / ".claude/skills/test-skill/SKILL.md").read_text() == "test skill"
        print(
            "Model, effort and thinking settings passed. Both skill paths resolve. No private settings copied.",
            flush=True,
        )
        assert p2 != p1 and p2 != repo and (p2 / "tracked").read_text() == "original"
        assert (repo / "tracked").read_text() == "dirty" and git(
            "worktree", "list", "--porcelain"
        ).count("worktree ") == 3
        assert git("-C", p1, "branch", "--show-current").startswith("codex-") and git(
            "-C", p2, "branch", "--show-current"
        ).startswith("claude-")
        print("Claude split separate; dirty tree and untracked file untouched", flush=True)
        shortcut(b"\033[A")
        wait(lambda: isc("%0"), "up arrow")
        time.sleep(0.62)
        ttydata.clear()
        shortcut(b"w")
        wait(lambda: b"filter" in ttydata, "worktree popup")
        key(b"codex-")
        time.sleep(0.18)
        key(b"\r")
        wait(lambda: isc("%1"), "worktree selection")
        print("Arrow, Tab and worktree picker focus confirmed", flush=True)
        ttydata.clear()
        run(sys.executable, base / "install", "--yes", "--configure", "--repo", repo)
        shortcut(b"p")
        wait(lambda: b"filter" in ttydata, "project popup")
        time.sleep(0.17)
        key(b"\r")
        wait(lambda: isc("%0"), "project focus")
        shortcut(b"n")
        wait(lambda: b"Branch >" in ttydata, "named worktree popup")
        key(b"feature/test\r")
        wait(
            lambda: "refs/heads/feature/test" in git("worktree", "list", "--porcelain"),
            "named worktree",
        )
        wait(
            lambda: len(tm("list-sessions", "-F", "#{session_id}").splitlines()) == 2,
            "new session for named worktree",
        )
        wait(lambda: isc("%3"), "switch to new session")
        time.sleep(0.3)
        print("Project picker and manual worktree verified", flush=True)
        (repo / ".codex/config.toml").write_text(
            'model = "changed-model"\nmodel_reasoning_effort = "low"\n'
        )
        key(b"cd nested\r")
        wait(lambda: current("#{pane_current_path}").endswith("/nested"), "nested directory")
        (home / "codex.location").unlink()
        shortcut(b"c")
        wait(lambda: (home / "codex.location").exists(), "nested split")
        nested = Path((home / "codex.location").read_text().strip())
        assert nested.name == "nested" and (nested / "README").is_file()
        assert json.loads((home / "codex.args").read_text()) == [
            "--model",
            "changed-model",
            "-c",
            'model_reasoning_effort="low"',
        ]
        print(
            "Second split from a linked worktree picked up changed preferences and retained subfolder.",
            flush=True,
        )
        shortcut(b"?")
        wait(lambda: b"Press Ctrl+A" in ttydata, "help")
        key(b"\r")
        time.sleep(0.3)
        shortcut(b"d")
        wait(lambda: not tm("list-clients"), "detach")
        print("Help, detach and persistent branches verified", flush=True)
    except Exception:
        print(
            "panes",
            tm(
                "list-panes",
                "-a",
                "-F",
                "#{pane_id} #{pane_current_command} #{pane_active} #{pane_width}x#{pane_height}",
            ),
        )
        import re

        print("server diagnostics", tm("show-messages")[:545])
        view = re.sub(rb"\x1b\[[0-9;?><]*[a-zA-Z]", b"", bytes(ttydata)).decode("utf8", "ignore")
        print("test TTY", " ".join(re.sub(r"[^A-Za-z0-9\.\-_$:/ ]", "", view).split())[-500:])
        raise
    finally:
        sp.run(["tmux", "-S", tmp + "/socket", "kill-server"], stdout=sp.DEVNULL, stderr=sp.DEVNULL)
        if pid:
            os.waitpid(pid, 0)
        if master:
            os.close(master)
        time.sleep(0.35)
        os.chdir(base)
