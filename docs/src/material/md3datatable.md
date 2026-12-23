# Md3DataTable

`Md3DataTable` lays out a Material Design 3 heading row and data rows in a fixed-column grid. Use it when every row shares the same columns.

## Usage

Create an empty table with `Md3DataTable::new()`. Add columns first. Then add rows. Spawn the table with `.spawn(parent, theme)`.

Call `.sort(column, ascending)` before spawning to sort at spawn. Call `.label("...")` to set the region name.

## Options

| Method | Effect |
| --- | --- |
| `.column("Dish")` | Adds a text column. |
| `.numeric_column("Calories")` | Adds a numeric column. |
| `.column_spec(Md3DataColumn::new("...").width(dp))` | Adds a column spec with width `dp`. |
| `.row(["Cupcake", "305"])` | Adds one data row. |
| `.row_spec(Md3DataRow::new([...]).selected(true))` | Adds a data row spec. It can mark the row selected. |
| `.rows([...])` | Adds data rows from an array. |
| `.sort(column, ascending)` | Sorts by `column` at spawn. `ascending` sets the direction. |
| `.label("...")` | Sets the region name. |
| `.heading_height(56.0)` | Sets the heading row height. |
| `.row_height(min, max)` | Sets the minimum and maximum row height. |
| `.horizontal_margin(24.0)` | Sets the horizontal margin. |
| `.column_spacing(56.0)` | Sets the column spacing. |
| `.divider_thickness(1.0)` | Sets the divider thickness. |
| `.show_divider(bool)` | Sets divider visibility. |
| `.theme_data(Md3DataTableThemeData)` | Overrides the table theme. |

## Behaviour

### Alignment and sorting

- Text columns align to the start. Numeric columns align to the trailing edge.
- Numeric sorting parses values as numbers.
- Text sorting is case-insensitive and stable.
- Activating a heading cell toggles `Md3DataTableState` between ascending and descending.
- Activation reorders the existing row entities in place.
- The sort arrow animates over `150 ms` with rotation and fade.

### Selected rows

- Selected rows paint an `8 %` `primary` state layer.
- Selected rows also use `primary` text.

## Accessibility

- Each heading is a keyboard-focusable button. It has focus-ring feedback.
- Each heading exposes sort-state metadata. The metadata is `selected` plus localized direction text.
- The region name comes from `.label("...")`.

## Limitations

- Row selection is declarative via `Md3DataRow::selected`. Row clicks do not toggle it.
- There is no built-in horizontal scroll container. Wrap the table in a scroll view in narrow windows.
- The table is a fixed column grid. It is not a general arbitrary-cell layout.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3datatable" title="Md3DataTable interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3datatable)

## Try it

- Click the `Dessert`, `Calories`, `Fat (g)`, or `Carbs (g)` headings to sort ascending and descending. Watch the arrow rotate.
- Inspect the right-aligned numeric columns and the pre-selected `Cupcake` row.
- Read `Sorting by column N` in the status pill.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::containment::{Md3DataRow, Md3DataTable};
use bevy_ui_material::Md3Theme;

fn spawn_table(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3DataTable::new()
        .column("Dish")
        .numeric_column("Calories")
        .row(["Cupcake", "305"])
        .row_spec(Md3DataRow::new(["Eclair", "262"]).selected(true))
        .sort(0, true)
        .spawn(parent, theme);
}
```
