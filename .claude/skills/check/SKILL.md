---
name: check
description: Claw Control quality gate before calling anything done or committing - cargo fmt, clippy with -D warnings and the workspace tests, same as CI. Use it after any code change.
---

# Check

Run, in this order, from the repo root, and stop at the first failure:

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

If the change touches `.claude/hooks/`, also run `node .claude/hooks/guard.test.mjs`.

- `cargo fmt` fixes formatting; if it changed files, say so.
- If clippy or the tests fail: fix the cause, do not silence the warning (`#[allow(...)]` only with the reason written in a comment).
- Report one line per step: OK or the summarized error.
- CI (`.github/workflows/ci.yml`) also runs `cargo build --release -p claw-control`; run it only if the change touches `crates/app` or dependencies.
