# Md3List

`Md3List` is the scrollable container for Material Design 3 list rows. Build it with `Md3List::new()`, then configure generated content with `.items(count)`, `.lines(Md3ListItemLines::{OneLine, TwoLine, ThreeLine})`, `.style(Md3ListItemStyle::{Baseline, Expressive})`, `.kind(Md3ListItemKind::{Standard, Segmented})`, `.dense(true)`, `.visual_density(...)`, `.gap(dp)`, `.selected_index(index)`, `.divide_tiles(true)`, and `.divider(Md3Divider)` before calling `.spawn(parent, theme)`. The default container is a full-width vertical scroll viewport 600 dp high with no selection and one-line baseline rows.

`Md3ListState` owns the selected index, and activating an enabled item updates state, mirrors `Md3Selected` and accessibility metadata on siblings, animates text recolours over 200 ms, and emits `Md3SelectionChanged` on the list root. For large data sets use `.virtualized(total, item_height_dp, overscan)` or `.virtualized_cached(...)`, which materialize only the visible window plus overscan and preserve logical extent with spacers. `md_section_header` adds a themed heading. Custom row content is supported by spawning `Md3ListItem` children rather than using the generated `Item N` rows.

Lists use `surface` and theme text roles, expose a labelled list semantic role, and support drag, wheel, and fling scrolling. Known limitations: generated items always carry uniform `Item N` labels, and `divide_tiles` is ignored by virtualized windows because they keep a fixed item pitch. Selection is single-index only.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3list" title="Md3List interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3list)

## Try it

Compare the baseline one-line list with dividers and the expressive segmented two-line list, click rows in any list to move selection and read the List 1/List 2 status readout, and scroll the 1,000-item virtualized dense list to browse and select items.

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
