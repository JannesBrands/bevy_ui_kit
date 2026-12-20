# Md3Autocomplete

`Md3Autocomplete` pairs a Material 3 text field with a filtered options pane, mirroring Flutter's `RawAutocomplete` model. Create it with `Md3Autocomplete::new(label)` and configure `.hint(...)`, `.options(["Alpha", "Beta", "Gamma"])`, `.options_max_height(dp)` (default 200), and `.open_direction(Md3AutocompleteDirection::Down | Up)`. By default the pane filters options case-insensitively by substring through `default_autocomplete_options_builder`; pass `.options_builder(fn(&str, &[String]) -> Vec<usize>)` to supply your own synchronous index filter. Calling `.spawn(commands, parent, theme)` returns the root entity carrying `Md3AutocompleteState`, whose `field` and `pane` fields expose the inner entities.

While the field is focused, typing recomputes the visible options and opens the pane with the first matching row highlighted. Arrow keys move the highlight without wrapping, Page Up and Page Down step by four rows, Ctrl+Up/Down and Home/End jump to the ends while the pane is open, Escape closes only the pane while keeping the text, and Enter or a row click commits the highlighted option back into the field and emits `Md3AutocompleteSelected` with the root entity, options index, and text. The write-back suppresses an immediate requery. When no option matches, Enter submits the typed query instead. The demo shows substring (Framework), prefix-only (Fruit), and height-capped (City) autocomplete fields, Clear framework field and Write "Apricot" to fruit buttons, and a status pill for live queries, submissions, and selections.

The inner field uses the standard filled text-field styling and theme roles, while the options pane is an overlay `ListBox` of `ListItem` rows with active-descendant wiring; rows are not tab stops, keeping focus in the input. The options list is rebuilt from state, with height capped by `options_max_height`. Options are display strings only — generic option types, per-option widgets, and asynchronous builders are documented limitations — and `Md3Autocomplete` does not forward variant or decoration options to its inner field, so use a custom field plus your own pane when those are required.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3autocomplete" title="Md3Autocomplete interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3autocomplete)

## Try it

Type a partial option name into the Framework field to filter by case-insensitive substring (try "bev" or "mat"), or into the Fruit field to see its custom prefix-only builder (try "ap" or "bl"). Move the highlight with the arrow keys, Page Up/Down, or Home/End and confirm with Enter, or click a row with the pointer; the status pill reports the selected option and its index, shows each live query while typing, and reports a submitted query when Enter is pressed with no match. Open the City pane to see its capped height (try "lon" or "ber"), and use Clear framework field and Write "Apricot" to fruit to reset or populate those fields. Press Escape while a pane is open to close the pane only while keeping the current text.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::text_inputs::Md3Autocomplete;
use bevy_ui_material::Md3Theme;

fn spawn_autocomplete(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    Md3Autocomplete::new("Framework")
        .hint("Start typing")
        .options(["Bevy", "Bevy UI", "Bevy ECS", "Foundation"])
        .options_max_height(200.0)
        .spawn(&mut commands, parent, &theme);
}
```
