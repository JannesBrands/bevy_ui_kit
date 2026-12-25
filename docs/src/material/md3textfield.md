# Md3TextField

`Md3TextField` is the Material 3 text input for single-line and multi-line entry. It has filled and outlined variants. Use it for forms, search boxes, and passwords.

## Usage

Build it with `Md3TextField::new(label)`. Chain options, then call `.spawn(parent, theme)`. Spawn expects a `ChildSpawnerCommands` and returns the field entity.

Call `.build()` instead to get an `Md3TextFieldState` for a custom backend.

## Options

| Method | Effect |
| --- | --- |
| `.variant(Md3TextFieldVariant)` | Pick the filled or outlined variant. |
| `.placeholder(...)` | Set the placeholder text. |
| `.value(...)` | Set the initial text. |
| `.supporting_text(...)` | Set the supporting text below the field. |
| `.error_text(...)` | Set the error text. |
| `.prefix(...)` / `.suffix(...)` | Add text before or after the value. |
| `.prefix_icon(...)` / `.suffix_icon(...)` | Add an icon before or after the value. |
| `.max_chars(usize)` | Limit the number of characters. |
| `.disabled(bool)` | Disable the field. |
| `.read_only(bool)` | Make the field read-only. |
| `.clear_button(bool)` | Add a trailing clear action. See behaviour below. |
| `.obscure_text(bool)` | Hide the text, for passwords. |
| `.max_lines(usize)` / `.min_lines(usize)` | Set the line limits. |
| `.expands(bool)` | Let the field grow with its content. |
| `.keyboard_type(Md3KeyboardType)` | Store a keyboard type hint. See limitations. |
| `.autofill_hints([AutofillHint])` | Say which saved values fit. See behaviour below. |
| `.text_input_action(Md3TextInputAction)` | Set what Enter does. See behaviour below. |
| `.input_formatter(...)` | Format the edited text. |
| `.input_editing_formatter(...)` | Format text while it is being edited. |

### Decoration

| Method | Effect |
| --- | --- |
| `.border(Md3InputBorder)` | Override the input border. |
| `.floating_label_behavior(Md3FloatingLabelBehavior)` | Set when the label floats. |
| `.counter_mode(Md3CounterMode)` | Set how the character counter behaves. |

## Behaviour

### Editing pipeline

When the host runs Bevy's text input pipeline, the value child mirrors a native `TextInput`. Edits write back into the Material state. Without that pipeline, the Material state machine edits headlessly.

Headless editing supports caret movement, selection, clipboard, IME, undo/redo, and formatters.

### Events

Typing and other edits emit `Md3TextChanged`. Enter emits `Md3TextSubmitted`. Enter does not submit when it is set to step focus with `Next`/`Previous`, or to insert a newline in multiline fields.

`.clear_button(true)` adds a trailing clear action. It shows only while the field is focused, enabled, writable, and non-empty. Clearing does not drop focus.

Programmatic state methods return change payloads. The host triggers them if it observes them.

### Appearance

Filled fields use a tonal container with an underline. Outlined fields use a transparent container with a full outline. Focused or error states switch to primary or error border roles.

Floating-label, hint, caret, and button transitions snap under `Md3Theme::reduced_motion`.

The demo covers filled and outlined fields with affixes and supporting text. It shows two error states, a character counter, and a clear action. It shows an obscured password, disabled and read-only states, and live edit and Enter-submission readouts in a status pill.

### Autofill

`.autofill_hints(...)` tells the browser what a field is for, such as a user name, a password, or a one-time code. On the web, the browser can then offer saved values while the user types with an on-screen keyboard. Put an `AutofillGroup` on a parent of fields that belong together. The browser fills these fields together, and offers to save them when the group is despawned. On other platforms, the hints have no effect yet.

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{AutofillGroup, AutofillHint};
use bevy_ui_material::components::text_inputs::Md3TextField;
use bevy_ui_material::Md3Theme;

fn spawn_login(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    commands
        .spawn((AutofillGroup, Node::default(), ChildOf(parent)))
        .with_children(|group| {
            Md3TextField::new("User name")
                .autofill_hints([AutofillHint::Username])
                .spawn(group, &theme);
            Md3TextField::new("Password")
                .obscure_text(true)
                .autofill_hints([AutofillHint::Password])
                .spawn(group, &theme);
        });
}
```

## Accessibility

Fields expose the text-input accessibility role. The role includes the floating label and the localized clear-button label. It also includes selection policy controls.

## Limitations

- The keyboard-type flag is a stored hint, apart from its multiline inference.
- Autocorrect and suggestions flags are stored hints only. Bevy exposes no platform keyboard-type or autocorrect toggle.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3textfield" title="Md3TextField interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3textfield)

## Try it

1. Click a field and type. See its floating label, caret, and value update. The status pill reports live edits with character counts and Enter submissions.
2. In the **Code** field, watch the character counter against its `7`-character limit.
3. In the **Search term** field, focus the field to reveal the trailing clear action, then press it. It clears without dropping focus.
4. Compare the error **Email** field and the **Promo code** error-with-counter field with the disabled field. The disabled field ignores edits and focus.
5. In the read-only **Account ID** field, check that selecting and copying still work.
6. On a phone, fill in the login under **Autofill** and press **Sign in**. The browser can offer to save it.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::text_inputs::{Md3TextField, Md3TextFieldVariant};
use bevy_ui_material::Md3Theme;

fn spawn_fields(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    commands.entity(parent).with_children(|parent| {
        Md3TextField::new("Email")
            .variant(Md3TextFieldVariant::Outlined)
            .placeholder("ada@example.com")
            .supporting_text("We will never share it")
            .spawn(parent, &theme);
        Md3TextField::new("Code")
            .value("ABC-123")
            .max_chars(7)
            .clear_button(true)
            .spawn(parent, &theme);
    });
}
```
