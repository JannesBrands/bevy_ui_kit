# OverflowBox

`OverflowBox` lets its child use different constraints from the box itself. The child may paint outside the box bounds. Use it when content must overflow its parent.

## Usage

Build it with `OverflowBox::new()`. Add the child, then set any bounds you need.

Bevy gives no incoming-constraint probe at spawn time. So `sync_escape_boxes_system` prices the ancestor interval in `PostLayout` and writes the inner bounds in pixels.

## Options

| Method | Effect |
| --- | --- |
| `.min_width(px)` | Sets the minimum width bound. |
| `.max_width(px)` | Sets the maximum width bound. |
| `.min_height(px)` | Sets the minimum height bound. |
| `.max_height(px)` | Sets the maximum height bound. |
| `.alignment(Alignment)` | Positions the child. Defaults to centered. |
| `.fit(OverflowBoxFit)` | Selects the sizing policy. |

Passing `f32::INFINITY` clears a bound.

## Behaviour

- Unset bounds inherit the matching incoming parent bound. They do not become unbounded.
- So a bare `OverflowBox` in a narrow parent still wraps text at that parent width.
- `OverflowBoxFit::Max` is the default. The outer box fills the parent's content box on each auto axis.
- `OverflowBoxFit::DeferToChild` shrink-wraps the outer box. The runtime pass clamps its final extent to `constrain(child)`.
- It spawns an outer node plus an inner node. The inner node carries the child's pixel constraints, with flex shrinking pinned.
- Children are not direct children of the `OverflowBox` root.
- Both nodes are marked `PassThroughNode`. An `Expanded` or `Flexible` below can find the real flex parent.
- Overflow paints visibly. It does not clip at this box.
- `OverflowBoxNode` exposes the live bound fields for host retuning.

## Limitations

- The first frame uses spawn-time or unbounded defaults. The priced bounds land on the following layout pass.
- A bound of `f32::INFINITY` clears the authored constraint.
- No overflow warning stripes are drawn.
- Use `SizedOverflowBox` when the box should report a fixed requested size. The child then receives full parent constraints.
- Use `ConstraintsTransformBox` for arbitrary transforms.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-overflowbox" title="OverflowBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-overflowbox)

## Try it

- Click **Cycle max width** to switch the child constraint between `100 px` and `230 px`.
- Watch the long child text reflow inside the fixed `150×72` box.
- Fit, alignment, min/height bounds, and inheritance stay fixed.
- The demo has no sliders, fit selector, alignment control, or bound-clearing button.

## Minimal example

```rust
OverflowBox::new()
    .fit(OverflowBoxFit::DeferToChild)
    .max_width(400.0)
    .child(UiText::new("Wide content inside a narrow parent"))
    .spawn_into(commands, Some(parent));
```
