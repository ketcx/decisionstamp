"""Tests for the harness itself. Run by scripts/check."""

import json
import os
import pty
import shutil
import subprocess
import tempfile
import unittest

import agent_hook

ROOT = agent_hook.ROOT
COMMIT = "git " + "commit"

DENIED = [
    f"{COMMIT} -m x",
    f"{COMMIT} --dry-run",
    "git push",
    "git push origin main",
    "git add -A",
    "git stash",
    "git reset --hard",
    "git checkout -- src",
    "git config core.hooksPath /dev/null",
    f"git -C /tmp/x {COMMIT[4:]} -m x",
    f"git -c user.name=a {COMMIT[4:]} -m x",
    f"/usr/bin/{COMMIT} -m x",
    f"cargo test && {COMMIT} -am x",
    f"cargo test; {COMMIT} -am x",
    f"cd src\n{COMMIT} -am x",
    f"A=1 {COMMIT} -m x",
    f"env A=1 {COMMIT} -m x",
    "sudo -u me git push",
    f"bash -c '{COMMIT} -m x'",
    f'echo "$({COMMIT} -m x)"',
    f"if {COMMIT} -m x; then echo ok; fi",
    f"echo it's broken; {COMMIT} -m x",
    "gh pr merge 3",
    "gh repo edit --visibility private",
    "gh api -X DELETE repos/a/b",
    "vercel --prod",
    "npx vercel deploy",
    "cargo publish",
    "cat .env",
    "cat < .env",
    "grep KEY ./.env.local",
]

ALLOWED = [
    "git status",
    "git --no-pager diff --cached",
    "git -C /tmp/x log --oneline",
    "git diff -- src/commit.rs",
    "git log --grep push",
    "git",
    f"rg '{COMMIT}' docs",
    "which git",
    "cargo test --locked 2>&1 | tail -5",
    "cargo clippy && cargo fmt",
    "scripts/handoff 'Add the decision queue'",
    "gh pr view 3",
    "gh run list",
    "vercel dev",
    "cat .env.example",
    "echo it's fine",
    "",
]


class Guard(unittest.TestCase):
    def test_denied_commands(self):
        for command in DENIED:
            with self.subTest(command):
                self.assertTrue(agent_hook.check_command(command))

    def test_allowed_commands(self):
        for command in ALLOWED:
            with self.subTest(command):
                self.assertIsNone(agent_hook.check_command(command))

    def test_file_tools_cannot_open_the_secret_file(self):
        self.assertTrue(agent_hook.check_tool({"AbsolutePath": "/repo/.env"}))
        self.assertIsNone(agent_hook.check_tool({"AbsolutePath": "/repo/.env.example"}))
        self.assertIsNone(agent_hook.check_tool({"CodeContent": ".env"}))


class Protocol(unittest.TestCase):
    def test_antigravity_answer(self):
        event = {"hookEventName": "PreToolUse", "toolCall": {"name": "run_command", "args": {"CommandLine": "git push"}}}
        self.assertEqual(json.loads(agent_hook.main(json.dumps(event)))["decision"], "deny")

    def test_claude_answer(self):
        event = {"hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": {"command": "git push"}}
        reply = json.loads(agent_hook.main(json.dumps(event)))
        self.assertEqual(reply["hookSpecificOutput"]["permissionDecision"], "deny")

    def test_allowed_actions_get_no_answer(self):
        # An explicit "allow" could skip the agent's own permission prompt.
        event = {"toolCall": {"name": "run_command", "args": {"CommandLine": "ls"}}}
        self.assertEqual(agent_hook.main(json.dumps(event)), "")

    def test_a_broken_event_is_denied(self):
        for raw in ["", "not json", '{"toolCall": null}', '{"toolCall": {"args": 3}}', "[]"]:
            with self.subTest(raw):
                self.assertEqual(json.loads(agent_hook.main(raw))["decision"], "deny")


class Repository(unittest.TestCase):
    """Runs the real hooks in a throwaway repository. It never creates a commit."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = folder.name
        shutil.copytree(os.path.join(ROOT, ".githooks"), os.path.join(self.root, ".githooks"))
        os.mkdir(os.path.join(self.root, "scripts"))
        shutil.copy(os.path.join(ROOT, "scripts", "human-only"), os.path.join(self.root, "scripts"))
        agent_hook.git(self.root, "init", "-q", "-b", "topic")
        agent_hook.git(self.root, "add", "-A")
        # A person's terminal: no agent variables.
        keep = {"PATH", "HOME", "TMPDIR", "LANG"}
        self.env = {k: v for k, v in os.environ.items() if k in keep}

    def stamp(self):
        with open(os.path.join(self.root, ".git", "HANDOFF_TREE"), "w") as file:
            file.write(agent_hook.git(self.root, "write-tree"))

    def without_terminal(self, hook, **env):
        return subprocess.run([f".githooks/{hook}"], cwd=self.root, env=self.env | env, start_new_session=True,
                              stdin=subprocess.DEVNULL, capture_output=True, text=True)

    def at_terminal(self, hook, reply):
        pid, terminal = pty.fork()
        if pid == 0:
            os.chdir(self.root)
            os.execve(f".githooks/{hook}", [hook], self.env)
        os.write(terminal, reply.encode() + b"\n")
        screen = b""
        try:
            while data := os.read(terminal, 1024):
                screen += data
        except OSError:
            pass  # Linux reports the end of the terminal as an error.
        status = os.waitpid(pid, 0)[1]
        os.close(terminal)
        return os.waitstatus_to_exitcode(status), screen.decode()

    def test_handed_off_follows_the_files(self):
        self.assertFalse(agent_hook.handed_off(self.root))
        self.stamp()
        self.assertTrue(agent_hook.handed_off(self.root))
        with open(os.path.join(self.root, "new.txt"), "w") as file:
            file.write("x")
        self.assertFalse(agent_hook.handed_off(self.root))

    def test_a_failed_handoff_keeps_what_was_staged(self):
        scripts = os.path.join(self.root, "scripts")
        for name in ["handoff", "agent_hook.py"]:
            shutil.copy(os.path.join(ROOT, "scripts", name), scripts)
        with open(os.path.join(scripts, "check"), "w") as file:
            file.write("#!/bin/sh\n")
        os.chmod(os.path.join(scripts, "check"), 0o755)
        with open(os.path.join(self.root, ".git", "info", "exclude"), "a") as file:
            file.write("scripts/\n")
        os.mkdir(os.path.join(self.root, "src"))
        code = os.path.join(self.root, "src", "lib.rs")
        with open(code, "w") as file:
            file.write("// staged by the person\n")
        agent_hook.git(self.root, "add", "src/lib.rs")
        with open(code, "a") as file:
            file.write("// not staged yet\n")
        before = agent_hook.git(self.root, "write-tree")
        result = subprocess.run(["scripts/handoff", "Try"], cwd=self.root, env=self.env | {"CI": "1"},
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, 1)
        self.assertIn("no automated test", result.stdout)
        self.assertEqual(agent_hook.git(self.root, "write-tree"), before)

    def test_main_rejects_even_a_reviewed_commit(self):
        self.stamp()
        agent_hook.git(self.root, "symbolic-ref", "HEAD", "refs/heads/main")
        result = self.without_terminal("pre-commit")
        self.assertEqual(result.returncode, 1)
        self.assertIn("main", result.stderr)

    def test_push_checks_every_destination_before_asking_for_approval(self):
        topic = "refs/heads/topic"
        main = "refs/heads/main"
        sha, previous, zero = "a" * 40, "b" * 40, "0" * 40
        for source, destination, expected in [
            (topic, main, "main"),
            ("(delete)", main, "main"),
            (main, topic, "person at a terminal"),
        ]:
            with self.subTest(source=source, destination=destination):
                refs = f"{topic} {sha} refs/heads/other {zero}\n"
                local = zero if source == "(delete)" else sha
                refs += f"{source} {local} {destination} {previous}\n"
                result = subprocess.run([".githooks/pre-push", "origin", "local"], cwd=self.root,
                                        env=self.env, input=refs, text=True, capture_output=True,
                                        start_new_session=True)
                self.assertEqual(result.returncode, 1)
                self.assertIn(expected, result.stderr)

    def test_only_checked_code_can_be_committed(self):
        result = self.without_terminal("pre-commit")
        self.assertEqual(result.returncode, 1)
        self.assertIn("not what passed the checks", result.stderr)

    def test_agents_are_blocked_by_name_and_by_missing_terminal(self):
        self.stamp()
        for hook in ["pre-commit", "pre-push"]:
            by_name = self.without_terminal(hook, CLAUDECODE="1")
            self.assertEqual(by_name.returncode, 1)
            self.assertIn("CLAUDECODE", by_name.stderr)
            no_terminal = self.without_terminal(hook)
            self.assertEqual(no_terminal.returncode, 1)
            self.assertIn("person at a terminal", no_terminal.stderr)

    def test_a_person_can_approve_or_stop(self):
        self.stamp()
        for hook in ["pre-commit", "pre-push"]:
            code, screen = self.at_terminal(hook, "yes")
            self.assertEqual(code, 0, screen)
            code, screen = self.at_terminal(hook, "no")
            self.assertEqual(code, 1, screen)
            self.assertIn("Stopped", screen)


if __name__ == "__main__":
    unittest.main()
