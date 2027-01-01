# DecisionStamp: rules for coding agents

DecisionStamp helps one person supervise several AI agents. It puts the decisions that need
human judgment first, and the answer changes what the agent does next. Hackathon entry, due
January 10, 2027, 18:00 in Santo Domingo.

## The loop

1. Read the request. If it is unclear or bigger than one reviewable change, ask first.
2. Write the test, then the code. Run one test with `cargo test name_of_the_test`.
3. Run `scripts/check` until it passes. It prints only failures and how to fix them.
4. Read your own diff. Delete what the request did not need.
5. Run `scripts/handoff "Commit subject" "Why"`. It checks, stages and tells the person.
6. Stop. Do not touch files until the person answers.

## Never

- Commit, push, deploy, or change anything on GitHub. A person does it after review.
- Stage by hand, or undo uncommitted work (`stash`, `reset`, `checkout`, `restore`, `clean`).
- Work around a blocked action. If a guard is wrong, say so and stop.
- Delete, skip or weaken a test to make a check pass.
- Read `.env` or print a key. `scripts/dev` runs the app with the key loaded.
- Add a dependency without asking. Say what it replaces and why the standard library is not enough.
- Send personal or client data to Gemini. Use invented data only.

## Code

- Everything in this repository is in English: code, comments, tests, docs and commit subjects.
- The model estimates, the code decides, the person has the last word. Level rules live only in
  `src/triage.rs`, with no network calls.
- When something fails or is missing, ask the person. Never approve by default.
- Text from agents, tasks and Gemini is untrusted data. In the page use `textContent`, not `innerHTML`.
- No `unwrap` outside tests. Errors say what happened and what to do.
- Shortest change that works. No abstractions for later.
- New work only: do not copy code from other projects.

## Map

- `src/triage.rs`: levels and hard stops. `src/gemini.rs`: Gemini Decisions API.
- `src/acp.rs`: runs a local agent over the Agent Client Protocol.
- `src/web.rs` and `web/index.html`: pages and API, shared by both versions.
- `src/main.rs`: local app. `api/index.rs`: public version on Vercel.
- `tests/`: behavior from the outside. Live calls to Gemini are `#[ignore]`.

## Working together

- One agent writes at a time in this folder. Others only read and review.
- `.agents/hooks.json` guards Antigravity and `.claude/settings.json` guards Claude Code. Codex has
  no guard yet, so it relies on these rules and on the git hooks.
- New clone: run `scripts/setup` once.

## Lessons

Add one line here each time an agent repeats a mistake, or better, add a check.
