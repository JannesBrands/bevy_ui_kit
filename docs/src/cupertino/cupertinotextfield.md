# CupertinoTextField

`CupertinoTextField` is the iOS rounded text entry field. Use it for single-line or multiline text entry. Create a bordered field, or a `borderless()` field, with `CupertinoTextField::new()`.

## Usage

Configure the field, then call `spawn(commands, parent, theme)` to add it to the UI. Observe `CupertinoTextChanged { entity, text }` to react to edits.

## Options

### Presentation

| Method | Effect |
|---|---|
| `value` | Sets the field text. |
| `placeholder` | Sets the placeholder text. |
| `prefix` | Sets the prefix content. |
| `suffix` | Sets the suffix content. |
| `prefix_icon(CupertinoIcon)` | Sets the prefix icon. |
| `suffix_icon(CupertinoIcon)` | Sets the suffix icon. |
| `clear_button_mode(CupertinoOverlayVisibilityMode)` | Controls clear button visibility. Default `Never`. |
| `prefix_mode` | Controls prefix visibility. Default `Always`. |
| `suffix_mode` | Controls suffix visibility. Default `Always`. |
| `background_color` | Sets the background colour. |
| `border_color` | Sets the border colour. |
| `border_radius` | Sets the corner radius. Default `5` dp. |
| `border_width` | Sets the border width. |
| `min_height` | Sets the minimum height. |
| `accessibility_label` | Sets the accessibility label. |

A lone known icon glyph passed through `prefix` or `suffix` is marked the same way. It is painted in the icon font.

### Behavioural builders

- Field state: `disabled`, `read_only`, `secure`.
- Length, lines and layout: `max_chars`, `max_lines`, `min_lines`, `expands`, `flex`.
- Text handling: `text_align`, `text_direction`, `keyboard_type`, `text_input_action`, `input_formatter(s)`, `text_capitalization`, `autofill_hints`, `smart_dashes`, `smart_quotes`, `error_text`.
- Focus and cursor: `select_all_on_focus`, `autofocus`, `show_cursor`, `cursor_*`.
- Secure display: `obscuring_character`.
- Clear button and selection: `clear_button_label`, `magnifier_enabled`, `selection_form_factor`.

## Behaviour

### Editing engine

When Bevy's native `TextInput` pipeline is active, the `EditableText` buffer is the live editor. `CupertinoTextFieldState` mirrors that buffer. Without that pipeline, the state machine uses the shared `TextEditCore` keyboard engine.

Caret and selection indices count grapheme clusters. IME preedit is supported. Undo and redo are supported.

### Events

- Edits emit `CupertinoTextChanged { entity, text }`.
- `Enter` emits `CupertinoEditingComplete` and `CupertinoSubmitted { entity, value }`.
- `CupertinoTextInputAction` controls what `Enter` does. The default is `Submit`. Other values are `Done`, `Next`, `Previous`, `Newline`, `Search`, `Go`, and `Send`.
- `CupertinoTapOutside` is notification-only. It does not unfocus the field on its own.

### Secure fields

Secure fields render bullets. The default obscuring character is `•`. Secure fields scrub clipboard copy and cut. They never autocorrect.

### Autofill

`autofill_hints` tells the browser what a field is for, such as a user name, a password, or a one-time code. On the web, the browser can then offer saved values while the user types with an on-screen keyboard. Put an `AutofillGroup` on a parent of fields that belong together. The browser fills these fields together, and offers to save them when the group is despawned. On other platforms, the hints have no effect yet.

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::components::text_inputs::CupertinoTextField;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;
use bevy_ui_foundation::{AutofillGroup, AutofillHint};

fn spawn_login(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let group = commands
        .spawn((AutofillGroup, Node::default(), ChildOf(parent)))
        .id();
    CupertinoTextField::new()
        .placeholder("User name")
        .autofill_hints([AutofillHint::Username])
        .spawn(commands, group, theme);
    CupertinoTextField::new()
        .placeholder("Password")
        .secure(true)
        .autofill_hints([AutofillHint::Password])
        .spawn(commands, group, theme);
}
```

### Demo

The demo shows a standard field. It has a person prefix glyph. Its clear button uses `WhileEditing`. Its keyboard action is `Done`. A live `Value:` line shows the current text.

Alongside it are secure, read-only, and disabled states. There are overlay visibility variants, a custom decorated field, and a multiline notes field.

A status pill reports `CupertinoTextChanged`, `CupertinoEditingComplete`, `CupertinoSubmitted`, and `CupertinoTapOutside`. Each report includes the acting field's tag.

## Limitations

Host hints such as `keyboard_type`, `autocorrect`, and `dictation` are stored. They do not switch platform keyboards.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinotextfield" title="CupertinoTextField interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinotextfield)

## Try it

- Click into `Standard field` and type. Watch the live `Value:` line and status pill. Its person prefix, clear icon, and `Done` action demonstrate the standard state. `Enter` submits.
- Edit `Secure` to see bullets and masked readouts.
- Confirm `Read-only` keeps focus and selection but refuses edits.
- Confirm `Disabled` rejects focus.
- Try the `NotEditing` `$`/`USD` overlays.
- Try the `Always` suffix. It suppresses the clear button.
- Try the centered blue-bordered custom field.
- Try the multiline notes field. `Enter` inserts a newline instead of submitting.
- On a phone, fill in the login under `Autofill` and press `Sign In`. The browser can offer to save it.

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
