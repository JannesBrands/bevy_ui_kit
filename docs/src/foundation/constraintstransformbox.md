# ConstraintsTransformBox

`ConstraintsTransformBox` lays its child out under transformed constraints. The constraints come from a transform closure.

## Usage

Use `ConstraintsTransformBox::new(|incoming| ...)` with a `BoxConstraints -> BoxConstraints` function. The closure receives the priced incoming interval. It returns a normalized interval. The runtime normalizes defensively before writing it.

This widget generalizes `UnconstrainedBox`. Use this box when the transformation depends on numeric bound math or swaps axes. If you only need to free one axis with a simpler builder API, `UnconstrainedBox` is the dedicated shortcut.

## Options

Flutter-style presets include `unmodified()`, `unconstrained()`, `width_unconstrained()`, `height_unconstrained()`, `max_width_unconstrained()`, `max_height_unconstrained()`, and `max_unconstrained()`.

| Method | Effect |
| --- | --- |
| `.alignment(Alignment)` | Places the child inside the outer box. The default is centered. |
| `.clip(bool)` | Chooses visible overflow or a hard clip. Visible overflow is the default. It is Flutter's `Clip.none`. |

## Behaviour

- It spawns an outer node and an inner node. The inner node receives the transformed incoming constraints in pixels. It pins the child against flex shrinking.
- The outer extent is clamped to `constrain(child)` per axis. A freed-axis box reports at most the parent extent. The child can paint beyond it.
- Presets that remove only maximum width or height keep the incoming minimum bound. This matches Flutter's `maxWidthUnconstrained`/`maxHeightUnconstrained` semantics.
- Children live under the inner node, not directly under the root.
- Both nodes carry `PassThroughNode`. An enclosing flex container is still found through the wrapper pair.

## Limitations

- `sync_escape_boxes_system` prices the ancestor interval in `PostLayout`. It writes transformed bounds to the inner node. Spawn-time layout uses initial constraints. The transformed interval lands one layout pass later.
- Overflow paints visibly unless clipping is enabled. There is no debug overflow indicator.
- Continuous `Alignment::Custom` is positioned fractionally. It does not snap to a discrete alignment.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-constraintstransformbox" title="ConstraintsTransformBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-constraintstransformbox)

## Try it

- Click **Toggle transform**. The closure switches between capping the child's maximum width at `110 px` and removing the maximum width bound entirely.
- Watch the child text wrap or run wide inside the `210×84` box.
- The demo has no preset picker, slider, clipping toggle, or alignment control.

## Minimal example

```rust
ConstraintsTransformBox::new(|incoming| {
    incoming.with_max_width(600.0).with_min_height(120.0)
})
.clip(false)
.child(UiText::new("Laid out under transformed constraints"))
.spawn_into(commands, Some(parent));
```
