# CupertinoSearchTextField

`CupertinoSearchTextField` is the iOS search bar.

It is a rounded `tertiarySystemFill` field. Corner radius is `9 dp`. It has a leading magnifier icon and a trailing clear icon.

## Usage

Create it with `CupertinoSearchTextField::new()`. Call `.spawn(commands, parent, theme)` to spawn it.

Defaults:

- Placeholder is `Search`.
- The clear button is visible while editing.
- `item_size` defaults to `20 dp`.
- Enter uses `CupertinoTextInputAction::Search`.

It delegates editing to the same text-field engine as `CupertinoTextField`. It sizes to its content, not a fixed height.

## Options

| Method | Effect |
| --- | --- |
| `.placeholder(...)` | Set the placeholder. |
| `.accessibility_label(...)` | Set the accessibility label. It defaults to the placeholder. |
| `.query(...)` | Set the initial query. |
| `.disabled(...)` | Disable the field. |
| `.prefix_icon(...)` | Set the leading magnifier icon. |
| `.suffix_icon(...)` | Set the trailing clear icon. |
| `.item_color(...)` | Set the icon colour. |
| `.item_size(...)` | Set the icon size. Default is `20 dp`. |
| `.background_color(...)` | Set the background colour. |
| `.border_radius(...)` | Set the corner radius. |
| `.scroll_entity(...)` | Bind the field to a page scroll view. See `Behaviour`. |
| `.keyboard_type(...)` | Set the keyboard type. |
| `.text_input_action(...)` | Set the Enter action. |
| `.input_formatter(...)` / `.input_formatters(...)` | Add or replace input formatters. |
| `.text_capitalization(...)` | Set text capitalization. |
| `.select_all_on_focus(...)` | Select all text on focus. |
| `.suffix_mode(...)` | Set when the suffix icon appears. |
| `.on_suffix_tap(...)` | Set suffix tap behaviour. See `Behaviour`. |
| `.autofocus(...)` | Focus the field on spawn. |
| `.show_cursor(...)` | Set cursor visibility. |
| `.cursor_color(...)`, `.cursor_radius(...)`, `.cursor_height(...)`, `.cursor_width(...)` | Set cursor properties. |
| `.magnifier_enabled(...)` | Enable or disable the magnifier. |
| `.selection_form_factor(...)` | Set the selection form factor. |
| `.state()` | Return the configured state. |

## Behaviour

### Editing

- Every edit emits `CupertinoTextChanged { entity, text }` on the search-field root.
- Secure-style editing rules and events match the shared text input pipeline.
- All colours resolve through the active Cupertino theme and text scale.

### Filtering

The pure helper `filter(candidates)` does case-insensitive substring matching.

- An empty query keeps all candidates.

### Suffix tap

- By default, tapping the trailing icon clears the text. This is `CupertinoSearchSuffixTapBehavior::ClearText`.
- With `Custom`, it emits `CupertinoSearchSuffixTapped`. It leaves the text for the host to modify.

### Scroll-linked collapse

- Binding `scroll_entity` links the field to a page scroll view.
- Icons and placeholder fade as the field collapses in a sliver header.

### Large text

At enlarged text scales, the prefix icon hides while the field is focused. This happens once its scaled size reaches `30 dp`.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinosearchtextfield" title="CupertinoSearchTextField interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinosearchtextfield)

## Try it

- The demo shows a live search that filters a framework list case-insensitively.
- It also shows `ClearText` and `Custom` suffix variants, a disabled field, a styled pill, and a scroll-linked search bound to a `200 px` list with fade and top controls.
- Type in `Live search` to filter the framework list. Watch `Query`/`Results` update, along with the status pill.
- Tap the default suffix to clear the query.
- Tap the `Custom` suffix variant. Confirm `CupertinoSearchSuffixTapped` is logged. The text is kept.
- Press `Enter` to see editing-complete, then `Submitted`, with the `Search` action.
- Use `Scroll to fade` and `Scroll to top`, or scroll the list, to fade the bound search chrome.
- Compare the disabled and styled pill variants.

## Minimal example

```rust
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoSearchSuffixTapBehavior, CupertinoSearchTextField, CupertinoTextChanged,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_search(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let search = CupertinoSearchTextField::new()
        .placeholder("Search")
        .on_suffix_tap(CupertinoSearchSuffixTapBehavior::ClearText)
        .spawn(commands, parent, theme);
    commands.entity(search).observe(
        |changed: On<CupertinoTextChanged>| info!("query: {}", changed.text),
    );
}
```
