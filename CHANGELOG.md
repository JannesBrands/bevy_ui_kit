# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Fixed

- Disabled controls leave the tab order: a parked `TabIndex` and focus ring
  are restored when the control is enabled again (a disabled 24-hour time
  picker previously kept 27 dead tab stops).
- Disabled `Md3DropdownMenu` and `Md3DropdownButton` arrows paint `onSurface`
  at 38 % (or the explicit `disabled_color`) instead of the opaque enabled
  colour.
- 12-hour time pickers show both `AM` and `PM` with the active period
  highlighted in portrait dial and input mode (like Flutter's day-period
  column), instead of a single badge that only showed the current period.
  `day_period_background_color` now fills the unselected half in every
  orientation, and `period_badge_text_color` is the fallback label role of
  both halves.
- A font glyph registered in `Md3IconRegistry` for a custom `Md3IconId`
  now drives rendered icon text nodes at runtime (registration after spawn
  works without respawning); registered textures remain unsupported by
  text-based icon slots and are documented as such.
- The date-picker year grid shows one ten-year decade per page (it
  previously showed twelve years while paging by ten, repeating two
  years per turn), and its paging chevrons disable when no earlier or
  later selectable year exists.
- Unselected chips no longer reserve layout space for an invisible
  checkmark; the checkmark slot now stays hidden unless the chip is
  selected or its reverse transition is still running.
- The search view panel keeps its themed background (from
  `Md3SearchViewThemeData` or `Md3Theme::search_view_theme`) across
  typed-query updates instead of reverting to the style default;
  themed elevation and shape follow the same update.
- `CupertinoButton` keeps its pressed look when the pointer moves
  inside it on HiDPI displays and at non-default `UiScale` values.
- Chip labels truncate with an ellipsis inside a narrow parent: the
  label carries one-line `UiTextLimits` and the chip root/paint shrink
  (down to the tap-target floor) instead of overflowing.
- `Md3Autocomplete` no longer swallows the next input after selecting
  the option that already equals the field text; the options refresh
  on every edit following a selection.
- Overlay entries covered by an opaque entry restore exactly when it is
  removed: a `Node` inserted while covered keeps its `display` instead
  of staying `Display::None`, and an `AccessibilityNode` created by the
  occlusion is removed instead of being left visible on the entry.
- All named `Md3IconId` variants resolve through the one shared
  `MATERIAL_SYMBOL_GLYPHS` table (13 icons such as `filter_list`, `sort`,
  `clear`, `visibility_off`, and `navigate_before` previously rendered as a
  bullet in chips, menus, lists, and text fields while buttons drew them
  correctly).
- Disabled checkboxes, switches, and radio buttons repaint on theme changes
  like enabled ones instead of keeping the previous scheme's fixed colours.
- Despawning a Cupertino widget while a theme refresh is queued no longer
  panics the app: the button, nav bar, tab bar, and context menu refresh
  systems queue their background/foreground and text-style component writes
  with the fallible `try_insert`/`try_remove` variants.
- Data-table sort arrows keep full opacity while rotating to the new
  direction and fade out on the forward `fastOutSlowIn` curve like
  Flutter's `_SortArrow` (previously dipped to half opacity
  mid-rotation and faded out on a flipped curve).
- `Md3Tooltip` surfaces paint in the tooltip z-layer above page content,
  stay visible while moving from the trigger onto rich action links, ignore
  unrelated page-ancestor hover, and dismiss on a second tap in `Tap` mode.
- The `material-md3tooltip` sample sizes rich tooltip cards to their content
  (280 dp) instead of the oversized 440 dp workaround.
- `CupertinoAlertDialog` two-button actions now share the row equally
  (zero flex basis) and stack when either label exceeds its half-row slot.
- `CupertinoNavigationBar` no longer pads the trailing slot when it is
  empty, so a centred title stays centred without a trailing widget.

### Changed

- `Md3SideSheet` places its drag-handle strip at the interior edge for both
  docked sides and gains `spawn_with_content` closure spawning (parity with
  `Md3BottomSheet`); the `material-md3carousel` sample centers its item
  labels on per-item fills so the 28 dp item radius no longer clips them.
- `Md3BottomSheet` now matches Flutter's `BottomSheet` defaults: content-sized
  by default, modal sheets capped at 9/16 of the parent unless
  `scroll_controlled` is set, drag gestures only move toward dismissal (no
  upward detent expansion), and dismissal uses half the measured sheet height
  without a 48 dp floor. Explicit fraction/multi-detent sizing remains
  available as a crate extension.

## [0.1.0] - 2026-12-20

First public release of the unified workspace for Bevy 0.20 and Rust 1.100+
(edition 2024).

### Added

- Three crates in one Cargo workspace:
  - `bevy_ui_foundation` — design-system-agnostic UI primitives: fluent
    layout (`Row`, `Column`, `Stack`, flex/grid/table/flow, …), display
    and clipping, input/gestures/forms, scrolling and virtual lists/grids,
    motion (springs, timed animations, Flutter easing curves), reactive ECS
    bindings, and an accessibility bridge. Register with
    `UiFoundationPlugin`.
  - `bevy_ui_material` — Material Design 3 foundations (HCT color schemes
    and tones, typography, shape, elevation, motion), the full component
    set (actions, communication, containment, navigation, selection, text
    inputs), ripple and shape-morph effects, optional `serde` derives, and
    an optional `default-assets` feature that embeds Roboto and Noto Sans.
    Register with `Md3Plugin`.
  - `bevy_ui_cupertino` — Cupertino (Apple Human Interface Guidelines)
    components, foundations, pickers, navigation, selection, and text
    inputs built on `bevy_ui_foundation`. Register with `CupertinoPlugin`.
- Unified `gallery` example and a pointer-replay parity interaction driver
  in the unpublished `material-design-3-examples` crate.
- Interactive WebAssembly widget samples plus an English guide for every
  widget in `docs/`, with one manifest (`samples/manifest.toml`) driving
  docs, routes, and WASM builds.
- Vendored Flutter parity reference under `tools/` (`material_ui` 1.12.0,
  the Flutter gallery, interaction scenarios, and committed object-snapshot
  baselines) and an `xtask parity-diff` budget gate.
- Native Rust developer tooling: a 1,000 non-test-LOC limit per source file
  (`xtask loc-check`), sample manifest/router validation (`xtask
  samples-check`), and CLI/API consistency checks.
- Pre-commit hooks (zero-dependency `.githooks` and `pre-commit` framework)
  and GitHub Actions CI covering formatting, Clippy with warnings denied,
  tests across feature sets, rustdoc, MSRV, package contents, TOML
  formatting, spell checking, `cargo-deny`, and `cargo-audit`.
- `bevy_ui_foundation`'s ICU4X-backed localized date module behind the
  default-on `date` feature.

### Changed

- Workspace lint policy denies `unsafe_code`, `missing_docs`, unwraps in
  library sources, and the Clippy `all`/`pedantic`/`nursery`/`cargo`
  groups, with targeted documented allowances only where required.
- The foundation layer is shared by both design systems; `bevy_ui_material`
  and `bevy_ui_cupertino` never depend on each other.
- Documentation includes compiling crate-level quickstart examples, and
  docs.rs builds `bevy_ui_material` with `default-assets`.

### Removed

- Pre-release deprecated helpers and obsolete aliases ahead of the first
  release (deprecated foundation focus/shortcut/form/scrollbar helpers,
  obsolete MD3 elevation overlay helpers, HCT tone helpers, Cupertino
  `MONTH_NAMES`, and the unused `unicode-width` dependency).

[Unreleased]: https://github.com/JannesBrands/bevy_ui_kit/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/JannesBrands/bevy_ui_kit/releases/tag/v0.1.0
