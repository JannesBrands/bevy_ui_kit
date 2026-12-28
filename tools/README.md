# Flutter parity reference (vendored)

This directory contains the original Flutter/Dart reference implementation that the Rust crates in this workspace are ported against. It is vendored third-party/reference code, not part of the Rust build. No Cargo target depends on it, and the 1,000-line LOC check does not count it.

## Layout

| Path | What it is |
|---|---|
| `md3_gallery_flutter/` | The Flutter MD3/Cupertino gallery app (`lib/main.dart` plus one file per section) and its tests (`test/capture_*`, `test/interaction_*`, `test/widget_test.dart`). Vendored here as the Flutter parity reference. |
| `material_ui/` | The `material_ui` package, version **1.12.0** (`lib/` implementation + the original `test/` suite that the Rust `flutter_parity_*` tests port), from the pub.dev archive of `flutter/packages` (`packages/material_ui`). BSD-3-Clause, see `material_ui/LICENSE`. The gallery depends on it by path (`../material_ui`), never by fetching it from pub.dev. |

Leaf dependencies of `material_ui` (`collection`, `intl`, `vector_math`, `material_color_utilities`, the Dart `cupertino_ui` package, …) are *not* vendored. They are pinned by `md3_gallery_flutter/pubspec.lock` and fetched from pub.dev by `flutter pub get`, like any Flutter project.

## Running the Flutter side

Requires a Flutter SDK. The gallery pins Dart `^3.14.0` / Flutter `>=3.47.0` via `material_ui`.

```bash
cd tools/md3_gallery_flutter
flutter pub get
flutter test
```

The capture tests (`test/capture_reference_test.dart`,
`test/capture_sections_test.dart`) write reference screenshots under
`screenshots/` inside the gallery (gitignored here as a generated output
location).

## Deliberately not vendored

- Build/generated output: `build/`, `.dart_tool/`, `linux/flutter/ephemeral/`, the 214 MB of capture screenshots and the 47 MB of golden-test failure artifacts that accumulated in the source checkout.
  `flutter pub get` regenerates what is needed; committed-screenshot comparisons are re-captured on demand instead of being stored here.
- The Python comparison framework that used to live next to the gallery in its original source checkout.
  This repository contains no Python tooling by project rule.
- `material_ui`'s `example/`, `test_apps/`, `tool/` and `test_fixes/` folders (published-archive extras, not the library or its tests), and its monorepo-only `flutter_goldens` path dev-dependency (dropped in the vendored `pubspec.yaml`; the three golden tests importing it need a Flutter SDK checkout to run standalone).

## Updating the vendored `material_ui`

1. Download the new pub archive (or copy `packages/material_ui` from a `flutter/packages` checkout at the target version) and replace `tools/material_ui/` (`lib/`, `test/`, and the package meta files), re-applying the `flutter_goldens` pubspec adjustment described above.

2. In `tools/md3_gallery_flutter`, run `flutter pub get` to refresh `pubspec.lock`, then re-run the gallery tests.

3. Reconcile the Rust port: counts in `loc-limit.toml` ratchets and the expectations in `crates/bevy_ui_material/tests/flutter_parity_*.rs` may need updates — that is best done as its own change.
