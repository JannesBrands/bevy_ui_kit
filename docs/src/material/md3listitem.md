# Md3ListItem

`Md3ListItem` is the standalone row builder for Material Design 3 lists. Use it for one list row, on its own or inside a list.

## Usage

Create it with `Md3ListItem::<()>::new()`. Compose the row content, configure the row, then call `.spawn(parent, theme)`.

Content methods are `.headline(...)` and `.supporting_text(...)`. Use `.leading(...)` or `.trailing(...)` for text slots. Use `.leading_icon(...)` or `.trailing_icon(...)` for icon slots. Use `.leading_entity(...)` or `.trailing_entity(...)` for pre-spawned widgets.

## Options

| Method | Effect |
| --- | --- |
| `.lines(Md3ListItemLines::OneLine)` | Sets the row to one line. |
| `.lines(Md3ListItemLines::TwoLine)` | Sets the row to two lines. |
| `.lines(Md3ListItemLines::ThreeLine)` | Sets the row to three lines. |
| `.style(Md3ListItemStyle::Baseline)` | Sets the `Baseline` style. |
| `.style(Md3ListItemStyle::Expressive)` | Sets the `Expressive` style. |
| `.kind(Md3ListItemKind::Standard)` | Sets the `Standard` kind. |
| `.kind(Md3ListItemKind::Segmented)` | Sets the `Segmented` kind. |
| `.dense(true)` | Makes the row dense. |
| `.visual_density(...)` | Sets the visual density. |
| `.title_alignment(...)` | Sets the title alignment. |
| `.min_tile_height(dp)` | Sets the minimum tile height. |
| `.selected(true)` | Marks the row as selected. |
| `.disabled(true)` | Disables the row. |
| `.interactive(false)` | Makes the row non-interactive. |
| `.index(n)` | Sets the row index. |
| `.tile_color(...)` | Overrides the tile colour. |
| `.selected_tile_color(...)` | Overrides the selected tile colour. |
| `.theme_data(...)` | Overrides theming for this row. |

## Behaviour

- The default is an interactive baseline one-line item. It has `16 dp` start padding, `24 dp` end padding, and a `16 dp` slot gap.
- Baseline rows start at `56 dp`, `72 dp`, or `88 dp` for one, two, or three lines. Dense rows start at `48 dp`, `64 dp`, or `76 dp`.
- Selection recolours the headline and supporting text to `primary`. Slots stay `onSurfaceVariant`.
- Activation emits the stock `Activate` event.
- With a parent that owns `Md3ListState`, the shared observer moves selection. It emits `Md3SelectionChanged`.
- A standalone item without a list parent is not an error. Selection is a no-op. Host observers still receive `Activate`.
- The demo shows one-, two-, and three-line rows, plus expressive segmented, dense, and disabled items. It also shows icon, text, and custom-entity leading slots.

## Accessibility

- Items expose a `ListItem` semantic role. They expose a labelled button-like target.

## Limitations

- A slot holds one source. Entity beats icon beats text.
- Tile colours are spawn-time snapshots.
- Slots support only one leading and one trailing element.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3listitem" title="Md3ListItem interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3listitem)

## Try it

- Inspect the one-, two-, and three-line rows, plus the expressive segmented, dense, and disabled items.
- Check the icon, text, and custom-entity leading slots.
- Click an enabled row to move selection. Read `Selected item index N` in the status pill.
- Confirm the disabled item stays inert.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::containment::Md3ListItem;
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::Md3Theme;

fn spawn_item(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3ListItem::<()>::new()
        .headline("Documents")
        .supporting_text("24 files")
        .leading_icon(Md3IconId::Home)
        .trailing_icon(Md3IconId::ChevronRight)
        .spawn(parent, theme);
}
```
