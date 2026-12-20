# ConstraintsTransformBox

`ConstraintsTransformBox` lays its child out under constraints produced by an arbitrary transform closure. Use `ConstraintsTransformBox::new(|incoming| ...)` with a `BoxConstraints -> BoxConstraints` function, or one of the Flutter-style presets: `unmodified()`, `unconstrained()`, `width_unconstrained()`, `height_unconstrained()`, `max_width_unconstrained()`, `max_height_unconstrained()`, and `max_unconstrained()`. The closure receives the priced incoming interval and returns a normalized interval; the runtime normalizes defensively before writing it. `.alignment(Alignment)` places the child inside the outer box, defaulting to centered, and `.clip(bool)` chooses between visible overflow (the default, Flutter's `Clip.none`) and a hard clip.

The widget generalizes `UnconstrainedBox`. It spawns an outer node and an inner node; the inner node receives the transformed incoming constraints in pixels and pins the child against flex shrinking. The outer extent is then clamped to `constrain(child)` per axis, so a freed-axis box reports at most the parent extent while the child can paint beyond it. Presets that remove only maximum width or height keep the incoming minimum bound, matching Flutter's `maxWidthUnconstrained`/`maxHeightUnconstrained` semantics. Children live under the inner node, not directly under the root, and both nodes carry `PassThroughNode` so an enclosing flex container is still found through the wrapper pair.

`sync_escape_boxes_system` prices the ancestor interval in `PostLayout` and writes transformed bounds to the inner node, so spawn-time layout uses initial constraints and the transformed interval lands one layout pass later. Overflow paints visibly unless clipping is enabled; there is no debug overflow indicator. Align continuous `Alignment::Custom` snaps to the nearest discrete alignment. If you only need to free one axis with a simpler builder API, `UnconstrainedBox` is the dedicated shortcut; use this box when the transformation depends on numeric bound math or swaps axes.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-constraintstransformbox" title="ConstraintsTransformBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-constraintstransformbox)

## Try it

Click **Toggle transform** to switch the closure between capping the child's maximum width at 110 px and removing the maximum width bound entirely; watch the child text wrap or run wide inside the 210×84 box. The demo has no preset picker, slider, clipping toggle, or alignment control.

## Minimal example

```rust
ConstraintsTransformBox::new(|incoming| {
    incoming.with_max_width(600.0).with_min_height(120.0)
})
.clip(false)
.child(UiText::new("Laid out under transformed constraints"))
.spawn_into(commands, Some(parent));
```
