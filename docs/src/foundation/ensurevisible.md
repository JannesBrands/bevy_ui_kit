# EnsureVisible

Insert `EnsureVisible` on a descendant that should become visible. Use it when scrolling must bring that descendant into view.

## Usage

Insert the component on the target descendant.

- `EnsureVisible::new(alignment_x, alignment_y)` gives explicit placement.
- `EnsureVisible::centered()` centres the target.
- `EnsureVisible::minimal()` reveals only the hidden edge.
- `EnsureVisible::flutter_default()` uses zero duration with `EasingCurve::Ease`.

## Options

| Method | Effect |
| --- | --- |
| `.alignment_policy(EnsureVisibleAlignmentPolicy::...)` | Sets the alignment policy. |
| `.duration_secs(secs)` | Sets the animation duration in seconds. |
| `.curve(...)` | Sets the easing curve. |
| `.target_rect(origin, size)` | Reveals only a sub-rectangle. |
| `keep_visible_at_start()` | Limits which direction may scroll. |
| `keep_visible_at_end()` | Limits which direction may scroll. |

Legacy constructors default to `100 ms` with `EaseInOut`.

## Behaviour

`ensure_visible_system` resolves the target geometry against every enclosing scroll root. It starts with the innermost root. It animates each root at the same time. It does not chase painted positions frame by frame. For outer roots, it propagates the intersection of the revealed rect with each inner viewport.

The request component is removed once applied. It stays while geometry is not yet measurable. Physical deltas are scaled into logical pixels before matching offsets.
- Reduced motion snaps the move.
- The request is scroll-side only. It never dispatches pointer events. It never changes focus.

In the demo, a 16-row list highlights the thirteenth row, 12 rows down, as the target. The buttons are **Reveal target · minimal** (`EnsureVisible::minimal()`, `0.25 s`), **Reveal target · centered** (`EnsureVisible::centered()` with `EaseInOut`, `0.3 s`), **Reveal target · start** (`EnsureVisible::new(0.0, 0.0)`, `0.25 s`), and **Reveal first row** (`EnsureVisible::centered()`, `0.25 s`).

## Accessibility

Accessibility uses the same path through `SemanticsScrollIntoView`. It translates a `ScrollHint` into an `EnsureVisible` request.

## Limitations

- `target_rect` uses fractions of the target. It does not intersect a separate descendant render object.
- Scroll roots that reject user offsets may still be animated by a request.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-ensurevisible" title="EnsureVisible interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-ensurevisible)

## Try it

1. Scroll to the top, or somewhere far from the highlighted target row.
2. Press **Reveal target · minimal**, **Reveal target · centered**, and **Reveal target · start**. Compare where the row lands. Compare how long each animation takes.
3. Press **Reveal first row** to bring the top row back to the center.
4. Scroll the list manually between tries. Each request resolves the target's current position.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn reveal_item(commands: &mut Commands, item: Entity) {
    commands.entity(item).insert(
        EnsureVisible::new(0.0, 0.5)
            .alignment_policy(EnsureVisibleAlignmentPolicy::Explicit)
            .curve(EasingCurve::EaseOut)
            .duration_secs(0.25),
    );
}
```
