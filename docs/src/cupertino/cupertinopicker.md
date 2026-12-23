# CupertinoPicker

The iOS-style wheel (drum) picker. Use it to pick one value from a list by scrolling, tapping, a flick, or the keyboard.

## Usage

Start with `CupertinoPicker::new()`. Supply rows in one of two ways:

- `items(...)` takes row labels.
- `item_builder(total_count, closure)` builds custom row entities.

Spawn it with `.spawn(commands, parent, theme)`. The picker fills its parent by default.

Defaults: 32 dp item extent, 7 visible slots, selection overlay on, no looping, selected index `0`, and input enabled.

## Options

| Method | Effect |
| --- | --- |
| `items(...)` | Set the row labels. |
| `item_builder(total_count, closure)` | Build custom rows. `total_count` bounds the wheel. |
| `item_extent(dp)` | Set the row height. Default 32 dp. |
| `visible_items(n)` | Set the number of visible slots. Default `7`. |
| `selection_overlay(bool)` | Show the selection overlay. Default on. |
| `selection_overlay_builder(...)` | Install a custom selection overlay builder. |
| `looping(bool)` | Wrap item indices at the ends. Default off. |
| `initial_index(usize)` | Set the selected index at spawn. Default `0`. |
| `enabled(bool)` | Set whether the picker takes input. Default on. |
| `width(dp)` | Set the drum width. Unset fills the parent. |
| `height(dp)` | Set the drum height. Unset fills the parent. |
| `fill_parent(bool)` | Size the picker to its parent. |
| `background_color` | Set the root paint color. |
| `overlay_color` | Set the selection overlay fill. |
| `overlay_height(dp)` | Set the selection overlay height. |
| `diameter_ratio` | Set the cylinder diameter ratio. |
| `perspective` | Set the cylinder perspective. |
| `magnification` | Set the magnifier zoom. |
| `off_axis_factor` | Set the magnifier centre offset. |
| `squeeze` | Set the cylinder squeeze. |
| `use_magnifier(bool)` | Zoom the centred row. |
| `change_reporting_behavior(CupertinoChangeReportingBehavior)` | Choose when `CupertinoPickerChanged` fires. |

## Behaviour

### Scrolling

- The wheel uses the foundation `ScrollView` and `FixedExtentSnap` stack.
- Dragging carries momentum. The wheel settles onto the nearest row, with spring or friction simulations.
- Tap a row to animate it into the selection band.
- Looping wraps the item indices.

### Layout

- Rows are recycled from a fixed pool as the scroll offset moves.

### Events and state

- The selected row index is mirrored into `CupertinoPickerSelectedIndex` on every frame.
- Settling on a new item emits `CupertinoPickerChanged { entity, index }`.
- `OnScrollUpdate` is the default. It fires as each row crosses.
- `OnScrollEnd` fires only after settling.

### Motion and theme

- With reduced motion, settles snap into place.
- Dynamic colors follow the Cupertino theme.
- The wheel reflects the active writing direction.

## Accessibility

- The root is an adjustable spin button for assistive technology.
- It offers increment and decrement actions and carries the selected row label.
- Focus the wheel with `Tab`. Arrow keys step by one row. `PageUp` and `PageDown` step by ten rows. `Home` and `End` jump to the first and last row. On a looping wheel they wrap. Otherwise they clamp.
- A disabled wheel ignores input and leaves the tab order.

## Interactive demo

The demo shows four enabled wheels and one disabled wheel:

- A bounded five-item picker with `item_extent(32.0)` and `visible_items(3)`.
- A looping six-color picker with `OnScrollEnd` reporting.
- A magnified seven-day picker with `overlay_height(34.0)`.
- A four-item picker with the selection overlay disabled.
- A disabled three-item wheel. It ignores input and leaves the tab order.

Readouts and the status pill report `CupertinoPickerChanged` with the selected label and index.

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinopicker" title="CupertinoPicker interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinopicker)

## Try it

- Drag a wheel up or down and release. Let it settle onto a row.
- Flick it to see momentum carry across items.
- Tap a row to animate it into the selection band.
- Focus a wheel with `Tab`. Step with the arrow keys, `PageUp`/`PageDown`, and `Home`/`End`.
- Watch the `Selected:` readouts and the status pill update.
- Compare the bounded five-item wheel with the looping colors wheel. Its `OnScrollEnd` reporting updates only after settling.
- Try the magnified days wheel and the overlay-off variant.
- Confirm the disabled wheel ignores pointer and keyboard input.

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
