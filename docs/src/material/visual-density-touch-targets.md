# Visual Density & Touch Targets

Visual density sets how compact Material controls are. Use it to choose a standard, comfortable, or compact layout. Set a tap-target policy to control the minimum size of interactive controls.

## Usage

`Md3VisualDensity` is a free `(horizontal, vertical)` pair. Each value is clamped to `-4.0..=4.0`. Pick a preset, or call `custom(horizontal, vertical)` for a custom pair.

Pass a density and a tap-target size to `enforce_min_touch_target_with_density(spec, density, tap_target_size)`.

`enforce_min_touch_target` is a compatibility wrapper for standard density. `enforce_min_touch_target_system` applies the resolved per-entity theme policy to interactive entities.

## Options

| Method | Effect |
| --- | --- |
| `STANDARD` | Density pair (`0/0`). |
| `COMFORTABLE` | Density pair (`-1/-1`). |
| `COMPACT` | Density pair (`-2/-2`). |
| `ADAPTIVE_PLATFORM_DENSITY` | `COMPACT` on desktop targets. `STANDARD` elsewhere. |
| `custom(horizontal, vertical)` | Custom pair, clamped to `-4.0..=4.0`. |

These methods expose the derived values: `base_size_adjustment_dp`, `min_size_delta_x_dp`, `min_size_delta_y_dp`, `vertical_padding_delta_dp`, `effective_min_size_dp`, and `lerp`.

The padded tap target starts at `MIN_INTERACTIVE_DIMENSION_DP` (`48 dp`). It is `44 dp` for `COMFORTABLE` and `40 dp` for `COMPACT`. Read it with `tap_target_width_dp`, `tap_target_height_dp`, or `tap_target_dp`.

`Md3MaterialTapTargetSize` selects the enforcement policy:

- `Padded` keeps the density-adjusted minimum.
- `ShrinkWrap` imposes no minimum.
- `PLATFORM_DEFAULT` matches Flutter's desktop versus mobile split.

## Behaviour

Each density step is `DENSITY_INTERVAL_DP` (`4 dp`). `STANDARD` reduces minimum sizes by `0 dp`. `COMFORTABLE` reduces them by `4 dp`. `COMPACT` reduces them by `8 dp`.

`enforce_min_touch_target_with_density(spec, density, tap_target_size)` raises `Md3LayoutSpec` minimum bounds per axis. It also raises small fixed widths and heights per axis.

The demo offers `Standard`, `Comfortable`, and `Compact` presets. It also offers `H -0.5`, `H +0.5`, `V -0.5`, and `V +0.5` custom axis steps. It toggles `Padded` versus `ShrinkWrap`.

The live preview shows a filled button, a checkbox, a switch, and a filter chip. It also shows a `32×24` footprint box and the density-sized tap-target box. A detailed readout backs the preview.

## Limitations

- Percentage and intrinsic size requests are left to the layout engine. Their resolved extent is unknown before layout.
- `ADAPTIVE_PLATFORM_DENSITY` is chosen from the compile target. It is not chosen from the runtime window.
- The older two-preset `Md3ThemeDensity` remains only as a deprecated migration bridge.

## Interactive demo

<iframe src="../../demo/material/?sample=material-visual-density-touch-targets" title="Visual Density & Touch Targets interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-visual-density-touch-targets)

## Try it

- Cycle the `Standard`, `Comfortable`, and `Compact` presets.
- Use `H -0.5`, `H +0.5`, `V -0.5`, and `V +0.5` to nudge custom density axes independently. Watch the live specimens and readout recompute.
- Toggle `Padded` / `ShrinkWrap`. Compare how the tap-target policy changes the enforced `32×24` spec.

## Minimal example

```rust
use bevy_ui_material::core::a11y::enforce_min_touch_target_with_density;
use bevy_ui_material::core::layout::{Md3LayoutSpec, Md3SizeMode};
use bevy_ui_material::{
    Md3MaterialTapTargetSize, Md3Theme, Md3VisualDensity,
};

let theme = Md3Theme::default()
    .with_visual_density(Md3VisualDensity::COMPACT)
    .with_material_tap_target_size(Md3MaterialTapTargetSize::Padded);
let mut spec = Md3LayoutSpec::default()
    .with_width(Md3SizeMode::Fixed(32.0))
    .with_height(Md3SizeMode::Fixed(24.0));
let changed = enforce_min_touch_target_with_density(
    &mut spec,
    theme.visual_density,
    theme.material_tap_target_size,
);
assert!(changed);
assert_eq!(theme.visual_density.tap_target_dp(), 40.0);
```
