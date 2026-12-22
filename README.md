# bevy_ui_kit

A unified Cargo workspace of Bevy 2D UI crates: a design-system-agnostic
foundation layer plus Material Design 3 and Cupertino (Apple HIG) widget
libraries built on top of it. Zero-macro, fluent builders and ECS-native
runtime systems throughout — no proc-macro UI DSL.

## Architecture

```mermaid
flowchart TB
    md3["bevy_ui_material<br/>Material Design 3 widgets, themes, color/typography"]
    cupertino["bevy_ui_cupertino<br/>Cupertino (Apple HIG) widgets, foundations, themes"]
    foundation["bevy_ui_foundation<br/>Layout, display, input/gestures, scrolling/virtual lists<br/>Motion and ECS-native reactive primitives"]
    md3 -->|depends on| foundation
    cupertino -->|depends on| foundation
```

| Crate | Role |
|---|---|
| [`bevy_ui_foundation`](crates/bevy_ui_foundation) | Design-system-agnostic base layer: fluent layout (`Row`, `Column`, `Stack`, …), display, gestures/forms, scrolling and virtual lists, motion/springs, and reactive ECS bindings. Register `UiFoundationPlugin`. |
| [`bevy_ui_material`](crates/bevy_ui_material) | Standalone Material Design 3 library: foundations (color/HCT, typography, shape, elevation, motion), the full component set (actions, communication, containment, navigation, selection, text inputs), and effects (ripple, shape morph). Register `Md3Plugin`. |
| [`bevy_ui_cupertino`](crates/bevy_ui_cupertino) | Standalone Cupertino library following the Apple Human Interface Guidelines: actions, containment, feedback, navigation, pickers, selection, and text inputs, built on `bevy_ui_foundation`. Register `CupertinoPlugin`. |

`bevy_ui_material` and `bevy_ui_cupertino` never depend on each other in the
libraries themselves; both re-export the foundation layer as
`bevy_ui_material::foundation` / `bevy_ui_cupertino::foundation`. The unified
gallery example (in the separate `material-design-3-examples` crate)
renders both design systems side by side.

## Compatibility

| Crates | Bevy | Rust |
|---|---|---|
| 0.1.0 | 0.20 | 1.100+ (edition 2024) |

## Quickstart

Foundation primitives:

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, UiFoundationPlugin))
        .add_systems(Startup, spawn_ui)
        .run();
}

fn spawn_ui(mut commands: Commands) {
    Column::new()
        .gap(12.0)
        .padding(16.0)
        .child(UiText::new("Hello, bevy_ui_kit"))
        .child(Row::new().gap(8.0).child(Spacer::new()))
        .spawn_into(&mut commands, None);
}
```

Design systems (either or both; the plugins are idempotent):

```rust
use bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins,
            bevy_ui_material::Md3Plugin,
            bevy_ui_cupertino::CupertinoPlugin,
        ))
        .run();
}
```

Add the crates you need to your `Cargo.toml`. Until the crates are
published on crates.io, depend on the repository tag:

```toml
[dependencies]
bevy_ui_foundation = { git = "https://github.com/JannesBrands/bevy_ui_kit", tag = "v0.1.0" }
bevy_ui_material = { git = "https://github.com/JannesBrands/bevy_ui_kit", tag = "v0.1.0" }
bevy_ui_cupertino = { git = "https://github.com/JannesBrands/bevy_ui_kit", tag = "v0.1.0" }
```

Once the crates are published to crates.io, version requirements such as
`bevy_ui_foundation = "0.1"`, `bevy_ui_material = "0.1"`, and
`bevy_ui_cupertino = "0.1"` work equivalently.

## Gallery

The unified showcase renders the foundation catalog plus both design
systems. Fonts and the demo sprite live in the workspace-root `assets/`
directory and are resolved relative to the `material-design-3-examples`
crate manifest, so the example works standalone from a fresh checkout:

```bash
cargo run -p material-design-3-examples --example gallery
```

## Interactive samples

Every public widget in `bevy_ui_foundation`, `bevy_ui_material`, and
`bevy_ui_cupertino` has an English guide with an embedded interactive WASM demo on
the widget samples site:

- Docs and samples: <https://jannesbrands.github.io/bevy_ui_kit/samples/>
- API reference (rustdoc): <https://jannesbrands.github.io/bevy_ui_kit/api/>
- Sample manifests and docs source live in `samples/manifest.toml` and `docs/`.

The samples compile into three feature-gated family binaries under
`crates/widget_samples`:

```bash
# Build one family binary with Trunk
cargo run --quiet -p xtask -- samples-build --family foundation --release

# Build all three family binaries
cargo run --quiet -p xtask -- samples-build --all --release

# Verify manifest, prose, iframe targets, and route registration
cargo run --quiet -p xtask -- samples-check
```

## Workspace layout

```
crates/
  bevy_ui_foundation/   # design-system-agnostic base primitives
  bevy_ui_cupertino/         # Cupertino (Apple HIG) widgets
  bevy_ui_material/    # Material Design 3 widgets
  material-design-3-examples/ # gallery + parity driver examples
  widget_samples/       # interactive WASM widget samples (3 family binaries)
docs/                   # mdBook docs site with one guide per widget sample
samples/manifest.toml   # sample IDs, routes, docs paths, iframe targets
assets/                 # gallery fonts and demo sprite
```

## Development

Set up the pre-commit hooks in one of two ways:

Zero-dependency hook shipped in this repository (requires only `bash`,
`git`, and Cargo; `cargo-deny`, `cargo-audit`, `typos`, and `taplo` also
run when they are installed on `PATH`):

```bash
git config core.hooksPath .githooks
```

Or the [pre-commit](https://pre-commit.com) framework, which additionally
runs the generic file checks from `.pre-commit-config.yaml`
(trailing whitespace, end-of-file fixer, YAML/TOML validity, merge-conflict
markers, large-file and line-ending checks):

```bash
pre-commit install
pre-commit run --all-files
```

CI (`.github/workflows/ci.yml`, all on `ubuntu-latest`) runs the full
suite: formatting, clippy, tests, documentation, the security/license
checks, spelling, TOML formatting, the LOC limit, plus MSRV,
feature-matrix, and package-contents jobs. The Git hooks above are a
fast subset of that (formatting, clippy, LOC check, and the
security/license checks when the tools are installed; the
pre-commit-framework setup also builds the docs, while the
zero-dependency hook also runs `typos`/`taplo` when present) and never
run the test suite — `cargo-deny`, `cargo-audit`, `typos`, and `taplo`
are optional locally but always exercised in CI. Install the two
security tools with `cargo install --locked cargo-audit cargo-deny`:

| Check | Tool / config | Command |
|---|---|---|
| Formatting | `rustfmt` (`rustfmt.toml`) | `cargo fmt --all -- --check` |
| Lints | `clippy` (`clippy.toml`, workspace lints) | `cargo clippy --workspace --all-targets -- -D warnings` |
| Tests | `cargo test` | `cargo test --workspace` |
| Documentation | `rustdoc` | `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features` |
| Dependencies/licenses | `cargo-deny` (`deny.toml`) | `cargo deny --all-features check` |
| Security advisories | `cargo-audit` (`.cargo/audit.toml`) | `cargo audit` |
| Spelling | `typos` (`typos.toml`) | `typos` |
| TOML formatting | `taplo` (`taplo.toml`) | `taplo fmt --check` |
| Code size limit | `xtask` (`loc-limit.toml`) | `cargo run --quiet -p xtask -- loc-check --summary` |

Both security checks scan `Cargo.lock`, which is gitignored for this
library workspace: the `audit` CI job runs `cargo generate-lockfile`
first, and locally you may need the same step once. The only
`cargo-audit` ignore is `RUSTSEC-2026-0192` (unmaintained `ttf-parser`,
transitive via `winit`/Bevy 0.20 with no fixed upgrade available);
see `.cargo/audit.toml` and [CONTRIBUTING.md](CONTRIBUTING.md).

No Rust file under `crates/` may exceed 1,000 non-test code lines:
lines inside `#[cfg(test)]` items do not count, and the limit applies
workspace-wide including `tests/` and `examples/` (only `benches/` and
`target/` are excluded in `loc-limit.toml`). The native
Rust `xtask` binary strips inline `#[cfg(test)]` code (parsed with `syn`)
and counts the remainder with a built-in Rust line counter matching the
`tokei` library's Rust semantics, so no `tokei` dependency or binary
install is needed. If a file ever exceeds the limit, split it into
submodules/subfolders or deduplicate it; the only alternative is a
reasoned ratchet in `loc-limit.toml` (an `[exceptions]` entry pinned to
the file's exact current count, zero slack, with a required `reason`) —
currently three Material modules are ratcheted there until they are
split, and a ratchet must be removed again once its file is back within
the limit. All repository tooling is native
Rust (`xtask`) or Bash; there is no Python anywhere in this repo.

See [CONTRIBUTING.md](CONTRIBUTING.md) for the full development workflow.


## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)), or
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in this workspace by you, as defined in the
Apache-2.0 license, shall be dual licensed as above, without any
additional terms or conditions.

Bundled gallery fonts in `assets/fonts/` keep their upstream licenses
(full texts next to the binaries, indexed by
`assets/fonts/LICENSE.txt`): Inter and Noto Sans under the SIL Open
Font License 1.1; Roboto and Material Symbols under the Apache
License 2.0; and CupertinoIcons under the MIT license of the Flutter
packages `cupertino_icons` package, whose font file is bundled
byte-identically.

Third-party code ports are attributed in the root `NOTICE` file and in
each publishable crate's `THIRD_PARTY_NOTICES.md`: substantial portions of
all three crates and the Flutter parity tests are ports, translations, or
behavioral mirrors of the Flutter framework and the `material_ui` 1.12.0
package (BSD-3-Clause), and the Material Design 3 color foundations mirror
algorithms from material-color-utilities (Apache-2.0). Full license texts
and copyright notices for those parts travel with each published crate.
Ports and fonts are not covered by the workspace MIT/Apache-2.0 dual
license above.

The interactive samples site distributes font files together with their
license texts; see the [Licenses and third-party notices](https://jannesbrands.github.io/bevy_ui_kit/samples/licenses.html)
page for the workspace and third-party license texts.

Flutter, Material Design, Material Symbols, and Cupertino are trademarks
of their respective owners. This project is not affiliated with or
endorsed by Google, the Flutter project, or Apple.
