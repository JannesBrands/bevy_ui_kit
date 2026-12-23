# Contributing

Contributions are welcome.

This workspace targets Bevy 0.20 and Rust 1.100+ (edition 2024).

By participating, you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

Please report security issues privately as described in [SECURITY.md](SECURITY.md).

## Contents

- [Development setup](#development-setup)
- [Git hooks](#git-hooks)
- [Branching and commit style](#branching-and-commit-style)
- [Before submitting](#before-submitting)
- [Pull requests](#pull-requests)
- [Code size limit (1,000 non-test LOC)](#code-size-limit-1000-non-test-loc)
- [Dependency security and license checks](#dependency-security-and-license-checks)

## Development setup

- Rust 1.100, pinned in `rust-toolchain.toml` (channel `1.100`, default profile).
  The default profile provides the `rustfmt` and `clippy` components.
- On Linux, building and testing needs Bevy's windowing/rendering libraries (ALSA, udev, Wayland/X11 development libraries).
  See `.github/workflows/ci.yml` for the exact package list used in CI.
- Optional but recommended: `cargo-audit`, `cargo-deny`, `typos`, `taplo`, and the `pre-commit` framework.
  CI installs and runs all of them.
  Locally, the `.githooks` hook runs `cargo deny --all-features check`, `cargo audit`, `typos`, and `taplo fmt --check` only when those tools are on `PATH`.
  It fails the commit if either security check fails.
  Install the security tools with:

  ```bash
  cargo install --locked cargo-audit cargo-deny
  ```

- All repository tooling is native Rust or Bash.
  There is no Python anywhere in this repo: no `.py` files and no Python tooling.
  Do not add any.
- Optional, only for the Flutter parity reference: install a Flutter SDK to run the vendored Dart gallery and its parity driver test under `tools/` (see `tools/README.md`).
  That Dart code is the upstream reference implementation this workspace is ported against, not repo tooling.
  No Cargo build depends on it.

## Git hooks

Two equivalent setups are supported; pick one:

```bash
# Option 1: zero-dependency hook shipped in this repo (bash + git + Cargo;
# also runs cargo-deny / cargo-audit / typos / taplo when installed)
git config core.hooksPath .githooks

# Option 2: pre-commit framework (see .pre-commit-config.yaml for the full
# hook list, including the upstream generic file checks)
pre-commit install
pre-commit run --all-files
```

The hooks are a fast local subset of CI, not the full suite.

Neither setup runs `cargo test`. CI does.

Both setups run:

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo run --quiet -p xtask -- loc-check`
- `cargo deny --all-features check`
- `cargo audit`

In the framework setup, deny and audit run unconditionally.

In the zero-dependency setup, they run only when the tools are on `PATH`.

The zero-dependency hook additionally:

- checks staged changes for conflict markers,
- runs `typos` and `taplo fmt --check` when those tools are installed,
- generates `Cargo.lock` first when that (gitignored) file is missing, because both security checks scan it.

The zero-dependency hook needs only `bash`, `git`, and Cargo.
The `cargo-deny`, `cargo-audit`, `typos`, and `taplo` tools on `PATH` also run when installed.

The pre-commit framework setup instead adds:

- the generic file checks from `.pre-commit-config.yaml`: trailing whitespace, end-of-file fixer, YAML/TOML validity, merge-conflict markers, large-file check, and line-ending check,
- a warnings-denied `cargo doc`.

It has no `typos` or `taplo` hooks.

CI (`.github/workflows/ci.yml`) runs everything: tests, doc, `typos`, `taplo`, the deny/audit checks, plus the MSRV, feature-matrix, and package-contents jobs.

All CI jobs run on `ubuntu-latest`, regardless of what is installed locally.

The CI coverage job reports into the job log only and does not block.

## Branching and commit style

`main` is protected: direct pushes are disabled, including for admins.

Every change lands through a pull request targeting `main`.

- Create a topic branch from the latest `main`: `<type>/<short-kebab-case-summary>`, where `<type>` is one of `feat`, `fix`, `docs`, `refactor`, `test`, `chore`, or `perf`.
  Examples: `fix/nested-scroll-gesture-sticky`, `docs/branching-style`.
- Commit messages follow Conventional Commits (`fix: …`, `feat: …`, `docs: …`, optional scope), with an imperative subject and a body that explains the motivation when useful.
- Keep pull requests focused; split unrelated changes into separate PRs.
- `main` keeps a linear history: PRs are merged with GitHub's **Rebase and merge** (fast-forward-equivalent).
  Merge commits and squash merging are disabled in the repository settings, and linear history is required by branch protection.
- Keep your branch reasonably fresh: rebase it onto `main` (`git fetch origin && git rebase origin/main`) rather than merging `main` into the branch.
  If a conflict occurs, resolve it in the rebase and push the rebased branch with `git push --force-with-lease`.
- Required status checks are not strict: a pull request does not have to be up to date with `main` to merge.
  GitHub rebases the PR's commits onto the latest `main` at merge time (**Rebase and merge**), so a branch that fell behind only needs a rebase when GitHub reports a real conflict (or when the checks must be re-run on newer base code).
- The `CI` workflow runs on every pull request targeting `main`, on merge-queue groups, and on manual dispatch.
  It is not triggered by pushes to `main`, so merging a validated PR does not re-run the same suite.
- The `Docs + Widget Samples` workflow builds docs and samples on PRs and merge-queue groups.
  It deploys GitHub Pages only from `main` (or a manual dispatch).

## Before submitting

Run the full verification suite locally before submitting.

All commands must pass with zero warnings.

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo test -p bevy_ui_material --all-features
cargo test -p bevy_ui_foundation --no-default-features
cargo test -p material-design-3-examples --examples
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features
cargo check -p bevy_ui_foundation --no-default-features
cargo check -p bevy_ui_material --no-default-features
cargo check -p bevy_ui_material --no-default-features --features bevy_ui_backend
cargo deny --all-features check  # if cargo-deny is installed; always runs in CI
cargo audit        # if cargo-audit is installed; always runs in CI
typos              # if typos is installed; always runs in CI
taplo fmt --check  # if taplo is installed; always runs in CI
cargo run --quiet -p xtask -- loc-check --summary
```

Lint and format configuration:

- `rustfmt.toml` (stable options only) for formatting.
- `clippy.toml` (`msrv = "1.100"` plus `doc-valid-idents` domain terms) and the workspace lints for clippy.
- `deny.toml` (advisories, licenses, bans, sources) for cargo-deny.
- `.cargo/audit.toml` (advisory ignores; currently only the unmaintained transitive `ttf-parser`) for cargo-audit.
- `typos.toml` for spelling and `taplo.toml` for TOML formatting.

`.editorconfig` sets UTF-8/LF/final-newline, 4-space indents for `.rs`/`.toml`, and 2-space indents for `.yml`/`.yaml`/`.md`/`.json`.

Notes:

- Run Cargo commands one at a time.
  The dev profile optimizes dependencies (`[profile.dev.package."*"]`), so parallel Cargo invocations against the same `target/` directory only contend on the build lock and memory.
  Keep `[profile.dev]` at `debug = "line-tables-only"`.
- `src/` is lint-clean by policy: `unsafe_code` is forbidden, unwraps and expects are denied, and Clippy's `all`, `pedantic`, `nursery`, and `cargo` groups plus curated restriction lints are all at `deny`.
- Prefer fixing a lint over adding an allowance.
  Where an allowance is genuinely unavoidable (for example a public API field layout mirroring Flutter), add a targeted `#[allow(..., reason = "...")]` at the item, not a crate-level allow.
- Integration tests in `tests/` may use targeted header allows for test-assertion lints (`unwrap_used`, `expect_used`, `panic`, …) because a failing assertion there is a test failure, not a production panic.
- Public items need doc comments (`missing_docs` is denied), and doc links must resolve (`RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features`).
- Keep the layering intact: `bevy_ui_cupertino` and `bevy_ui_material` build on `bevy_ui_foundation` and never depend on each other (the gallery example is the only place both design systems meet).

## Pull requests

- Keep changes focused, and describe behavior changes in the pull request and the commit message.
  Do not edit `CHANGELOG.md`: its entries are written once per release, so that parallel pull requests do not conflict.
- Make sure `git status` is clean apart from your intended changes (the repository ignores `/target` and `Cargo.lock`).
- Rebase onto `main` when GitHub reports a conflict, then re-run the required checks before merging; direct pushes and merge commits on `main` are rejected.

## Code size limit (1,000 non-test LOC)

No Rust source file under `crates/` or `xtask/` may exceed 1,000 non-test code lines.

Non-test means non-blank, non-comment lines outside `#[cfg(test)]` items.

`loc-limit.toml` sets `max_lines = 1000` and `include_roots = ["crates", "xtask"]`.

`exclude_dirs` excludes only `benches/` and `target/`.

The rule applies workspace-wide, including `tests/` and `examples/` files (for example in `crates/material-design-3-examples`).

Inline `#[cfg(test)]` items in `src/` files do not count, so a `src/` file may exceed 1,000 total lines when the excess is test code.

The rule is enforced by the native Rust `xtask` binary in the Git hooks, the pre-commit framework, and the `loc` CI job.

`xtask` parses each file with `syn`, blanks inline `#[cfg(test)]` items in the original text, and reads `loc-limit.toml` with the `toml` crate.

It counts the remainder with a built-in Rust line counter matching the `tokei` library's Rust semantics, so no `tokei` dependency or binary install is needed.

```bash
cargo run --quiet -p xtask -- loc-check --summary
```

If a file is over the limit, refactor it into submodules/subfolders or deduplicate it.

The only alternative is a reasoned ratchet in `loc-limit.toml`: an `[exceptions."crates/.../file.rs"]` entry with `max_lines` set to the file's exact current non-test count (no slack) and a non-empty `reason`.

Ratcheted files must not grow further.

An exception becomes stale (and fails the check) once its file no longer exists or drops to 1,000 lines or fewer, so remove it then.

New files over the limit are blocked immediately.

Two Material modules are currently ratcheted there until they are split.

## Dependency security and license checks

CI gates every pull request and merge-queue group on two RustSec-backed checks, on top of the license/ban/source policy in `deny.toml`:

- `cargo deny --all-features check` (cargo-deny, `deny.toml`; CI job `deny` via `EmbarkStudios/cargo-deny-action@v2`): advisories, licenses, banned/duplicated crates, and crate sources.
- `cargo audit` (cargo-audit, `.cargo/audit.toml`; CI job `audit`): scans `Cargo.lock` against the RustSec advisory database.

Because `Cargo.lock` is gitignored for this library workspace, the CI job runs `cargo generate-lockfile` first.

Locally, generate it the same way if it is missing.

Install both tools once with `cargo install --locked cargo-audit cargo-deny`, then run them locally, one Cargo command at a time:

```bash
cargo generate-lockfile          # only if Cargo.lock is missing
cargo audit
cargo deny --all-features check
```

Both must exit 0.

The single current `cargo audit` ignore, `RUSTSEC-2026-0192` in `.cargo/audit.toml`, covers the unmaintained `ttf-parser` crate.

It is transitive via `winit`/Bevy 0.20 and the advisory offers no fixed upgrade, so it cannot be upgraded away here.

Remove the ignore once upstream moves off `ttf-parser`.

Do not add new ignores without a comment at the entry explaining why the advisory cannot be fixed in this workspace.

Genuine vulnerabilities in direct or upgradeable transitive dependencies must be fixed, not ignored.
