# Flutter parity reference (vendored)

This directory contains the original Flutter/Dart reference implementation that the Rust crates in this workspace are ported against.

It is vendored third-party/reference code, not part of the Rust build.

No Cargo target depends on it, and the 1,000-line LOC check does not count it.

## Layout

| Path | What it is |
|---|---|
| `md3_gallery_flutter/` | The Flutter MD3/Cupertino gallery app (`lib/main.dart` plus one file per section) and its tests, including `test/parity_interaction_driver_test.dart`, the pointer-replay driver that renders the gallery per interaction phase and records callbacks/state. Vendored here as the Flutter parity reference. |
| `material_ui/` | The `material_ui` package, version **1.12.0** (`lib/` implementation + the original `test/` suite that the Rust `flutter_parity_*` tests port), from the pub.dev archive of `flutter/packages` (`packages/material_ui`). BSD-3-Clause, see `material_ui/LICENSE`. The gallery depends on it by path (`../material_ui`), never by fetching it from pub.dev. |
| `parity_interaction/scenarios/` | The shared JSON interaction scenarios (per suite: actions, containment, navigation, selection, communication/text inputs, cupertino, base primitives). The Flutter driver resolves them via its default `../parity_interaction/scenarios` candidate relative to `md3_gallery_flutter/`; the Rust `parity_interaction_driver` example consumes the same scenario schema. |
| `parity_interaction/expected/` | Committed Flutter-side object snapshots (`<scenario>/snapshot.json`, one per scenario) used as the baseline for `parity-diff` without needing a Flutter SDK. Regenerate as described under “Object-snapshot diff” below. |

Leaf dependencies of `material_ui` (`collection`, `intl`, `vector_math`, `material_color_utilities`, the Dart `cupertino_ui` package, …) are *not* vendored.

They are pinned by `md3_gallery_flutter/pubspec.lock` and fetched from pub.dev by `flutter pub get`, like any Flutter project.

## Running the Flutter side

Requires a Flutter SDK.

The gallery pins Dart `^3.14.0` / Flutter `>=3.47.0` via `material_ui`.

```bash
cd tools/md3_gallery_flutter
flutter pub get
# Full pointer-replay parity driver (82 tests at the time of vendoring):
PARITY_INTERACTION_OUT=/tmp/parity-out-flutter \
  flutter test test/parity_interaction_driver_test.dart
```

- `PARITY_SCENARIO_DIR` overrides the scenario folder.
- `PARITY_INTERACTION_OUT` overrides the frame/manifest output root (default `screenshots/parity_interaction/` inside the gallery; that directory is gitignored here as a generated output location).

The Rust counterpart is `cargo run -p material-design-3-examples --example parity_interaction_driver`, which replays the same gestures in the Bevy gallery and writes `logs/parity/interaction/bevy/` for comparison against the Flutter output.

Pass `--scenarios-dir tools/parity_interaction/scenarios` to replay the full shared suites instead of the bundled sample.

## Object-snapshot diff

Beyond screenshots and callback logs, both drivers emit a canonical object snapshot per scenario (`parity.snapshot/v1`).

Per phase, the snapshot holds the widget nodes — keyed by the shared `ParityKey`/`ValueKey` where present — with rect, text, a11y/interaction state, family values, and observed callbacks.

The Flutter emitter lives in `md3_gallery_flutter/test/parity_snapshot.dart` and writes `snapshot.json` next to each scenario's `manifest.json`.

The Bevy emitter (`snapshot.rs` in the driver example) writes it next to `bevy_callbacks.json`.

Nodes are scoped to the gallery preview subtree plus overlay roots on both sides.

Diff two snapshot trees object-by-object with:

```bash
# Live: Bevy snapshots vs freshly generated Flutter snapshots
cargo run -p xtask -- parity-diff <bevy-out-dir> <flutter-out-dir>
# CI-style: Bevy snapshots vs the committed Flutter baselines in
# tools/parity_interaction/expected/ (no Flutter SDK needed)
cargo run -p xtask -- parity-diff <bevy-out-dir> tools/parity_interaction/expected
```

The differ matches nodes by alignment id (stable key, else parent + normalized kind + ordinal, with a text-based rescue pass).

It compares fields with per-category tolerances (rect 1.5px, colors, values, callbacks), and exits nonzero on mismatches.

Calibration choices that keep the signal usable:

- invisible subtrees filtered,
- scroll/kind-less containers transparent for parent alignment,
- tier-2 style fields and `a11y.toggled` compared only when both sides extract them,
- container text skipped,
- `kind` mismatches reported but non-failing unless `--strict-kind`.

These choices are documented in `xtask/src/parity_diff.rs`.

Burndown history (82 scenarios at the time):

| Wave | Change | Failing mismatches |
|---|---|---:|
| Initial | First full run | 47,431 |
| Emitter symmetry | Symmetric visibility/claiming predicates on both sides; tiered target resolution; Flutter scroll-reveal mirroring in the Bevy driver; genuine widget fixes it surfaced (double-firing Cupertino button, range-slider thumb jump, slider track mapping) | 10,052 |
| Wave 2 | Gallery text/key alignment; driver callback recording round 2; date-picker change event; carousel snap physics; PUA glyph normalization | 7,868 |
| Wave 3 | Emitter kind rows and claiming-composite text suppression; gallery key wrappers; switch tap box; budget ratchet | 5,850 |
| Wave 4 | After the `parity/impl` foundation merge: driver callback delivery under the arena-lite gestures; snapshot derivations for the merged widget/a11y structures; gallery root/viewport and border accounting | 5,213 |
| Wave 5 | Segmented/tab rects; snapshot taxonomy round 2; Flutter emitter round 2; Cupertino switch drag delivery | 3,872 |
| Wave 6 | Label/text derivation harmonization across both emitters; stepper callback key attribution; split-button intrinsic widths; catalog card rects | 3,305 |

The wave 6 keyed-only subset (`--keyed-only`) is 98.

The only remaining callback mismatches are the carousel expectation-harvest pair.

The tree now holds 83 scenarios; the wave counts above used the 82-scenario set.

Per-suite caps live in `parity-budget.toml` at the repo root, enforced with `--budget parity-budget.toml`.

Remaining volume is mostly anonymous alignment residue in the unfiltered catalog scenarios plus documented gallery-text differences.

Field mismatches on key-matched widgets are the trustworthy signal.

Regenerate numbers any time with the commands above.

`--json` includes per-cause clusters (scroll values, one-sided null values, callback classes).

Regenerate the baselines after changing the Flutter emitter or the vendored `material_ui`:

```bash
cd tools/md3_gallery_flutter
PARITY_INTERACTION_OUT=/tmp/parity-flutter \
  flutter test test/parity_interaction_driver_test.dart
# Copy each <suite>/<scenario>/snapshot.json to
# tools/parity_interaction/expected/<scenario>/snapshot.json (compact
# single-line JSON, as committed), then re-run the differ above.
```

## Deliberately not vendored

- Build/generated output: `build/`, `.dart_tool/`, `linux/flutter/ephemeral/`, the 214 MB of capture screenshots and the 47 MB of golden-test failure artifacts that accumulated in the source checkout.
  `flutter pub get` regenerates what is needed; committed-screenshot comparisons are re-captured on demand instead of being stored here.
- The Python comparison framework (`run_parity_interactions.py`, `mouse_driver.py`, …) that used to live next to the gallery in its original source checkout.
  This repository contains no Python tooling by project rule; its scenario JSONs (included here) are the shared contract, and the Rust driver above is the in-repo replay equivalent.
- `material_ui`'s `example/`, `test_apps/`, `tool/` and `test_fixes/` folders (published-archive extras, not the library or its tests), and its monorepo-only `flutter_goldens` path dev-dependency (dropped in the vendored `pubspec.yaml`; the three golden tests importing it need a Flutter SDK checkout to run standalone).

## Updating the vendored `material_ui`

1. Download the new pub archive (or copy `packages/material_ui` from a `flutter/packages` checkout at the target version) and replace `tools/material_ui/` (`lib/`, `test/`, and the package meta files), re-applying the `flutter_goldens` pubspec adjustment described above.

2. In `tools/md3_gallery_flutter`, run `flutter pub get` to refresh `pubspec.lock`, then re-run the parity driver test.

3. Reconcile the Rust port: counts in `loc-limit.toml` ratchets and the expectations in `crates/bevy_ui_material/tests/flutter_parity_*.rs` may need updates — that is best done as its own change.
