# OverscrollIndicator

`OverscrollIndicator` is the per-root spec for overscroll paint. Its `mode` is `OverscrollIndicatorMode::None` (the default, no paint), `Glow`, or `Stretch`; the spec also carries `color`, `show_leading`, and `show_trailing`. Enable it on a view with `.overscroll_indicator(mode)` and `.overscroll_glow_color(color)`, or insert the component directly. The inherited `ScrollBehaviorResource::overscroll` switch can spawn the default glow on builder-silent roots, while an explicit builder spec always wins. `OverscrollIndicator::glow(color)` and `glow_default()` build common variants.

Glow spawns pinned `ScrollOverscrollGlowEdge` bands above the content using local `ZIndex`, with opacity and size driven by Flutter's pull and velocity curves: `glow_opacity_for_pull`, `glow_height_px`, `glow_size_for_pull`, `glow_velocity_clamped`, `glow_opacity_for_velocity`, and `glow_size_for_velocity`. The default glow is white with a 0.5 maximum opacity. Stretch instead scales the content wrapper's `UiTransform` around the pulled edge using `stretch_for_pull` and the 0.016 intensity curve. Clamping views feed rejected excess; bouncing views feed past-edge travel. `sync_overscroll_indicators_system` advances the curves, and reduced motion clears or snaps the paint.

The demo shows two side-by-side bouncing scroll views with 12 rows each (taller than the 220 px viewport): the left uses `OverscrollIndicatorMode::Glow` with a custom accent glow color, and the right uses `OverscrollIndicatorMode::Stretch` to scale the content wrapper. Both enable the scrollbar and let you drag or fling past either edge to see the indicator. The scroll root's AccessKit semantics remain the authoritative status. Known limitations: glow is a solid edge band approximating Flutter's clipped circle gradient because there is no shader here; stretch transforms the existing content wrapper; and indicators are governed by the root's spec and ancestor clipping.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-overscrollindicator" title="OverscrollIndicator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-overscrollindicator)

## Try it

Drag or fling past the top or bottom edge of the Glow list and watch the accent-colored edge band appear and fade. Do the same in the Stretch list to see the content rubber-band around the pulled edge. Both lists use bouncing physics, so pull firmly past either boundary to compare the two indicators.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_overscroll_view(mut commands: Commands) {
    ScrollView::vertical()
        .physics(ScrollPhysics::Bouncing)
        .always_scrollable(true)
        .overscroll_indicator(OverscrollIndicatorMode::Glow)
        .overscroll_glow_color(Color::srgb(0.55, 0.75, 1.0))
        .child(SizedBox::from_size(320.0, 180.0))
        .spawn_into(&mut commands, None);
}
```
