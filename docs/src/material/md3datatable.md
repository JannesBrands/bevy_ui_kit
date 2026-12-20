# Md3DataTable

`Md3DataTable` lays out a Material Design 3 heading row and data rows in a fixed-column grid. Create an empty table with `Md3DataTable::new()`, then add `.column("Dish")`, `.numeric_column("Calories")`, or `.column_spec(Md3DataColumn::new("...").width(dp))`, followed by rows via `.row(["Cupcake", "305"])`, `.row_spec(Md3DataRow::new([...]).selected(true))`, or `.rows([...])`. Call `.sort(column, ascending)` to sort at spawn, `.label("...")` for the region name, and tune `.heading_height(56.0)`, `.row_height(min, max)`, `.horizontal_margin(24.0)`, `.column_spacing(56.0)`, `.divider_thickness(1.0)`, or `.show_divider(bool)` before `.spawn(parent, theme)`.

Text columns align to the start and numeric columns to the trailing edge; numeric sorting parses values as numbers while text sort is case-insensitive and stable. Activating a heading cell toggles `Md3DataTableState` between ascending and descending, reorders the existing row entities in place, and animates the sort arrow over 150 ms with rotation and fade. Each heading is a keyboard-focusable button with focus-ring feedback and sort-state metadata (`selected` plus localized direction text). Selected rows paint an 8 % `primary` state layer and `primary` text.

Theme overrides flow through `.theme_data(Md3DataTableThemeData)`. Known limitations: row selection is declarative via `Md3DataRow::selected` and is not toggled by row clicks; there is no built-in horizontal scroll container, so narrow windows should wrap the table in a scroll view; and the table is a fixed column grid rather than a general arbitrary-cell layout.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3datatable" title="Md3DataTable interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3datatable)

## Try it

Click the Dessert, Calories, Fat (g), or Carbs (g) headings to sort ascending and descending and watch the arrow rotate, inspect the right-aligned numeric columns and the pre-selected Cupcake row, and read `Sorting by column N` in the status pill.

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
