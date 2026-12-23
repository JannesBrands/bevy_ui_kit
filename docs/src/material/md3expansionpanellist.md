# Md3ExpansionPanelList

`Md3ExpansionPanelList` stacks `Md3ExpansionPanel`s into a Material Design 3 expansion panel list. Use it for a group of expandable panels.

## Usage

Start with `Md3ExpansionPanelList::new()`. It defaults to surface elevation level `2`, a `16 dp` panel gap, and independent expansion.

Add panels with `.panel(Md3ExpansionPanel::new("Shipping").row("..."))` or `.panels([...])`. Then call `.spawn(parent, theme)`.

## Options

### List options

| Method | Effect |
| --- | --- |
| `.panel(...)` | Adds one panel. |
| `.panels([...])` | Adds panels. |
| `.radio(true)` | Uses single-open behaviour. |
| `.initial_open(index)` | Opens the panel at `index` first. |
| `.initial_open_value("value")` | Opens the panel with this value first. |
| `.gap(dp)` | Sets the panel gap. Default is `16 dp`. |
| `.elevation(level)` | Sets the elevation. Default is level `2`. |
| `.label("...")` | Sets the label. |
| `.animation_duration_ms(...)` | Sets the animation duration in milliseconds. |
| `.expand_icon_color(token)` | Sets the expand icon colour. |
| `.divider_color(token)` | Sets the divider colour. |

### Panel options

Each panel offers these methods:

| Method | Effect |
| --- | --- |
| `.row(...)` | Adds a row. |
| `.rows(...)` | Adds rows. |
| `.expanded(true)` | Sets the expanded state. |
| `.value("shipping")` | Sets the panel value. |
| `.can_tap_on_header(true)` | Lets a header tap toggle the panel. Default is `false`. |
| `.background_color(token)` | Sets the background colour. |
| `.expand_icon_color(token)` | Sets the expand icon colour. |
| `.divider_color(token)` | Sets the divider colour. |
| `.header_builder(...)` | Sets the header builder. |
| `.body_builder(...)` | Sets the body builder. |

## Behaviour

### Structure

- Panels are built from `Md3ExpansionTile`s inside `Md3ExpansionPanelWrapper` nodes.
- A panel adds a `48 dp` minimum header height.
- A panel adds animated `8 dp` top and bottom header padding while expanded.
- Unlike a standalone tile, `Md3ExpansionPanel` defaults `can_tap_on_header` to `false`. Only the expand icon toggles, unless the panel opts in.

### Motion

- `Reduced Motion` snaps motion. Animation with `Md3ContainmentPlugin` is still required.

## Accessibility

- The list exposes a labelled region semantic role.
- Each panel header keeps the tile's button role and expanded state.

## Limitations

- Radio mode closes sibling panels programmatically. It does not emit their own `Md3ExpansionChanged`.
- Material gaps update immediately from neighbouring expanded state. They do not tween.
- Panel string and builder content follows the expansion tile's `maintain_state` rebuild rules.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3expansionpanellist" title="Md3ExpansionPanelList interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3expansionpanellist)

## Try it

- Expand and collapse panels in the Standard (multi-open) list.
- Note that `Shipping` and `Payment` open from the header. `Review` relies on its expand icon.
- Switch between panels in the Radio (single-open) list. `Account` starts open. Only one panel stays open at a time.
- Watch the status pill report expanded or collapsed.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::containment::{Md3ExpansionPanel, Md3ExpansionPanelList};
use bevy_ui_material::Md3Theme;

fn spawn_panels(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3ExpansionPanelList::new()
        .panel(
            Md3ExpansionPanel::new("Shipping")
                .row("Main Street 1")
                .can_tap_on_header(true),
        )
        .panel(Md3ExpansionPanel::new("Payment").row("Card"))
        .spawn(parent, theme);
}
```
