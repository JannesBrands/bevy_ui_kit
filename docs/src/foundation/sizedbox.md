# SizedBox

`SizedBox` enforces a concrete width or height on its optional child. It mirrors Flutter's `SizedBox`. Use a one-axis box as a spacer between siblings.

## Usage

Create the box, add an optional child, and spawn it:

- `SizedBox::new()` creates an unsized box.
- `SizedBox::expand()` creates a full-parent box.
- `SizedBox::from_size(width, height)` creates a pixel-sized box.
- `SizedBox::shrink()` creates a zero-sized box. Use it as a spacer, not an empty container.

## Options

| Method | Effect |
| --- | --- |
| `.width(Val)` | Sets the width axis. |
| `.height(Val)` | Sets the height axis. |
| `.square(px)` | Sets both axes to one pixel size. |
| `Val::Auto` | Leaves an axis unset, so the incoming constraint passes through. |
| Pixel or percentage `Val` | Makes an axis concrete. |

`Container::new()` on its own expands on auto axes. So use `SizedBox::shrink()` rather than a naked childless container as a zero-sized spacer. A box with one concrete dimension is also a common spacing helper, alongside flex `.gap(px)` and `Spacer`.

## Behaviour

On every concrete axis, `SizedBox` behaves like Flutter's tight `BoxConstraints.tightFor`. An auto-sized child root is forced to `100%` of the box. It receives tight minimum and maximum stamps, so an explicit child size loses against the box.

The `SizedBoxNode` runtime marker carries `SizedBoxAxisExtent` values. The `sync_sizing_boxes_system` rewrites the enforced pixel extents onto the box and its children one layout pass later. This clamps an oversized box into a definite parent. A child larger than the box resolves to the box size. Unset axes pass through unchanged.

In the demo, a centered `SizedBox` starts at `160×84` with a text child. The minimal example shows a `200×120` box forcing a `400×300` child down to its size.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-sizedbox" title="SizedBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-sizedbox)

## Try it

- Click **Cycle size** to move the centered `SizedBox` from `160×84` to `220×54`, then `120×84`, and back to `160×84`. The text stays centered inside the tight box.
- Note the limits of the demo: it has no percentage, `Val::Auto`, parent-resize, or shrink-spacer controls. Its size always uses pixel extents.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_sized_box(mut commands: Commands) {
    SizedBox::from_size(200.0, 120.0)
        .child(
            Container::new()
                .size_px(400.0, 300.0)
                .rounded(8.0)
                .bg(Color::srgb(0.24, 0.42, 0.68))
                .child(UiText::new("Clamped to the box")),
        )
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [ConstrainedBox](constrainedbox.md)
- [Container](container.md)
