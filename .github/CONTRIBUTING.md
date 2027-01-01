# Contributing to DecisionStamp

Run `scripts/setup` once per clone. Create a topic branch before committing.
Run `scripts/check` and follow the human review process in [AGENTS.md](../AGENTS.md).
Keep credentials and personal data out of commits, logs and screenshots.

## Merging into main

[Protect main](https://github.com/ketcx/decisionstamp/rules/31040070)
requires a pull request, an up-to-date branch and these GitHub Actions checks.

| Check | What it verifies |
| --- | --- |
| `check` | Rust formatting, Clippy, tests and the local review scripts |
| `dependency-review` | RustSec audit of the lockfile and a review of new PR dependencies |
| `security-audit` | Workflow syntax, code ownership and secrets in proposed commits |

The CodeQL rule blocks new errors and security findings rated medium or higher
on eligible pull requests. Everyone must resolve conversations, pass the
required checks and use a squash merge. Nobody can push directly to `main`.

[Owner approval for main](https://github.com/ketcx/decisionstamp/rules/31040691)
requires approval from @ketcx for all paths. A new reviewable push dismisses
stale approvals. Only @ketcx can bypass the review requirement when merging
a PR. GitHub checks the account merging the PR, so this exception also applies
when @ketcx merges someone else's PR. For external contributions, request a
formal review. For self-authored PRs, @ketcx can select the review bypass
during the merge. All other protections remain in effect.

Workflow runs from external forks require authorization. Review the workflow
diff and the code it runs first. Authorizing a run is separate from approving
the code.

## First publication

For an empty remote, start on `bootstrap` or a branch matching `*/init`.
A person must review the full staged tree, commit it and publish that branch
only when the contents are ready to be public. Wait for the three checks and the
initial CodeQL scan. In GitHub, create `main` from that exact commit and make
it the default branch. This step is only for initializing an empty repository.

## Maintaining the protection

The [base rules](rulesets/main.json) and [review rules](rulesets/owner-review.json)
record the server settings. Keep the bypass list empty on the base rules.
Editing these files does not change GitHub. If a required job changes name,
add the new job first, verify it on a PR, update the required checks on GitHub
and only then remove the old job. Keep GitHub Actions as the source of each
required check.

The repository owner can inspect the active rules with
`gh api repos/ketcx/decisionstamp/rules/branches/main`. The local hooks prevent
mistakes in this clone. GitHub enforces the rules for every clone.
