# Md3SegmentedButton

`Md3SegmentedButton` is a pill-shaped group of mutually related segments. Use it for a small set of related choices.

## Usage

Start with `Md3SegmentedButton::new(Md3SegmentedButtonState::Single)`. Use `Single` or `Multi` selection mode.

Add segments, then call `.spawn(commands, parent, theme)` as in the minimal example below.

## Options

| Method | Effect |
| --- | --- |
| `.segment("Day")` | Add a text label segment. |
| `.segment_with_icon(icon, label)` | Add an icon-plus-label segment. |
| `.segment_icon(icon)` | Add an icon-only segment. |
| `.segment_selected(bool)` | Configure the most recently added segment. Set whether it is selected. |
| `.segment_disabled(bool)` | Configure the most recently added segment. Set whether it is disabled. |
| `.segment_tooltip("…")` | Configure the most recently added segment. Set its tooltip. |
| `.segment_value(u64)` | Configure the most recently added segment. Set its stable value. |
| `.selected([1])` | Set initial selected indices explicitly. |
| `.direction(Md3SegmentedDirection::Horizontal \| Vertical)` | Control the layout axis. |
| `.expanded(bool)` | Share the parent width. |
| `.expanded_insets(Md3ExpandedInsets)` | Set expanded insets. |
| `.empty_selection_allowed(bool)` | Permit clearing a single-select group. |
| `.disabled(true)` | Disable the whole control. |

Selected segments display a trailing checkmark by default. Use `.checkmark(false)` to hide it. Use `.selected_icon(Md3IconId::Star)` to replace the glyph.

Flat style overrides tune appearance. Use `.selected_container_color`, `.unselected_content_color`, `.border_color`, `.padding_dp`, and `.text_style`. Use `.theme_data` for component-theme overrides.

## Behaviour

- At spawn, the builder debug-asserts at least one segment.
- It debug-asserts at most one selected segment in single mode.
- It debug-asserts unique resolved values.
- Activation updates the selection.
- Activation triggers `Md3SegmentSelectionChanged`. Its payload reports indices and stable values.
- Flat style overrides tune appearance.

The demo shows single-select `Day`, `Week`, and `Month`. It shows multi-select `Bold`, `Italic`, and `Underline`. It shows a star-selected custom icon variant. It shows a disabled group.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3segmentedbutton" title="Md3SegmentedButton interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3segmentedbutton)

## Try it

- Click segments in the single-select row to move the selected value.
- Toggle several segments in the multi-select row.
- Check the status pill for the reported indices and values.
- Verify the disabled group stays inert.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::Md3IconId;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::actions::{
    Md3SegmentedButton, Md3SegmentedButtonState,
};

fn spawn_segmented(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
        .segment("Day")
        .segment("Week")
        .segment("Month")
        .selected([1])
        .selected_icon(Md3IconId::Star)
        .spawn(commands, parent, theme);
}
```
