# Align

`Align` positions its children according to an explicit `Alignment` and mirrors Flutter's `Align`. Pass one of the nine physical variants — `TopLeft`, `TopCenter`, `TopRight`, `CenterLeft`, `Center`, `CenterRight`, `BottomLeft`, `BottomCenter`, `BottomRight` — or build a continuous alignment with `Alignment::custom(x, y)` / `Alignment::Custom { x, y }`, where `-1.0` is the leading or top edge, `0.0` is center, and values outside `-1.0..=1.0` extrapolate. `.new(alignment)` defaults to full-size `100%` extents on both axes; `.width_factor(factor)` and `.height_factor(factor)` shrink-wrap an axis to that multiple of the child's size at runtime, while explicit width or height wins and drops the factor. Continuous alignments are positioned fractionally at runtime using `Alignment::along_offset`, whereas discrete alignments use layout keywords.

`AlignmentDirectional` provides direction-aware start/end variants such as `TopStart`, `CenterEnd`, and `BottomEnd` plus `Custom`, resolving horizontally through `.resolve(TextDirection)`; widgets that expose `.alignment_directional(...)`, including `Stack` and `IndexedStack`, use it so start and end mirror under RTL, and `Directionality` supplies an ambient fallback. Factors resolve in `PostLayout` via `sync_sizing_boxes_system` with one frame of lag, the shared Bevy sizing boundary.

Alignment changes placement only, never semantic or focus order. In the demo, click **Cycle alignment** to move the Aligned tile through `TopLeft`, `Center`, and `BottomRight` inside the 260×112 frame.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-align" title="Align interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-align)

## Try it

Click **Cycle alignment** to cycle the `Align` child through `TopLeft`, `Center`, and `BottomRight`. The demo has no 3×3 grid, factor sliders, custom alignment, or RTL toggle.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_aligned(mut commands: Commands) {
    Align::new(Alignment::TopRight)
        .w_px(280.0)
        .h_px(160.0)
        .child(
            Container::new()
                .size_px(64.0, 40.0)
                .rounded(8.0)
                .bg(Color::srgb(0.26, 0.45, 0.86)),
        )
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [Center](center.md)
- [Stack](stack.md)
