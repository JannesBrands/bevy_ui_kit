# Md3Card

`Md3Card` groups related content on a Material Design 3 surface. Use it to present one unit of content, optionally as a tappable card.

## Usage

Construct it with `Md3Card::new()`. Use `Md3Card::<()>::new()` when there is no action bundle. Chain options, then call `.spawn(parent, theme)`. For your own children, use `spawn_with_content` instead.

## Options

| Method | Effect |
|---|---|
| `.variant(...)` | Pick `Elevated` (default), `Filled`, or `Outlined`. |
| `.title(...)` | Set the card title. |
| `.supporting_text(...)` | Set the supporting text. |
| `.width(...)` | Set the width, such as `Md3SizeMode::Percent(100.0)`. Default `Md3SizeMode::Fit`. |
| `.interactive(true)` | Make the card tappable as one control. |
| `.disabled(true)` | Disable the card. |
| `.padding(...)`, `.gap(...)` | Set inner padding or gap for custom content. |
| `.theme_data` | Apply component theme overrides. |

## Behaviour

The default card has a `4 dp` margin and a `12 dp` corner radius.

`spawn_with_content` mirrors Flutter's `Card(child:)`. It adds no inner padding or gap unless you set `.padding(...)` or `.gap(...)`.

`Elevated` uses `surfaceContainerLow` with level-1 elevation. `Filled` uses `surfaceContainerHighest` with no elevation. `Outlined` uses `surface` with an `outlineVariant` border.

Interactive cards emit the standard `Activate` event. They show ripple and hover feedback. Disabled cards dim their content and ignore activation.

`Md3CardClipBehavior` defaults to `Visible` (`Clip.none`). `HardEdge` and `AntiAlias` clip content to the rounded shape. Shape clipping uses corner occluders on top of rectangular overflow clipping. Colour tokens track `Md3Theme` changes.

## Accessibility

Interactive cards carry button semantics and act as a single focus target. Non-interactive cards use generic container semantics. A title seeds the accessible label.

## Limitations

- `Md3Selected` alone does not paint a selected layer on a card. If you need a visible selected layer, paint one yourself. The demo mirrors selection into `Md3Selected` and `Md3InteractionState::selected` and reports the state in its status pill.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3card" title="Md3Card interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3card)

## Try it

- Compare the elevated, filled, and outlined cards.
- Inspect the filled card's custom content slot.
- Click the interactive card. It toggles its selected state. Read `Interactive card selected` or `Interactive card deselected` in the status pill.
- Confirm the disabled card does not respond.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::containment::Md3Card;
use bevy_ui_material::core::layout::Md3SizeMode;
use bevy_ui_material::{Md3CardVariant, Md3Theme};

fn spawn_card(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3Card::<()>::new()
        .variant(Md3CardVariant::Filled)
        .width(Md3SizeMode::Percent(100.0))
        .title("Filled card")
        .supporting_text("A grouped surface")
        .spawn(parent, theme);
}
```
