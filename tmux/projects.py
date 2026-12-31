"""Local project search preferences for tmux-worktrees. No shell expansion."""

import json
from pathlib import Path

HOME = Path.home()
CONFIG = HOME / ".config/tmux/projects.json"
DEFAULT = {"roots": ["~/Work"], "repos": [], "depth": 2}


def location(value):
    if not isinstance(value, str) or not value or not value.isprintable():
        raise ValueError("Enter a directory path without control characters.")
    return Path(value).expanduser().resolve()


def compact(path):
    return str(Path("~") / path.relative_to(HOME)) if path.is_relative_to(HOME) else str(path)


def checkout(path):
    git = path / ".git"
    return git.is_dir() and not git.is_symlink() and (git / "HEAD").is_file()


def validate(config):
    if not isinstance(config, dict) or config.keys() != DEFAULT.keys():
        raise ValueError("Expected roots, repos and depth in projects.json.")
    if type(config["depth"]) is not int or not 1 <= config["depth"] <= 6:
        raise ValueError("Search depth must be between 1 and 6.")
    for key in ("roots", "repos"):
        if not isinstance(config[key], list):
            raise ValueError(f"{key} must be a list of paths.")
        for value in config[key]:
            location(value)
            if not value.startswith(("/", "~/")) and value != "~":
                raise ValueError(f"Use an absolute path or ~/ in {key}.")
    if not config["roots"] and not config["repos"]:
        raise ValueError("Choose at least one project folder or repository.")
    return config


def read():
    if not CONFIG.exists():
        return DEFAULT.copy()
    try:
        return validate(json.loads(CONFIG.read_text()))
    except (ValueError, RuntimeError) as error:
        raise ValueError(f"Check {CONFIG}: {error}") from error


def scan(config):
    """Stop at repository boundaries. Linked worktrees have a .git file."""
    found = {location(v) for v in config["repos"] if checkout(location(v))}

    def walk(folder, remaining):
        if checkout(folder):
            found.add(folder)
            return
        if not remaining or (folder / ".git").exists():
            return
        try:
            for child in folder.iterdir():
                if (
                    child.name.startswith(".")
                    or child.name.endswith(".worktrees")
                    or child.name == "node_modules"
                    or child.is_symlink()
                ):
                    continue
                if child.is_dir():
                    walk(child, remaining - 1)
        except (FileNotFoundError, NotADirectoryError, PermissionError):
            return

    for value in config["roots"]:
        walk(location(value), config["depth"])
    return sorted(found, key=lambda p: (str(p).casefold(), str(p)))


def options():
    config = read()
    paths = scan(config)
    if not paths:
        raise ValueError(f"No Git projects found. Check {CONFIG} or rerun ./install --configure.")
    if len(config["roots"]) == 1 and not config["repos"]:
        root = location(config["roots"][0])
        return [(p.relative_to(root) if p != root else p.name, p) for p in paths]
    return [(compact(p), p) for p in paths]
