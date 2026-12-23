# Md3Tooltip

`Md3Tooltip` builds Material plain and rich tooltips. Use a plain tooltip for a short message. Use a rich tooltip for a title, supporting text, and actions.

## Usage

Start with `Md3Tooltip::plain("Plain tooltip message")`. Or use `Md3Tooltip::plain_rich("…")` with an optional `.plain_rich_secondary("…")`.

For a rich tooltip, use `Md3Tooltip::rich("Title", "Supporting text")`. Or use `Md3Tooltip::rich_without_title("Supporting text")` to omit the title.

Call `.spawn(commands, parent, theme)` to attach the tooltip. The trigger needs picking interaction. The visibility driver then responds to hover or press.

## Options

| Method | Effect |
|---|---|
| `.with_title` | Upgrade a tooltip to rich |
| `.add_action("Learn more")` | Append a clickable action link |
| `.with_hover_delay(secs)` | Hover delay; default `0` |
| `.with_long_press_delay(secs)` | Long-press delay; default `0.5` |
| `.with_show_duration(secs)` | Show duration; default `1.5` |
| `.with_exit_duration(secs)` | Exit duration; default `0.1` |
| `.prefer_below(bool)` | Prefer to show below the trigger |
| `.with_vertical_offset(dp)` | Gap from the trigger in `dp` |
| `.flip_to_fit(bool)` | Flip or clamp to fit the viewport |
| `.with_trigger_mode(Md3TooltipTriggerMode::{LongPress, Tap, Manual})` | Press gesture that may show it |
| `.exclude_from_semantics(bool)` | Exclude the message from semantics |

Hover always works, regardless of press mode. Rich surfaces paint at most two actions.

## Behaviour

### Appearance

- Plain tooltips use the compact inverse decoration.
- The colour is `grey-700` in light mode and white in dark mode, at `0.9` alpha.
- Plain tooltips use a desktop or touch profile.
- Rich tooltips use `SurfaceContainer` at elevation level `2`.
- Rich tooltips show a title, supporting text, and primary action links.

### Visibility

- `.spawn(commands, parent, theme)` attaches an `OverlayPortal` surface.
- The surface is anchored to the parent trigger and starts hidden.
- It flips or clamps within the viewport.
- `Md3TooltipTriggered` fires once per appearance.
- Activating a rich action hides the surface.
- An empty message spawns no overlay and returns the parent.

## Accessibility

`.exclude_from_semantics(bool)`, `Md3TooltipVisibility`, and `dismiss_all_tooltips(commands)` control accessibility and global visibility.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3tooltip" title="Md3Tooltip interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3tooltip)

## Try it

- Hover the Plain, Rich, Rich without title, and Rich with actions triggers.
- Wait for each surface to appear after its delay.
- Click the rich action links to dismiss that tooltip.
- Press `Dismiss all tooltips` to clear every visible surface.
- The demo anchors all four variants to focusable triggers.
- It reports trigger events plus rich-action dismissals.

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
