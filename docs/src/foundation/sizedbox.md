# SizedBox

`SizedBox` enforces a concrete width or height on its optional child and mirrors Flutter's `SizedBox`. Create an unsized box with `SizedBox::new()`, a full-parent box with `SizedBox::expand()`, a pixel-sized box with `SizedBox::from_size(width, height)`, or configure individual axes with `.width(Val)` and `.height(Val)`, a square with `.square(px)`, and a zero-sized box with `.shrink()`. `Val::Auto` leaves an axis unset so the incoming constraint passes through; pixel and percentage values make an axis concrete.

On every concrete axis, `SizedBox` behaves like Flutter's tight `BoxConstraints.tightFor`: an auto-sized child root is forced to `100%` of the box and receives tight minimum/maximum stamps, so an explicit child size loses against the box. The `SizedBoxNode` runtime marker, populated with `SizedBoxAxisExtent` values, lets `sync_sizing_boxes_system` rewrite enforced pixel extents onto the box and its children one layout pass later; this clamps an oversized box into a definite parent and makes a child sized larger than the box resolve to the box size. Unset axes pass through unchanged.

Note that a naked childless `Container::new()` expands on auto axes, so use `SizedBox::shrink()` rather than an empty container as a zero-sized spacer; a `SizedBox` with one concrete dimension is also a common spacing helper between siblings, alongside flex `.gap(px)` and `Spacer`.

In the demo, a centered `SizedBox` starts at 160×84 with a text child; clicking **Cycle size** moves it through 220×54 and 120×84 before returning to 160×84. The snippet shows a 200×120 box forcing a 400×300 child down to its size.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-sizedbox" title="SizedBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-sizedbox)

## Try it

Click **Cycle size** to move the centered `SizedBox` from its initial 160×84 size to 220×54, then 120×84, and back to 160×84 while the SizedBox text stays centered inside the tight box. The demo has no percentage, `Auto`, parent-resize, or shrink-spacer controls; its size always uses pixel extents.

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
