# Table

`Table` arranges rows into a fixed column grid and mirrors Flutter's `Table`. Build it with `Table::new()`, append row wrappers using `.row(TableRow::new().child(...))`, and describe columns with `.column_width(TableColumnWidth)` per column or `.default_column_width(...)` for the rest (default `Flex(1.0)`). `TableColumnWidth` offers `Flex(f32)`, `Fixed(px)`, `Fraction(0.0..=1.0)`, `Percent(0..=100)`, `Intrinsic { flex: Option<f32> }`, `Auto`, `MinContent`, `MaxContent`, and recursive `Min`/`Max` combinators; the enum is `Clone` rather than `Copy`. Set `.vertical_alignment(TableCellVerticalAlignment)` for `Top`, `Middle`, `Bottom`, `Baseline`, or `Fill`, and `.text_direction(TextDirection)` to mirror column order for RTL.

Wrap cells in `TableCell::new()` to stamp per-cell `.vertical_alignment(...)` or `.horizontal_alignment(Alignment)`; unset vertical alignment falls back to the table default, and unset horizontal alignment stretches across the column track. Rows must be non-empty and share the same cell count (debug-asserted), while release builds flatten to the widest row. Analytic width policies resolve natively as grid tracks; intrinsic and combinator policies are priced at runtime by `sync_table_runtime_system`, so their spawn tracks are a first-frame approximation. Borders and row decorations are deliberately not modeled — style cells with padding and background colors instead — and a host `column_gap` is not deducted from priced widths.

The demo shows a three-column Metric/Now/Goal table and switches column-width policies between all-flex and a mixed fixed/intrinsic/flex layout. Keep header and data cells in reading order so assistive technology hears rows consistently.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-table" title="Table interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-table)

## Try it

Click **Cycle column policies** to swap the three columns between `Flex(2.0)`, `Flex(1.0)`, `Flex(1.0)` and `Fixed(110.0)`, `Intrinsic { flex: None }`, `Flex(1.0)`, and watch the Metric/Now/Goal and data rows redistribute. The demo has no cell-text, alignment, fraction, or RTL controls.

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
