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
on eligible pull requests. Resolve review threads and ask @ketcx to approve the latest changes.
New reviewable pushes dismiss earlier approvals. For @ketcx to approve,
another account must open the PR and make the last reviewable push. GitHub does not allow
authors to approve their own PRs. Only squash merges are enabled.

Workflow runs from external forks require authorization. Review the workflow
diff and the code it runs first. Authorizing a run is separate from approving
the code.

## First publication

For an empty remote, use `git switch -c bootstrap` before the first commit.
A person must review the full staged tree, commit it and publish `bootstrap` only
when the contents are ready to be public. Wait for the three checks and the
initial CodeQL scan. In GitHub, create `main` from that exact commit and make
it the default branch. This step is only for initializing an empty repository.

## Maintaining the protection

The [ruleset file](rulesets/main.json) records the server settings. Editing it
does not change GitHub. If a required job changes name, add the new job first,
verify it on a PR, update the required checks on GitHub and only then remove
the old job. Keep the GitHub Actions app as the source of each required check.

The repository owner can inspect the active rules with
`gh api repos/ketcx/decisionstamp/rules/branches/main`. The local hooks prevent
mistakes in this clone. GitHub enforces the rules for every clone.
