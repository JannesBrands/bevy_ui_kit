# Optional Default Assets (`default-assets`)

The default build (`default = ["bevy_ui_backend", "serde"]`) carries no font binaries.

All essential UI marks (checkmark, dash, radio dot, ring, chevrons, close) are drawn as geometric primitives from the foreground color.

## What the Feature Enables

With `--features default-assets`, the crate bundles the Roboto and Noto Sans fonts (regular/medium/bold, weights 400/500/700) in `assets/fonts/`.

It registers them as embedded Bevy assets under `embedded://fonts/…`.

Two additional constructors become available:

| API | Behavior |
|---|---|
| `Md3FontRegistry::with_default_assets(&asset_server)` | Returns a registry with Roboto in both the brand and plain slots and Noto Sans as a named fallback family, loading the embedded font handles. |
| `Md3IconRegistry::with_default_assets()` | Registers the built-in Material Symbols codepoint map (Menu, Close, Check, Search, ArrowBack, Home, Settings, Person, Favorite, Star, Info, Warning, CalendarToday, Schedule, PlayArrow, Pause, Refresh, Done, …). |

Both registries remain plain resources.

The library loads nothing automatically and enforces no paths.

Without the feature the registries stay empty.

Widgets fall back to the geometric markers and remain readable.

## Bundled Fonts

`Md3CorePlugin` (when built with `--features default-assets`) registers these embedded assets, so they resolve without any files in the host's asset root:

```text
embedded://fonts/Roboto-Regular.ttf
embedded://fonts/Roboto-Medium.ttf
embedded://fonts/Roboto-Bold.ttf
embedded://fonts/NotoSans-Regular.ttf
embedded://fonts/NotoSans-Medium.ttf
embedded://fonts/NotoSans-Bold.ttf
```

Hosts that call `Md3FontRegistry::with_default_assets` without `Md3CorePlugin` must register the embedded fonts themselves or provide the files at those paths.

`bevy_ui_material` ships the binary files in `assets/fonts/` (packaged with the crate).

The workspace gallery (`cargo run -p material-design-3-examples --example gallery`) loads its fonts from the workspace-root `assets/fonts/` directory.

The examples set the `AssetPlugin` root to `../../assets` through `CARGO_MANIFEST_DIR`, including Inter and Material Symbols, which are not embedded in this crate.

## Material Symbols

The icon map is stored in the source code (`src/core/assets.rs`, `register_material_symbols`) and needs no separate file.

The Material Symbols font itself is not bundled in this crate.

For the codepoints to become visible, the application must register a Material Symbols font as its UI font, for example:

```ignore
let icons = Md3IconRegistry::with_default_assets();
let font = asset_server.load("fonts/MaterialSymbolsRounded.ttf");
// Set the font through the host's usual TextFont configuration.
```

Without an icon font the geometric fallbacks stay active.

## License Notice

The bundled fonts keep their upstream licenses, with full texts in this directory.

The per-file index is in `LICENSE.txt` here and in the workspace-root `assets/fonts/LICENSE.txt`:

- Roboto — Apache License 2.0 (`Apache-2.0.txt`; the fonts' name tables state "Licensed under the Apache License, Version 2.0").
- Noto Sans — SIL Open Font License 1.1 (`OFL-1.1-NotoSans.txt`).

The directory also carries the workspace's license texts for fonts that are not bundled here (Inter, Material Symbols, CupertinoIcons) and the Flutter BSD-3-Clause notice, mirroring the workspace-root `assets/fonts/` index.

See `THIRD_PARTY_NOTICES.md` in this crate for the full Flutter framework / `material_ui` attribution and license text.

Hosts that bundle any of those fonts must include the respective license texts.
