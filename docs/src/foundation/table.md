# Table

`Table` arranges rows into a fixed column grid and mirrors Flutter's `Table`. Use it for tabular data with aligned columns.

## Usage

Build it with `Table::new()`. Append row wrappers with `.row(TableRow::new().child(...))`.

Wrap cells in `TableCell::new()` when you need per-cell alignment. See `Options` below.

Rows must be non-empty and share the same cell count. This is debug-asserted. Release builds flatten to the widest row.

## Options

Describe columns with `.column_width(TableColumnWidth)` per column. Use `.default_column_width(...)` for the rest. The default is `Flex(1.0)`. The enum is `Clone` rather than `Copy`.

| `TableColumnWidth` | Meaning |
| --- | --- |
| `Flex(f32)` | Share the remaining space. |
| `Fixed(px)` | Fixed width in pixels. |
| `Fraction(f32)` | Fraction of the table width. Values above `1.0` overflow. |
| `Percent(0..=100)` | Percentage of the table width. |
| `Intrinsic { flex: Option<f32> }` | Size to cell content. |
| `Auto` | Automatic width. |
| `MinContent` | Minimum content width. |
| `MaxContent` | Maximum content width. |
| `Min` / `Max` | Recursive combinators. |

Set `.vertical_alignment(TableCellVerticalAlignment)` for `Top`, `Middle`, `Bottom`, `Baseline`, or `Fill`. Set `.text_direction(TextDirection)` to mirror column order for RTL.

Per cell, stamp `.vertical_alignment(...)` or `.horizontal_alignment(Alignment)` via `TableCell::new()`. Unset vertical alignment falls back to the table default. Unset horizontal alignment stretches across the column track.

## Behaviour

Analytic width policies resolve natively as grid tracks. Intrinsic and combinator policies are priced at runtime by `sync_table_runtime_system`. So their spawn tracks are a first-frame approximation.

The demo shows a three-column `Metric`/`Now`/`Goal` table. It switches column-width policies between all-flex and a mixed fixed/intrinsic/flex layout.

## Accessibility

Keep header and data cells in reading order. Then assistive technology hears rows consistently.

## Limitations

- Borders are modelled with `Table::border(...)`. Row decorations are modelled too, but only as a background color and corner radius.
- A host `column_gap` is not deducted from priced widths.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-table" title="Table interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-table)

## Try it

1. Click **Cycle column policies**. The three columns swap between `Flex(2.0)`, `Flex(1.0)`, `Flex(1.0)` and `Fixed(110.0)`, `Intrinsic { flex: None }`, `Flex(1.0)`.
2. Watch the `Metric`/`Now`/`Goal` and data rows redistribute.
3. Note the limits. The demo has no cell-text, alignment, fraction, or RTL controls.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn cell(text: &str) -> Container {
    Container::new()
        .padding_xy(8.0, 4.0)
        .bg(Color::srgb(0.20, 0.24, 0.32))
        .child(UiText::new(text))
}

fn spawn_table(mut commands: Commands) {
    Table::new()
        .column_width(TableColumnWidth::Flex(2.0))
        .default_column_width(TableColumnWidth::Fixed(80.0))
        .vertical_alignment(TableCellVerticalAlignment::Middle)
        .row(
            TableRow::new()
                .child(TableCell::new().horizontal_alignment(Alignment::CenterLeft).child(cell("Metric")))
                .child(cell("Value")),
        )
        .row(
            TableRow::new()
                .child(TableCell::new().child(cell("Revenue")))
                .child(cell("12")),
        )
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [Grid](grid.md)
- [Column](column.md)
