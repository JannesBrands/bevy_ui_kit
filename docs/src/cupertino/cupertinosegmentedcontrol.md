# CupertinoSegmentedControl

`CupertinoSegmentedControl` is the classic bordered iOS segmented control. It shows a row of labelled segments with one selected value. Use it when the user picks one option from a small set.

## Usage

Create the control with `CupertinoSegmentedControl::new(items, group_value)`.

- `items` are `(u32, label)` pairs. They render in insertion order.
- `group_value` is the optional initially selected value.

Then call `spawn(commands, parent, theme)` to add it to the UI.

Selecting a segment emits `CupertinoSegmentedChanged { entity, value }` on the control root. Observe that event on the spawned entity to react to a new selection.

## Options

| Method | Effect |
|---|---|
| `disabled()` | Disables the whole control. |
| `disabled_segment(value)` | Disables the segment with `value`. |
| `height(dp)` | Sets the height. Minimum `28` dp. |
| `padding(dp)` | Sets padding. Horizontal padding around the whole control is `16` dp. |
| `selected_color` | Sets the selected fill colour. |
| `unselected_color` | Sets the unselected fill colour. |
| `border_color` | Sets the border colour. |
| `pressed_color` | Sets the fill painted while a segment is pressed. |
| `disabled_color` | Sets the disabled fill colour. |
| `disabled_text_color` | Sets the disabled text colour. |

## Behaviour

### Layout

- The control has a `1` dp border and a `3` dp corner radius.
- Segments have equal width. They are sized after layout to the widest label.
- Selectable segments share the default `17` dp text style.
- Disabled segments use the muted disabled text colour.

### Selection and motion

- Colours cross-fade over `165` ms with linear timing when the selection changes.
- The fade state is exposed through `CupertinoSegmentFade`.
- Pressed segments paint their pressed fill while held.
- Reduced motion snaps the fades instead of animating them.
- The layout mirrors segment order and dividers for RTL themes.

### Colours without explicit values

Without explicit colours, the selected fill and border come from the theme primary colour. The unselected fill comes from its contrasting colour.

### Runtime state

`CupertinoSegmentedControlState` provides `select_value`, `select_index`, and `clear_selection`. Use these methods to change or clear the selection from code.

### Demo

The demo shows a `One` / `Two` / `Three` control with `One` selected. It then shows three variants. `Tabs` has `Maps` selected and the `Photos` segment disabled. A custom purple-palette `Priority` control has `High` selected. A fully disabled `Auto` / `Light` / `Dark` control has `Light` selected.

Readouts under the enabled controls report `CupertinoSegmentedChanged` with the selected value. The status pill reports the same event.

## Accessibility

The widget uses Bevy's radio group integration. Enabled segments are keyboard focusable. Arrow navigation moves the selection. Disabled segments are excluded from keyboard focus and navigation.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinosegmentedcontrol" title="CupertinoSegmentedControl interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinosegmentedcontrol)

## Try it

- Click `One`, `Two`, and `Three` to move the selected segment. Watch the `165` ms colour fade and the live readout update.
- Confirm the disabled `Photos` segment is skipped by pointer and keyboard navigation.
- Try the custom purple `Priority` palette.
- Verify the fully disabled `Auto` / `Light` / `Dark` control has no pointer focus, keyboard navigation, or events.
- Focus an enabled control with `Tab`. Use the arrow keys plus `Home`/`End` to change the selection.

## Minimal example

```rust
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_cupertino::components::selection::{
    CupertinoSegmentedChanged, CupertinoSegmentedControl,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_segmented(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let control = CupertinoSegmentedControl::new(
        [(0_u32, "One"), (1, "Two"), (2, "Three")],
        Some(0),
    )
    .spawn(commands, parent, theme);
    commands.entity(control).observe(
        |changed: On<CupertinoSegmentedChanged>| info!("selected {}", changed.value),
    );
}
```
