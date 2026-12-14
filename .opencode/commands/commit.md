---
description: Run the full test suite, then split pending changes into verified Conventional Commits
---

Create the necessary Conventional Commits for the pending changes in this repository, but only after the whole test suite is green.

Scope or filters supplied by the user: $ARGUMENTS

If no scope or filter is supplied, process all legitimate, non-ignored changes. Invoking `/commit` authorizes creating commits for that scope.

## Phase 1 — Test gate (blocking)

Run the complete suite from the repository root:

```sh
cargo test
```

Rules:

- Run the full suite. Do not narrow it with test-name filters, do not use `--no-run`, and do not skip doctests or unit tests.
- If compilation fails, a test fails, or the command exits non-zero: STOP. Report the exact command, the failing test names, and the relevant output, then ask how to proceed. Do not stage, do not commit, do not "fix it while committing" unless the user explicitly asks for that.
- Never claim the suite passed without the command output that proves it.
- Only a user's explicit instruction can override this gate, and the override must be stated in the final report.

After the gate passes, also run `git diff --check` and stop on real whitespace errors.

## Phase 2 — Inspect

- Read `git status --short --branch`, `git diff`, `git diff --cached`, every untracked file, and the last 20 commit subjects.
- Recent subjects define the message style to follow.

## Safety

- Never commit secrets, ignored files, generated output (`target/`), or changes outside the requested scope. If ownership or scope is unclear, ask.
- Preserve the existing index. If staged changes include unrelated work or span independent units that cannot be safely separated, stop and ask; do not unstage them.
- Never discard changes, amend/rewrite commits, reset, rebase, switch branches, or push.
- Do not add co-author or AI attribution.
- Commit by coherent behavior or deliverable, keeping related tests and documentation with the code. If one file cannot be safely split, keep it in one unit or ask.

## Phase 3 — Plan units

Group the complete in-scope diff into the smallest independently understandable work units. Plan one commit per unit.

Use `<type>(<scope>)!: <summary>`:

- Types: `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `style`, `build`, `ci`, `chore`, `revert`.
- Scope is optional and names the affected area (for example `views`, `theme`, `models`).
- Add `!` and a `BREAKING CHANGE:` footer when the change breaks compatibility.
- Summary: imperative, lowercase, no trailing period, at most ~72 characters.
- Choose the type from the actual change, never to make history look nicer.

## Phase 4 — Commit each unit

For every unit:

1. Stage only explicit paths: `git add -- <paths>`. Never use blanket staging (`git add -A`, `git add .`).
2. Inspect `git diff --cached` and confirm it contains exactly that unit and nothing else.
3. Commit with the planned subject and an optional body explaining the why.
4. Move to the next unit.

## Phase 5 — Report

Report:

- The test command and its result, quoted from the actual output.
- Each commit hash and its Conventional Commit subject, with a one-line purpose.
- Any changes deliberately left uncommitted, and why.
- Any gate override the user authorized.

If nothing was committed, explain why. Do not claim checks that were not run.
