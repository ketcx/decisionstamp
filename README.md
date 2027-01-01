# DecisionStamp

Many agents. Your judgment.

DecisionStamp helps one person supervise several AI agents. When an agent wants to act, it stops.
Gemini estimates impact, reversibility, drift from the task and urgency; fixed rules in code decide
whether the action runs, waits or needs you. Actions the agent labels as a delete, known
commands that delete, pay or publish, and requests without details always need you and are not sent
to Gemini. A delete hidden in a script depends on the estimate. If you say no, your reason goes back to the
agent and it proposes another way.

Entry for the "Build the future with the Gemini API" New Year Virtual Hackathon. Work started on
December 31, 2026. In progress.

## Run it

```sh
scripts/setup                 # once per clone: turns on the git hooks
cp .env.example .env          # then add your Gemini API key
scripts/dev                   # http://localhost:4177
scripts/dev agent ~/some-folder "Fix the failing test"
```

The last command runs Antigravity (`agy`), already installed and signed in on your computer.
DecisionStamp never sees its credentials. Without a Gemini key, every action waits for you.

## Develop it

Most of the code is written by AI agents under the rules in [AGENTS.md](AGENTS.md):

- `scripts/check` runs formatting, lints, tests, a secret scan and an English-only check.
- `scripts/handoff "Commit subject"` runs the checks, stages the work and notifies the reviewer.
- Agents cannot commit, push or deploy. A person reads the change and types `yes` to commit it.

You need Rust, Python 3, `gitleaks` and `shellcheck`.
