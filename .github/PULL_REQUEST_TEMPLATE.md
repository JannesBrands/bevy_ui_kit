## Summary

Describe the change and the motivation behind it.

## Changes

- 

## Checklist

- [ ] Branch is named `<type>/<short-kebab-summary>` and rebased on latest `main` (linear history, no merge commits)
- [ ] Commits follow Conventional Commits
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] Relevant tests pass (and `cargo test --workspace` when feasible)
- [ ] `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features`
- [ ] `cargo run --quiet -p xtask -- loc-check --summary` (if Rust files changed)
- [ ] User-visible changes are described above; `CHANGELOG.md` is left alone (written at release)
- [ ] Public items include doc comments and doc links resolve

## Related issues

Closes #
