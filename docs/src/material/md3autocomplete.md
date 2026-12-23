# Md3Autocomplete

`Md3Autocomplete` pairs a Material 3 text field with a filtered options pane. It mirrors Flutter's `RawAutocomplete` model. Use it when typing should suggest values from a fixed list.

## Usage

Create it with `Md3Autocomplete::new(label)`. Set options and a hint. Finish with `.spawn(commands, parent, theme)`. Spawn returns the root entity. It carries `Md3AutocompleteState`. The state's `field` and `pane` fields expose the inner entities.

## Options

| Method | Effect |
|---|---|
| `.hint(...)` | Set the field hint. |
| `.options([...])` | Set the option strings, such as `["Alpha", "Beta", "Gamma"]`. |
| `.options_max_height(dp)` | Cap the pane height. Default is `200`. |
| `.open_direction(...)` | Open down or up: `Md3AutocompleteDirection::Down` or `Up`. |
| `.options_builder(...)` | Supply a custom synchronous filter. |

## Behaviour

By default the pane filters options case-insensitively by substring through `default_autocomplete_options_builder`. Pass `.options_builder(fn(&str, &[String]) -> Vec<usize>)` for your own synchronous index filter.

While the field is focused, typing recomputes the visible options. The pane opens with the first matching row highlighted. Arrow keys move the highlight without wrapping. Page Up and Page Down step by four rows. Ctrl+Up/Down and Home/End jump to the ends while the pane is open. Escape closes only the pane and keeps the text.

Enter or a row click commits the highlighted option into the field. It emits `Md3AutocompleteSelected` with the root entity, options index, and text. The write-back suppresses an immediate requery. If no option matches, Enter submits the typed query instead.

The options list is rebuilt from state. Its height is capped by `options_max_height`. The inner field uses standard filled text-field styling and theme roles.

### In the demo

- Substring filtering (`Framework`), prefix-only filtering (`Fruit`), and a height-capped pane (`City`).
- `Clear framework field` and `Write "Apricot" to fruit` buttons reset those fields.
- A status pill reports live queries, submissions, and selections.

## Accessibility

The options pane is an overlay `ListBox` of `ListItem` rows. Rows use active-descendant wiring. Rows are not tab stops, so focus stays in the input.

## Limitations

- Options are display strings only. Generic option types, per-option widgets, and asynchronous builders are documented limitations.
- `Md3Autocomplete` does not forward variant or decoration options to its inner field. Use a custom field plus your own pane when you need those.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3autocomplete" title="Md3Autocomplete interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3autocomplete)

## Try it

- Type into `Framework`: try `bev` or `mat` for case-insensitive substring filtering.
- Type into `Fruit`: try "ap" or "ba" for its custom prefix-only builder.
- Move the highlight with arrow keys, Page Up/Down, or Home/End. Confirm with Enter, or click a row. The status pill reports the selected option and its index.
- Watch the status pill show each live query while you type. With no match, press Enter. It reports a submitted query.
- Open the `City` pane: try `lon` or `ber`. Its height is capped.
- Use `Clear framework field` or `Write "Apricot" to fruit` to reset or populate those fields.
- Press Escape while a pane is open. Only the pane closes. The text stays.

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
