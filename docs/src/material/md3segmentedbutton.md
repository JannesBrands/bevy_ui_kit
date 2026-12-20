# Md3SegmentedButton

`Md3SegmentedButton` is a pill-shaped group of mutually related segments. Start with `Md3SegmentedButton::new(Md3SegmentedButtonState::Single)` or `Single`/`Multi` selection mode. Add text labels with `.segment("Day")`, icon-plus-label segments with `.segment_with_icon(icon, label)`, or icon-only segments with `.segment_icon(icon)`. The chained `.segment_selected(bool)`, `.segment_disabled(bool)`, `.segment_tooltip("…")`, and `.segment_value(u64)` methods configure the most recently added segment; `.selected([1])` sets initial indices explicitly.

Selected segments display a trailing checkmark by default; `.checkmark(false)` hides it and `.selected_icon(Md3IconId::Star)` replaces the glyph. `.direction(Md3SegmentedDirection::Horizontal | Vertical)` controls the axis, `.expanded(bool)` and `.expanded_insets(Md3ExpandedInsets)` share the parent width, `.empty_selection_allowed(bool)` permits clearing a single-select group, and `.disabled(true)` disables the whole control. Flat style overrides such as `.selected_container_color`, `.unselected_content_color`, `.border_color`, `.padding_dp`, and `.text_style` tune appearance, while `.theme_data` supplies component-theme overrides.

At spawn the builder debug-asserts at least one segment, at most one selected segment in single mode, and unique resolved values. Activation updates the selection and triggers `Md3SegmentSelectionChanged`, whose payload reports indices and stable values. The demo shows single-select Day/Week/Month, multi-select Bold/Italic/Underline, a star-selected custom icon variant, and a disabled group.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3segmentedbutton" title="Md3SegmentedButton interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3segmentedbutton)

## Try it

Click segments in the single-select row to move the selected value, then toggle several segments in the multi-select row. Check the status pill for the reported indices and values, and verify the disabled group stays inert.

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
