# Md3Tooltip

`Md3Tooltip` builds Material plain and rich tooltips. Start with `Md3Tooltip::plain("Plain tooltip message")`, `Md3Tooltip::plain_rich("…")` with an optional `.plain_rich_secondary("…")`, `Md3Tooltip::rich("Title", "Supporting text")`, or `Md3Tooltip::rich_without_title("Supporting text")`. `.with_title` upgrades a tooltip to rich, and `.add_action("Learn more")` appends clickable action links; the rich surface paints at most two. Timing is controlled with `.with_hover_delay(secs)` (default 0), `.with_long_press_delay(secs)` (default 0.5), `.with_show_duration(secs)` (default 1.5), and `.with_exit_duration(secs)` (default 0.1). Placement uses `.prefer_below(bool)`, `.with_vertical_offset(dp)`, `.flip_to_fit(bool)`, and `.with_trigger_mode(Md3TooltipTriggerMode::{LongPress, Tap, Manual})`; hover always works regardless of press mode.

Plain tooltips use the compact inverse decoration (grey-700 in light mode, white in dark mode, at 0.9 alpha) with a desktop or touch profile; rich tooltips use `SurfaceContainer` at elevation level 2 with a title, supporting text, and primary action links. `.spawn(commands, parent, theme)` attaches an `OverlayPortal` surface anchored to the parent trigger, starting hidden and flipping or clamping within the viewport. The trigger needs picking interaction so the visibility driver can respond to hover or press; `.exclude_from_semantics(bool)`, `Md3TooltipVisibility`, and `dismiss_all_tooltips(commands)` control accessibility and global visibility. `Md3TooltipTriggered` fires once per appearance, and rich action activation hides the surface. An empty message spawns no overlay and returns the parent.

The demo anchors all four variants to focusable triggers and reports trigger events plus rich-action dismissals.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3tooltip" title="Md3Tooltip interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3tooltip)

## Try it

Hover the Plain, Rich, Rich without title, and Rich with actions triggers to reveal each surface after its delay. Click the rich action links to dismiss that tooltip, or press Dismiss all tooltips to clear every visible surface.

## Minimal example

```rust
use bevy::prelude::*;
use bevy::picking::hover::PickingInteraction;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::communication::Md3Tooltip;

fn attach_tooltip(commands: &mut Commands, trigger: Entity, theme: &Md3Theme) {
    commands.entity(trigger).insert(PickingInteraction::default());
    Md3Tooltip::rich("Sync", "Last backed up 2 minutes ago.")
        .add_action("Learn more")
        .with_hover_delay(0.3)
        .spawn(commands, trigger, theme);
}
```
