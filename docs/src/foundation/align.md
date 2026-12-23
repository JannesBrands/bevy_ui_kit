# Align

`Align` positions its children with an explicit `Alignment`. Use it when a child must sit at a set place in its parent.

## Usage

Create it with `.new(alignment)`. The default size is `100%` on both axes.

Pass one physical alignment: `TopLeft`, `TopCenter`, `TopRight`, `CenterLeft`, `Center`, `CenterRight`, `BottomLeft`, `BottomCenter`, or `BottomRight`.

Or build a continuous alignment with `Alignment::custom(x, y)` or `Alignment::Custom { x, y }`. `-1.0` is the leading or top edge. `0.0` is the centre. Values outside `-1.0..=1.0` extrapolate past the edge.

## Options

| Method | Effect |
| --- | --- |
| `.new(alignment)` | Set the placement. Size defaults to `100%` on both axes. |
| `.width_factor(factor)` | Shrink-wrap width to `factor` times the child width. |
| `.height_factor(factor)` | Shrink-wrap height to `factor` times the child height. |
| `.alignment_directional(...)` | Use a direction-aware alignment. See Behaviour. |

## Behaviour

### Placement

Continuous alignments are placed fractionally at runtime with `Alignment::along_offset`. Discrete alignments use layout keywords.

Alignment changes placement only. It never changes semantic order or focus order.

### Directional alignment

`AlignmentDirectional` has start and end variants such as `TopStart`, `CenterEnd`, and `BottomEnd`, plus `Custom`. `.resolve(TextDirection)` resolves the horizontal axis.

Widgets with `.alignment_directional(...)`, such as `Stack` and `IndexedStack`, mirror start and end under RTL. `Directionality` supplies the ambient fallback.

## Limitations

- An explicit width or height wins over the factor on that axis. The factor is dropped.
- Factors resolve in `PostLayout` via `sync_sizing_boxes_system`. The size lags by one frame.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-align" title="Align interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-align)

## Try it

- Click **Cycle alignment**. The child moves through `TopLeft`, `Center`, and `BottomRight` inside the `260×112` frame.
- Note the limits. The demo has no `3×3` grid, factor sliders, custom alignment, or RTL toggle.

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
