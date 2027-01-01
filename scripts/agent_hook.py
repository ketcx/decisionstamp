#!/usr/bin/env python3
"""Hook for coding agents: Antigravity (.agents/hooks.json) and Claude Code (.claude/settings.json).

PreToolUse: agents never commit, push, publish or read secrets. A person does that.
Stop: if there is work nobody handed off, ask the agent once to run scripts/handoff.

Antigravity lets the action through when a hook fails, so every error here must deny.
This stops mistakes, not an attacker: a program that calls git by itself is not seen
here. The git hooks in .githooks are the second barrier.
"""

import json
import os
import re
import shlex
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

GIT_ALLOWED = {
    "blame", "cat-file", "check-ignore", "describe", "diff", "grep", "help", "log",
    "ls-files", "rev-parse", "shortlog", "show", "status", "version", "--version", "--help",
}
GIT_OPTIONS_WITH_VALUE = {"-C", "-c", "--git-dir", "--work-tree", "--namespace", "--config-env"}
GH_ALLOWED = {"checks", "diff", "list", "search", "status", "view", "watch", "--version", "--help"}
VERCEL_ALLOWED = {"dev", "inspect", "logs", "ls", "whoami", "--version", "--help"}
SHELLS = {"bash", "dash", "sh", "zsh"}
WATCHED = {"cargo", "eval", "gh", "git", "vc", "vercel"} | SHELLS
# Words that can come before the real command.
WRAPPERS = {
    "!", "{", "builtin", "bunx", "command", "do", "dlx", "elif", "else", "env", "exec", "if",
    "nice", "nohup", "npx", "pnpm", "sudo", "then", "time", "timeout", "while", "xargs",
}

HANDOFF = 'Run: scripts/handoff "Commit subject". It runs every check, stages the work and tells the reviewer.'


def check_command(command, depth=0):
    """Reason to deny a shell command, or None."""
    if depth > 4:
        return "This command is nested too deeply to review. Write it in a simpler way."
    text = command.replace("\\\n", " ").replace("\n", "\n;\n")
    lexer = shlex.shlex(text, posix=True, punctuation_chars=True)
    lexer.whitespace_split = True
    lexer.commenters = ""
    try:
        tokens = list(lexer)
    except ValueError:
        if re.search(r"\b(git|gh|vercel|cargo)\b.*\b(add|commit|push|merge|deploy|publish)\b", command, re.S):
            return "This command could not be read and mentions a git or publishing action. " + HANDOFF
        return None

    segment = []
    for token in tokens + [";"]:
        if not token or not set(token) <= set("();<>|&"):
            segment.append(token)
        elif "(" in token or not set(token) & set("<>"):
            # Not a redirection, so a new command starts here.
            reason = check_segment(segment, depth)
            if reason:
                return reason
            segment = []
    return None


def check_segment(tokens, depth):
    for token in tokens:
        if is_secret_file(token):
            return "Agents do not read .env. Use scripts/dev to run the app with the key."
        for inner in re.findall(r"\$\((.*)\)|`([^`]*)`", token, re.S):
            reason = check_command(inner[0] or inner[1], depth + 1)
            if reason:
                return reason

    names = [os.path.basename(token) for token in tokens]
    start = next((i for i, token in enumerate(tokens) if not re.match(r"\w+=", token)), None)
    if start is not None and names[start] in WRAPPERS:
        start = next((i for i in range(start, len(names)) if names[i] in WATCHED), None)
    if start is None:
        return None
    name, args = names[start], tokens[start + 1:]

    if name == "eval":
        return check_command(" ".join(args), depth + 1)
    if name in SHELLS:
        reasons = (check_command(arg, depth + 1) for arg in args if re.search(r"\s", arg))
        return next((reason for reason in reasons if reason), None)
    if name == "git":
        return check_git(args)
    if name == "gh" and not GH_ALLOWED & set(args[:2]):
        return "Agents only read from GitHub. A person makes changes there."
    if name in {"vc", "vercel"} and not VERCEL_ALLOWED & set(args[:1]):
        return "Agents do not deploy. A person does it after review."
    if name == "cargo" and "publish" in args[:2]:
        return "Agents do not publish. A person does it after review."
    return None


def check_git(args):
    i = 0
    while i < len(args) and args[i].startswith("-") and args[i] not in GIT_ALLOWED:
        i += 2 if args[i] in GIT_OPTIONS_WITH_VALUE else 1
    action = args[i] if i < len(args) else "help"
    if action in GIT_ALLOWED:
        return None
    return f"Agents do not run `git {action}`: a person reviews first. Do not work around this. {HANDOFF}"


def is_secret_file(text):
    return re.search(r"(^|[/=@<])\.env(\.(?!example$)[\w.]+)?$", text) is not None


def check_tool(args):
    command = args.get("CommandLine") or args.get("command")
    if isinstance(command, str):
        return check_command(command)
    # File tools name the path in different ways, so look at every short text that is not content.
    for key, value in args.items():
        if isinstance(value, str) and "content" not in key.lower() and len(value) < 1000:
            if is_secret_file(value.strip()):
                return "Agents do not read or write .env. A person owns that file."
    return None


def git(root, *args, **extra_env):
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")} | extra_env
    return subprocess.run(["git", *args], cwd=root, env=env, capture_output=True, text=True, check=True).stdout.strip()


def work_tree_id(root=ROOT):
    """Id of everything git would stage now, without touching the real index."""
    with tempfile.TemporaryDirectory() as folder:
        index = os.path.join(folder, "index")
        git(root, "add", "-A", GIT_INDEX_FILE=index)
        return git(root, "write-tree", GIT_INDEX_FILE=index)


def handed_off(root=ROOT):
    """True if nothing changed since the last handoff or the last commit."""
    known = set()
    try:
        with open(os.path.join(root, git(root, "rev-parse", "--git-path", "HANDOFF_TREE"))) as file:
            known.add(file.read().strip())
    except FileNotFoundError:
        pass
    try:
        known.add(git(root, "rev-parse", "--verify", "-q", "HEAD^{tree}"))
    except subprocess.CalledProcessError:
        pass  # No commits yet.
    return work_tree_id(root) in known


def answer(event):
    """Reply for the agent, or None to say nothing."""
    claude = "hook_event_name" in event or "tool_name" in event
    if "toolCall" in event or "tool_name" in event:
        args = event.get("tool_input") if claude else event["toolCall"].get("args")
        reason = check_tool(args or {})
        return deny(reason, claude) if reason else None
    if event.get("continuationActive") or event.get("stop_hook_active"):
        return None  # Already asked once in this turn.
    if event.get("terminationReason", "NO_TOOL_CALL") != "NO_TOOL_CALL" or handed_off():
        return None
    reason = f"Some work was not handed off. If you changed files in this turn: {HANDOFF} If you did not, just finish."
    return {"decision": "block" if claude else "continue", "reason": reason}


def deny(reason, claude):
    if not claude:
        return {"decision": "deny", "reason": reason}
    return {
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason,
        }
    }


def main(raw):
    """What to print for one event. Never raises."""
    try:
        reply = answer(json.loads(raw))
    except Exception as error:  # Any failure must deny: see the top of the file.
        if '"toolCall"' not in raw and '"tool_name"' not in raw and "Stop" in raw:
            return ""
        reply = deny(f"The repository guard failed ({type(error).__name__}). Tell the person.", '"tool_name"' in raw)
    return json.dumps(reply) if reply else ""


if __name__ == "__main__":
    print(work_tree_id() if sys.argv[1:] == ["tree"] else main(sys.stdin.read()))
