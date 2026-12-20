# CupertinoPicker

`CupertinoPicker` is the iOS-style wheel or drum picker. Start with `CupertinoPicker::new()`, then supply labels through `items(...)` or custom row entities through `item_builder(total_count, closure)`. Defaults are 32 dp item extent, 7 visible slots, selection overlay enabled, no looping, index 0 selected, and input enabled. Builders include `item_extent(dp)`, `visible_items(n)`, `selection_overlay(bool)`, `selection_overlay_builder(...)`, `looping(bool)`, `initial_index(usize)`, `enabled(bool)`, `width(dp)`, `height(dp)`, `fill_parent(bool)`, `background_color`, `overlay_color`, `overlay_height(dp)`, the cylinder paint controls `diameter_ratio`, `perspective`, `magnification`, `off_axis_factor`, `squeeze`, and `use_magnifier(bool)`, plus `change_reporting_behavior(CupertinoChangeReportingBehavior)`. The picker fills its parent by default, and its rows are recycled from a fixed pool as the scroll offset moves.

The wheel is built on the foundation `ScrollView` and `FixedExtentSnap` stack, so dragging carries momentum and settles onto the nearest row with spring or friction simulations; tapping a row animates to it, and keyboard focus supports stepping the selection. Looping wraps the item indices, and the selected row index is mirrored into the `CupertinoPickerSelectedIndex` component on every frame. Settling on a new item emits `CupertinoPickerChanged { entity, index }` according to `OnScrollUpdate` (default, fires as each row crosses) or `OnScrollEnd` (only after settling). The root is exposed to assistive technology as an adjustable spin button with increment and decrement actions and the selected row label. Reduced motion snaps settles, dynamic colors follow the Cupertino theme, and the wheel reflects the active writing direction.

The demo shows four enabled wheels and a disabled wheel: a bounded five-item picker with `item_extent(32.0)` and `visible_items(3)`, a looping six-color picker with `OnScrollEnd` reporting, a magnified seven-day picker with `overlay_height(34.0)`, a four-item picker with the selection overlay disabled, and a disabled three-item wheel that ignores input and leaves the tab order. Readouts and the status pill report `CupertinoPickerChanged` with the selected label and index.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinopicker" title="CupertinoPicker interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinopicker)

## Try it

Drag a wheel up or down and release to let it settle onto a row, or flick it to see momentum carry across items. Tap a row to animate it into the selection band, or focus a wheel with Tab and step using the arrow keys, `PageUp`/`PageDown`, and `Home`/`End`. Watch the `Selected:` readouts and status pill update, compare the bounded five-item wheel with the looping colors wheel whose `OnScrollEnd` reporting updates only after settling, try the magnified days wheel and overlay-off variant, and confirm the disabled wheel ignores pointer and keyboard input.

## Minimal example

```rust
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_cupertino::components::pickers::{CupertinoPicker, CupertinoPickerChanged};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_picker(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let picker = CupertinoPicker::new()
        .items(["Item 1", "Item 2", "Item 3"])
        .item_extent(32.0)
        .visible_items(3)
        .spawn(commands, parent, theme);
    commands.entity(picker).observe(
        |changed: On<CupertinoPickerChanged>| info!("selected index {}", changed.index),
    );
}
```
