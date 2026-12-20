# Visual Density & Touch Targets

Material visual density is a free `(horizontal, vertical)` pair clamped to `-4.0..=4.0`. `Md3VisualDensity` exposes `STANDARD` (`0/0`), `COMFORTABLE` (`-1/-1`), and `COMPACT` (`-2/-2`), plus `ADAPTIVE_PLATFORM_DENSITY` (`COMPACT` on desktop targets and `STANDARD` elsewhere) and `custom(horizontal, vertical)`. Each density step represents `DENSITY_INTERVAL_DP` (`4 dp`), so the presets reduce minimum sizes by `4`, `8`, and `16 dp`; `base_size_adjustment_dp`, `min_size_delta_x_dp`, `min_size_delta_y_dp`, `vertical_padding_delta_dp`, `effective_min_size_dp`, and `lerp` expose the derived values. The padded tap target starts at `MIN_INTERACTIVE_DIMENSION_DP` (`48 dp`) and shrinks to `44 dp` at comfortable and `40 dp` at compact through `tap_target_width_dp`, `tap_target_height_dp`, and `tap_target_dp`.

`Md3MaterialTapTargetSize` selects the enforcement policy: `Padded` keeps the density-adjusted minimum while `ShrinkWrap` imposes none, with `PLATFORM_DEFAULT` matching Flutter's desktop versus mobile split. `enforce_min_touch_target_with_density(spec, density, tap_target_size)` raises `Md3LayoutSpec` minimum bounds and small fixed widths and heights per axis; `enforce_min_touch_target` is the standard-density compatibility wrapper, and `enforce_min_touch_target_system` applies the resolved per-entity theme policy to interactive entities. The older two-preset `Md3ThemeDensity` remains only as a deprecated migration bridge.

The demo offers `Standard`, `Comfortable`, and `Compact` presets plus `H -0.5`, `H +0.5`, `V -0.5`, and `V +0.5` custom axis steps, toggles `Padded` versus `ShrinkWrap`, and shows a live preview of a filled button, checkbox, switch, filter chip, a `32×24` footprint box, and the density-sized tap-target box, backed by a detailed readout. Percentage and intrinsic size requests are left to the layout engine because their resolved extent is unknown before layout, and `ADAPTIVE_PLATFORM_DENSITY` is chosen from the compile target rather than the runtime window.

## Interactive demo

<iframe src="../../demo/material/?sample=material-visual-density-touch-targets" title="Visual Density & Touch Targets interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-visual-density-touch-targets)

## Try it

Cycle the `Standard`, `Comfortable`, and `Compact` presets, then use the `H -0.5`, `H +0.5`, `V -0.5`, and `V +0.5` buttons to nudge custom density axes independently and watch the live specimens and readout recompute. Toggle `Padded` / `ShrinkWrap` to compare how the tap-target policy changes the enforced `32×24` spec.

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
