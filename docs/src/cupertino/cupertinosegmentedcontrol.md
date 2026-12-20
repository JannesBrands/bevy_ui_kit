# CupertinoSegmentedControl

`CupertinoSegmentedControl` is the classic bordered iOS segmented control. Create it with `CupertinoSegmentedControl::new(items, group_value)`, where `items` are `(u32, label)` pairs rendered in insertion order and `group_value` is the optional initially selected value. Builders include `disabled()`, `disabled_segment(value)`, `height(dp)` (minimum 28 dp), `padding(dp)` (16 dp horizontal padding around the whole control), `selected_color`, `unselected_color`, `border_color`, `pressed_color`, `disabled_color`, and `disabled_text_color`, followed by `spawn(commands, parent, theme)`. The control has a 1 dp border, 3 dp corner radius, and equal-width segments sized post-layout to the widest label. Selectable segments share the default 17 dp text style, and disabled segments use the muted disabled text color.

Selecting a segment emits `CupertinoSegmentedChanged { entity, value }` on the control root. Colors cross-fade over 165 ms linearly when selection changes, with the fade state exposed through `CupertinoSegmentFade`; pressed segments paint their pressed fill while held. The widget uses Bevy's radio group integration, so enabled segments are keyboard focusable and arrow navigation moves the selection; disabled segments are excluded. Without explicit colors, the selected fill and border derive from the theme primary color and the unselected fill from its contrasting color, and the runtime state methods `select_value`, `select_index`, and `clear_selection` are available on `CupertinoSegmentedControlState`. The layout mirrors segment order and dividers for RTL themes and honors reduced motion by snapping fades.

The demo shows a `One` / `Two` / `Three` control with `One` selected, then three variants: `Tabs` with `Maps` selected and the `Photos` segment disabled, a custom purple-palette `Priority` control with `High` selected, and a fully disabled `Auto` / `Light` / `Dark` control with `Light` selected. Readouts under the enabled controls and the status pill report `CupertinoSegmentedChanged` with the selected value.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinosegmentedcontrol" title="CupertinoSegmentedControl interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinosegmentedcontrol)

## Try it

Click between `One`, `Two`, and `Three` to move the selected segment and watch the 165 ms color fade and live readout update. In the variants row, confirm the disabled `Photos` segment is skipped by pointer and keyboard navigation, try the custom purple `Priority` palette, and verify the fully disabled `Auto` / `Light` / `Dark` control has no pointer focus, keyboard navigation, or events. Focus an enabled control with Tab and use the arrow keys plus `Home`/`End` to change selection.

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
