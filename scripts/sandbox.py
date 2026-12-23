"""Launch Runic in an isolated temporary workspace for manual desktop testing."""
import argparse
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import tempfile


def populate(root: Path) -> tuple[Path, Path]:
    ws_a = root / "ws-a"
    ws_b = root / "ws-b"
    if not ws_a.exists():
        (ws_a / "journal").mkdir(parents=True)
        (ws_a / "projects").mkdir(parents=True)
        (ws_a / "README.md").write_text(
            "# Field Notes\n\n"
            "Welcome to **Runic.md** in an isolated sandbox workspace.\n\n"
            "> Edit freely — your real `~/.config/runic` and `~/.local/state/runic` are untouched.\n",
            encoding="utf-8",
        )
        (ws_a / "journal" / "today.md").write_text(
            "# Daily Note\n\n"
            "- [x] Open a local directory workspace\n"
            "- [ ] Navigate the sidebar with `F6`, arrows, and `Enter`\n"
            "- [ ] Test rename (`F2`), move, refresh (`F5`), and delete (`Delete`)\n",
            encoding="utf-8",
        )
        (ws_a / "journal" / "ideas.md").write_text(
            "# Ideas\n\n"
            "Try editing this file, leaving it unsaved, then renaming or deleting `journal/`.\n",
            encoding="utf-8",
        )
        (ws_a / "projects" / "roadmap.md").write_text(
            "# Roadmap\n\n"
            "Plain UTF-8 Markdown files with **Live Preview** (`Ctrl+E`) and Find (`Ctrl+F`).\n",
            encoding="utf-8",
        )
        (ws_a / "ignore.txt").write_text("Non-Markdown file (should stay hidden).\n", encoding="utf-8")
        (ws_a / ".secret.md").write_text("Hidden file (should stay hidden).\n", encoding="utf-8")
    if not ws_b.exists():
        ws_b.mkdir(parents=True)
        (ws_b / "plan.md").write_text(
            "# Workspace B\n\n"
            "Switch between `ws-a` and `ws-b` (`Ctrl+Shift+O`) to verify independent `.runic/config.toml` preferences.\n",
            encoding="utf-8",
        )
    return ws_a, ws_b


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Launch Runic with isolated XDG config/state and sample workspaces."
    )
    parser.add_argument("--standalone", action="store_true", help="Open ws-a/README.md in standalone mode.")
    parser.add_argument("--reopen", action="store_true", help="Launch with no path argument to test reopening last workspace.")
    parser.add_argument("--dir", type=Path, help="Reuse a specific sandbox directory (implies --keep).")
    parser.add_argument("--keep", action="store_true", help="Keep the temporary sandbox directory after exit.")
    parser.add_argument("--release", action="store_true", help="Run target/release/runic instead of cargo run.")
    args, extra = parser.parse_known_args()

    if args.dir is not None:
        root = args.dir.expanduser().resolve()
        root.mkdir(parents=True, exist_ok=True)
        cleanup = False
    else:
        root = Path(tempfile.mkdtemp(prefix="runic-sandbox-"))
        cleanup = not args.keep

    try:
        ws_a, ws_b = populate(root)
        cfg = root / "config"
        state = root / "state"
        cfg.mkdir(exist_ok=True)
        state.mkdir(exist_ok=True)

        env = dict(os.environ, XDG_CONFIG_HOME=str(cfg), XDG_STATE_HOME=str(state))
        if args.release:
            cmd = ["target/release/runic"]
        else:
            cmd = ["cargo", "run", "--locked", "-p", "runic-app", "--"]

        if args.standalone:
            cmd.append(str(ws_a / "README.md"))
        elif not args.reopen:
            cmd.append(str(ws_a))
        cmd.extend(extra)

        print(f"Sandbox root:    {root}")
        print(f"Workspace A:     {ws_a}")
        print(f"Workspace B:     {ws_b}")
        print(f"XDG_CONFIG_HOME: {cfg}")
        print(f"XDG_STATE_HOME:  {state}")
        if not cleanup:
            print(f"Reopen later:    just sandbox --dir {shlex.quote(str(root))} --reopen")

        result = subprocess.run(cmd, env=env)
        return result.returncode
    finally:
        if cleanup:
            shutil.rmtree(root, ignore_errors=True)
        else:
            print(f"Kept sandbox at {root}")


if __name__ == "__main__":
    raise SystemExit(main())
