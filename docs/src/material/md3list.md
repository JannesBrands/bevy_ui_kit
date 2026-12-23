# Md3List

`Md3List` is the scrollable container for Material Design 3 list rows. Use it to present a set of list items with scrolling and selection.

## Usage

Build it with `Md3List::new()`. Configure its generated content, then call `.spawn(parent, theme)`.

The default container is a full-width vertical scroll viewport. It is `600 dp` high. It has no selection and one-line baseline rows.

For custom rows, spawn `Md3ListItem` children. Do not use the generated `Item N` rows for custom content.

## Options

| Method | Effect |
| --- | --- |
| `.items(count)` | Sets the number of generated items. |
| `.lines(Md3ListItemLines::OneLine)` | Sets generated rows to one line. |
| `.lines(Md3ListItemLines::TwoLine)` | Sets generated rows to two lines. |
| `.lines(Md3ListItemLines::ThreeLine)` | Sets generated rows to three lines. |
| `.style(Md3ListItemStyle::Baseline)` | Sets the `Baseline` row style. |
| `.style(Md3ListItemStyle::Expressive)` | Sets the `Expressive` row style. |
| `.kind(Md3ListItemKind::Standard)` | Sets the `Standard` row kind. |
| `.kind(Md3ListItemKind::Segmented)` | Sets the `Segmented` row kind. |
| `.dense(true)` | Makes the rows dense. |
| `.visual_density(...)` | Sets the visual density. |
| `.gap(dp)` | Sets the gap between rows. |
| `.selected_index(index)` | Sets the selected index. The default is no selection. |
| `.divide_tiles(true)` | Divides the tiles. |
| `.divider(Md3Divider)` | Sets the divider. |
| `.virtualized(total, item_height_dp, overscan)` | Virtualizes a large data set. |
| `.virtualized_cached(...)` | Virtualizes a large data set with caching. |

`md_section_header` adds a themed heading.

## Behaviour

- `Md3ListState` owns the selected index.
- Activating an enabled item updates the state. It mirrors `Md3Selected` and accessibility metadata on siblings.
- Activation animates text recolours over `200 ms`. It emits `Md3SelectionChanged` on the list root.
- `virtualized` and `virtualized_cached` materialize only the visible window plus overscan. They preserve logical extent with spacers.
- Lists use `surface` and theme text roles.
- Lists support drag, wheel, and fling scrolling.
- The demo shows a baseline one-line list with dividers, an expressive segmented two-line list, and a `1,000`-item virtualized dense list.
- Click rows in any list to move selection. Read the `List 1` and `List 2` status readout. Scroll the virtualized list to browse and select items.

## Accessibility

- Lists expose a labelled list semantic role.

## Limitations

- Generated items always carry uniform `Item N` labels.
- `divide_tiles` is ignored by virtualized windows. They keep a fixed item pitch.
- Selection is single-index only.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3list" title="Md3List interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3list)

## Try it

- Compare the baseline one-line list with dividers and the expressive segmented two-line list.
- Click rows in any list to move selection. Read the `List 1` and `List 2` status readout.
- Scroll the `1,000`-item virtualized dense list. Browse and select items.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::containment::{Md3List, Md3ListItemLines};
use bevy_ui_material::Md3Theme;

fn spawn_list(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3List::new()
        .lines(Md3ListItemLines::TwoLine)
        .items(4)
        .selected_index(1)
        .divide_tiles(true)
        .spawn(parent, theme);
}
```
