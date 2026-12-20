# Localizations

`CupertinoLocalizations` is a plain resource holding the fixed UI strings Cupertino widgets paint or announce. Its English defaults match Flutter's `DefaultCupertinoLocalizations` byte for byte: `clear_button_label`, `search_placeholder`, `tab_semantics_format`, text-selection toolbar labels (`toolbar_cut_label`, `toolbar_copy_label`, `toolbar_paste_label`, `toolbar_select_all_label`, undo/redo), `am_label` and `pm_label`, `today_label`, timer unit words, `cancel_button_label`, `back_button_label`, `alert_dialog_label`, barrier and menu dismiss labels, expansion-tile hints, and date-picker semantics formats plus date column orders. Build variants with `with_clear_button_label`, `with_cancel_button_label`, and sibling builders, or mutate fields directly.

Helper methods render templates: `tab_semantics_label(index, count)`, `date_picker_hour_semantics_label(hour)`, `date_picker_minute_semantics_label(minute)`, and `expansion_tile_semantics_hint(expanded)`. Modal containers carry `CupertinoLocalizationLabel` with a `CupertinoLocalizationLabelKind` of `ModalBarrier { dismissible }`, `MenuDismiss`, or `AlertDialog`; `sync_cupertino_localization_labels_system` writes the matching string into each entity's `SemanticsProperties` label, leaving role and other fields intact. Widgets stamp these markers themselves. Date and month formatting is separate and follows the `Locale` on `CupertinoThemeData`. Date-picker column orders (`date_picker_date_order`, `date_picker_date_time_order`) are pure data with US-English defaults; set them explicitly for another locale's layout. Because widgets read the resource through `Option<Res<_>>`, omitting it keeps the English defaults.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-localizations" title="Localizations interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-localizations)

## Try it

Choose English, French, Spanish, or German in the locale switcher and watch every `CupertinoLocalizations` label in the table and accessibility-marker rows update, along with the status line showing `CupertinoThemeData.locale` (en-US, fr-FR, es-ES, de-DE). Compare the rendered strings with the active preset's values.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoLocalizations;

fn setup(mut commands: Commands) {
    commands.insert_resource(
        CupertinoLocalizations::default()
            .with_clear_button_label("Clear all")
            .with_search_placeholder("Find items")
            .with_cancel_button_label("Dismiss"),
    );
}
```
