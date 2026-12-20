# CupertinoSearchTextField

`CupertinoSearchTextField` is the iOS search bar: a rounded `tertiarySystemFill` field with a 9 dp corner radius, a leading magnifier icon, and a trailing clear icon. Create it with `CupertinoSearchTextField::new()`, which defaults to the placeholder `Search` and a clear button visible while editing, then customize it with `placeholder`, `accessibility_label`, `query`, `disabled`, `prefix_icon`, `suffix_icon`, `item_color`, `item_size` (default 20 dp), `background_color`, `border_radius`, `scroll_entity`, `keyboard_type`, `text_input_action`, `input_formatter(s)`, `text_capitalization`, `select_all_on_focus`, `suffix_mode`, `on_suffix_tap`, `autofocus`, `show_cursor`, cursor properties, `magnifier_enabled`, `selection_form_factor`, and `state()`. It delegates editing to the same text-field engine as `CupertinoTextField`, sizes to its content rather than a fixed height, and uses `CupertinoTextInputAction::Search` for the Enter action.

Every edit emits `CupertinoTextChanged { entity, text }` on the search-field root, and the pure helper `filter(candidates)` performs the matching case-insensitive substring filter (`query`/empty query keeps all candidates). Tapping the trailing icon clears the text by default via `CupertinoSearchSuffixTapBehavior::ClearText`; with `Custom` it emits `CupertinoSearchSuffixTapped` and leaves the text for the host to modify. Binding `scroll_entity` links the field to a page scroll view so the icons and placeholder fade as the field collapses in a sliver header. At enlarged text scales the prefix icon hides while the field is focused once its scaled size reaches 30 dp. `accessibility_label` defaults to the placeholder, secure-style editing rules and events match the shared text input pipeline, and all colors resolve through the active Cupertino theme and text scale.

The demo shows a live search that filters a framework list case-insensitively, ClearText and Custom suffix variants, a disabled field, a styled pill, and a scroll-linked search bound to a 200 px list with fade and top controls.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinosearchtextfield" title="CupertinoSearchTextField interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinosearchtextfield)

## Try it

Type in Live search to filter the framework list and watch Query/Results update along with the status pill. Tap the default suffix to clear the query, or tap the Custom suffix variant to confirm CupertinoSearchSuffixTapped is logged and the text is kept; press Enter to see editing-complete then Submitted with the Search action. Use Scroll to fade and Scroll to top (or scroll the list) to fade the bound search chrome, and compare the disabled and styled pill variants.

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
