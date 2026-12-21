# CupertinoTextField

`CupertinoTextField` is the iOS rounded text entry field. Create a bordered or `borderless()` field with `CupertinoTextField::new()`, then configure presentation with `value`, `placeholder`, `prefix`, `suffix`, `prefix_icon(CupertinoIcon)`, `suffix_icon(CupertinoIcon)` (a lone known icon glyph passed via `prefix`/`suffix` is likewise marked and painted in the icon font), `clear_button_mode(CupertinoOverlayVisibilityMode)` (default `Never`), `prefix_mode` and `suffix_mode` (default `Always`), `background_color`, `border_color`, `border_radius` (default 5 dp), `border_width`, `min_height`, and `accessibility_label`. Behavioral builders include `disabled`, `read_only`, `secure`, `max_chars`, `max_lines`, `min_lines`, `expands`, `text_align`, `text_direction`, `keyboard_type`, `text_input_action`, `input_formatter(s)`, `text_capitalization`, `select_all_on_focus`, `autofocus`, `show_cursor`, `obscuring_character`, `smart_dashes`, `smart_quotes`, `cursor_*`, `clear_button_label`, `magnifier_enabled`, `selection_form_factor`, `flex`, and `error_text`, ending with `spawn(commands, parent, theme)`.

When Bevy's native `TextInput` pipeline is active, the field's `EditableText` buffer is the live editor and `CupertinoTextFieldState` mirrors it; without that pipeline the state machine uses the shared `TextEditCore` keyboard engine. Caret and selection indices count grapheme clusters, IME preedit and undo/redo are supported, and edits emit `CupertinoTextChanged { entity, text }`. Enter emits `CupertinoEditingComplete` and `CupertinoSubmitted { entity, value }` according to `CupertinoTextInputAction` (default `Submit`; also `Done`, `Next`, `Previous`, `Newline`, `Search`, `Go`, `Send`); `CupertinoTapOutside` is notification-only and does not unfocus on its own. Secure fields render bullets (default `•`), scrub clipboard copy/cut, and never autocorrect. Host hints such as `keyboard_type`, `autocorrect`, and `dictation` are stored but do not switch platform keyboards.

The demo shows a standard field with a person prefix glyph, the `WhileEditing` clear button, the `Done` keyboard action, and a live `Value:` line, alongside secure, read-only, and disabled states, overlay visibility variants, a custom decorated field, and a multiline notes field. A status pill reports `CupertinoTextChanged`, `CupertinoEditingComplete`, `CupertinoSubmitted`, and `CupertinoTapOutside` events with the acting field's tag.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinotextfield" title="CupertinoTextField interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinotextfield)

## Try it

Click into Standard field and type, watching the live Value line and status pill; its person prefix, clear icon, and Done action (Enter submits) demonstrate the standard state. Edit Secure to see bullets and masked readouts, confirm Read-only keeps focus and selection but refuses edits, and confirm Disabled rejects focus. Try the NotEditing `$`/`USD` overlays, the Always suffix that suppresses the clear button, the centered blue-bordered custom field, and the multiline notes field where Enter inserts a newline instead of submitting.

## Minimal example

```rust
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoOverlayVisibilityMode, CupertinoTextChanged, CupertinoTextField,
};
use bevy_ui_cupertino::foundations::icons::CupertinoIcon;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_field(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let field = CupertinoTextField::new()
        .placeholder("Type something")
        .prefix(CupertinoIcon::Person.glyph())
        .clear_button_mode(CupertinoOverlayVisibilityMode::WhileEditing)
        .spawn(commands, parent, theme);
    commands.entity(field).observe(
        |changed: On<CupertinoTextChanged>| info!("value: {}", changed.text),
    );
}
```
