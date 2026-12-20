# md3_gallery_flutter (vendored Flutter parity reference)

This is the Flutter gallery app that the Rust workspace in this repository
is ported against: the widget sections under `lib/sections/` mirror the
Bevy gallery in `crates/material-design-3-examples`, built on the vendored
`material_ui` 1.12.0 package in `../material_ui/`.

It is vendored with build output, captured screenshots and golden-failure
artifacts removed. See `../README.md` for provenance, layout, how to run
the parity driver test (`test/parity_interaction_driver_test.dart`), and
what was deliberately not vendored.

## Licensing

The gallery's own Dart code is part of the workspace and is dual-licensed
under MIT OR Apache-2.0 (see `LICENSE-MIT` and `LICENSE-APACHE` in this
directory). Its dependencies and vendored assets keep their upstream
licenses:

- `material_ui` 1.12.0 in `../material_ui/`: BSD-3-Clause (see
  `../material_ui/LICENSE`).
- `assets/fonts/Inter-Variable.ttf`: SIL Open Font License 1.1 (see
  `assets/fonts/OFL-1.1-Inter.txt`).
- `web/favicon.png` and `web/icons/*.png`: original icons generated for
  this workspace under MIT OR Apache-2.0.
