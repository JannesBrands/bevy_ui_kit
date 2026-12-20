# EnsureVisible

Insert `EnsureVisible` on a descendant that should become visible. `ensure_visible_system` resolves the target's geometry against every enclosing scroll root, innermost first, and animates each root simultaneously rather than chasing painted positions frame by frame. For outer roots it propagates the intersection of the revealed rect with each inner viewport. The request component is removed once applied, but stays while geometry is not yet measurable, and physical deltas are scaled into logical pixels before matching offsets.

Construct requests with `EnsureVisible::new(alignment_x, alignment_y)` for explicit placement, `EnsureVisible::centered()`, `EnsureVisible::minimal()` to reveal only the hidden edge, or `EnsureVisible::flutter_default()` for zero-duration placement with `EasingCurve::Ease`. `keep_visible_at_start()` and `keep_visible_at_end()` limit which direction may scroll. Refine with `.alignment_policy(EnsureVisibleAlignmentPolicy::...)`, `.duration_secs(secs)`, `.curve(...)`, and `.target_rect(origin, size)` to reveal only a sub-rectangle. Legacy constructors default to 100 ms with `EaseInOut`; reduced motion snaps the move. Accessibility uses the same path through `SemanticsScrollIntoView`, translating a `ScrollHint` into an `EnsureVisible` request.

The demo builds a 16-row list with the thirteenth row (12 rows down) highlighted as the target and offers four buttons: **Reveal target · minimal** (`EnsureVisible::minimal()`, 0.25 s), **Reveal target · centered** (`EnsureVisible::centered()` with `EaseInOut`, 0.3 s), **Reveal target · start** (`EnsureVisible::new(0.0, 0.0)`, 0.25 s), and **Reveal first row** (`EnsureVisible::centered()`, 0.25 s). The request is scroll-side only: it never dispatches pointer events or changes focus. Known limitations: `target_rect` is expressed as fractions of the target rather than intersecting a separate descendant render object, and scroll roots that reject user offsets may still be programmatically animated.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-ensurevisible" title="EnsureVisible interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-ensurevisible)

## Try it

Scroll to the top or somewhere far from the highlighted target row, then press **Reveal target · minimal**, **Reveal target · centered**, and **Reveal target · start** to compare where the row lands and how long the animation takes. Press **Reveal first row** to bring the top row back to the center. Scroll the list manually between tries to see each request resolve the target's current position.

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
