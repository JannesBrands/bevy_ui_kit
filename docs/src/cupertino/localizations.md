# Localizations

`CupertinoLocalizations` is a plain resource. It holds the fixed UI strings that Cupertino widgets paint or announce. Insert a customised copy when your app needs other words or another language.

## Usage

Insert the resource during setup. Its English defaults match Flutter's `DefaultCupertinoLocalizations` byte for byte.

The resource holds these strings:

- Painted labels: `clear_button_label`, `search_placeholder`, `cancel_button_label`, `back_button_label`, `today_label`, `am_label`, `pm_label`, and the timer unit words.
- Toolbar labels: `toolbar_cut_label`, `toolbar_copy_label`, `toolbar_paste_label`, `toolbar_select_all_label`, `toolbar_undo_label`, and `toolbar_redo_label`.
- Semantics and formats: `tab_semantics_format`, `alert_dialog_label`, `modal_barrier_dismiss_label`, `menu_dismiss_label`, the expansion-tile hints, the date-picker semantics formats, and the date column orders.

Build variants with `with_clear_button_label`, `with_cancel_button_label`, and the sibling builders. Or mutate the fields directly.

## Behaviour

Helper methods render the format templates:

- `tab_semantics_label(index, count)`
- `date_picker_hour_semantics_label(hour)`
- `date_picker_minute_semantics_label(minute)`
- `expansion_tile_semantics_hint(expanded)`

Date and month formatting is separate. It follows the `Locale` on `CupertinoThemeData`.

The column orders `date_picker_date_order` and `date_picker_date_time_order` are pure data. They default to US English. Set them for another locale's layout.

Widgets read the resource through `Option<Res<_>>`. Omit the resource to keep the English defaults.

## Accessibility

- Modal containers carry `CupertinoLocalizationLabel` with a `CupertinoLocalizationLabelKind` of `ModalBarrier { dismissible }`, `MenuDismiss`, or `AlertDialog`.
- `sync_cupertino_localization_labels_system` writes the matching string into each entity's `SemanticsProperties` label. It leaves the role and other fields intact.
- Widgets stamp these markers themselves.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-localizations" title="Localizations interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-localizations)

## Try it

- Choose English, French, Spanish, or German in the locale switcher. Watch every `CupertinoLocalizations` label in the table and accessibility-marker rows update.
- Read the status line. It shows `CupertinoThemeData.locale` (`en-US`, `fr-FR`, `es-ES`, `de-DE`).
- Compare the rendered strings with the active preset's values.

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
