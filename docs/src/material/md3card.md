# Md3Card

`Md3Card` groups related content on a Material Design 3 surface. Construct it with `Md3Card::new()` (typed as `Md3Card::<()>::new()` when no action bundle is used), then chain `.variant(Md3CardVariant::Elevated)`, `.title(...)`, `.supporting_text(...)`, `.width(Md3SizeMode::Percent(100.0))`, `.interactive(true)`, or `.disabled(true)` and call `.spawn(parent, theme)`. The default card is elevated, content-sized (`Md3SizeMode::Fit`), and carries a 4 dp margin and 12 dp corner radius. For arbitrary children, `spawn_with_content` mirrors Flutter's `Card(child:)` and supplies no inner padding or gap unless `.padding(...)` / `.gap(...)` is set explicitly.

The three `Md3CardVariant` values map to M3 roles: `Elevated` uses `surfaceContainerLow` with level-1 elevation, `Filled` uses `surfaceContainerHighest` with no elevation, and `Outlined` uses `surface` with an `outlineVariant` border. Interactive cards emit the standard `Activate` event and show ripple and hover feedback; disabled cards dim their content and ignore activation. `Md3CardClipBehavior` defaults to `Visible` (`Clip.none`); `HardEdge` and `AntiAlias` clip content to the rounded shape. Component overrides arrive through `theme_data`, while colour tokens track `Md3Theme` changes.

Interactive cards carry button semantics and act as a single focus target, while non-interactive cards use generic container semantics; a title seeds the accessible label. A known limitation is that `Md3Selected` alone does not paint a selected layer on a card; the demo mirrors selection into `Md3Selected` and `Md3InteractionState::selected` and reports the state in its status pill, so hosts that need a visible selected layer must paint one themselves. Shape clipping uses corner occluders on top of rectangular overflow clipping.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3card" title="Md3Card interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3card)

## Try it

Compare the elevated, filled, and outlined cards, inspect the filled card's custom content slot, click the interactive card to toggle its selected state and read `Interactive card selected` or `Interactive card deselected` in the status pill, and confirm that the disabled card does not respond.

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
