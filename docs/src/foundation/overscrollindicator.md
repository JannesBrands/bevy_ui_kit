# OverscrollIndicator

`OverscrollIndicator` is the per-root spec for overscroll paint. It decides what shows when you scroll past an edge. Use `Glow` for an edge band, or `Stretch` for a rubber-band effect.

## Usage

Enable it on a view with `.overscroll_indicator(mode)`. Set the color with `.overscroll_glow_color(color)`. Or insert the component directly.

The inherited `ScrollBehaviorResource::overscroll` switch can spawn the default glow on builder-silent roots. An explicit builder spec always wins.

## Options

The `mode` is one of these values:

| Mode | Effect |
| --- | --- |
| `OverscrollIndicatorMode::None` | The default. No paint. |
| `OverscrollIndicatorMode::Glow` | Paints a glow band at the pulled edge. |
| `OverscrollIndicatorMode::Stretch` | Scales the content around the pulled edge. |

The spec also carries `color`, `show_leading`, and `show_trailing`.

Common variants: `OverscrollIndicator::glow(color)` and `glow_default()`.

## Behaviour

**Glow:** spawns pinned `ScrollOverscrollGlowEdge` bands above the content, using local `ZIndex`. Opacity and size follow Flutter's pull and velocity curves: `glow_opacity_for_pull`, `glow_height_px`, `glow_size_for_pull`, `glow_velocity_clamped`, `glow_opacity_for_velocity`, and `glow_size_for_velocity`. The default glow is white, with a maximum opacity of `0.5`.

**Stretch:** scales the content wrapper's `UiTransform` around the pulled edge. It uses `stretch_for_pull` and the `0.016` intensity curve.

- Clamping views feed rejected excess. Bouncing views feed past-edge travel.
- The `sync_overscroll_indicators_system` advances the curves.
- Reduced motion clears or snaps the paint.

## Accessibility

The scroll root's AccessKit semantics remain the authoritative status.

## Limitations

- Glow is a solid edge band. It approximates Flutter's clipped circle gradient, because there is no shader here.
- Stretch transforms the existing content wrapper.
- Indicators are governed by the root's spec and ancestor clipping.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-overscrollindicator" title="OverscrollIndicator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-overscrollindicator)

## Try it

- The demo shows two side-by-side bouncing scroll views, with 12 rows each. Each is taller than the `220 px` viewport.
- On the left, `OverscrollIndicatorMode::Glow` uses a custom accent glow color.
- On the right, `OverscrollIndicatorMode::Stretch` scales the content wrapper.
- Both enable the scrollbar. Drag or fling past the top or bottom edge to see the indicator.
- Pull firmly past either boundary to compare the two indicators.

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
