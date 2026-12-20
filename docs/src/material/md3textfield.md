# Md3TextField

`Md3TextField` is the Material 3 single- and multi-line text input with filled and outlined variants. Build it with `Md3TextField::new(label)` and chain `.variant(Md3TextFieldVariant)`, `.placeholder(...)`, `.value(...)`, `.supporting_text(...)`, `.error_text(...)`, `.prefix(...)`, `.suffix(...)`, `.prefix_icon(...)`, `.suffix_icon(...)`, `.max_chars(usize)`, `.disabled(bool)`, `.read_only(bool)`, `.clear_button(bool)`, `.obscure_text(bool)`, `.max_lines(usize)`, `.min_lines(usize)`, `.expands(bool)`, `.keyboard_type(Md3KeyboardType)`, `.text_input_action(Md3TextInputAction)`, `.input_formatter(...)`, and `.input_editing_formatter(...)`. Decoration overrides include `.border(Md3InputBorder)`, `.floating_label_behavior(Md3FloatingLabelBehavior)`, and `.counter_mode(Md3CounterMode)`. `.spawn(parent, theme)` expects a `ChildSpawnerCommands` and returns the field entity; `.build()` yields `Md3TextFieldState` for a custom backend.

When the host runs Bevy's text input pipeline, the value child mirrors a native `TextInput` and edits project back into the Material state; without it, the Material state machine edits headlessly and supports caret movement, selection, clipboard, IME, undo/redo, and formatters. Typing and other edits emit `Md3TextChanged`; Enter emits `Md3TextSubmitted` unless configured to step focus with `Next`/`Previous` or insert a newline in multiline fields. `.clear_button(true)` adds a trailing clear action while the field is focused, enabled, writable, and non-empty, clearing without dropping focus. The demo covers filled and outlined fields with affixes, supporting text, two error states, a character counter, a clear action, an obscured password, disabled and read-only states, and live edit and Enter-submission readouts in a status pill.

Filled fields use a tonal container with an underline, outlined fields use a transparent container with a full outline, and focused or error states switch to primary or error border roles with floating-label, hint, caret, and button transitions that snap under `Md3Theme::reduced_motion`. Fields expose the text-input accessibility role with the floating label, localized clear-button label, and selection policy controls. The keyboard-type flag is a stored hint apart from its multiline inference, and autocorrect and suggestions flags are stored hints only — Bevy exposes no platform keyboard-type or autocorrect toggle. Programmatic state methods return change payloads for the host to trigger if it observes them.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3textfield" title="Md3TextField interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3textfield)

## Try it

Click a field and type to see its floating label, caret, and value update; the status pill reports live edits with character counts and Enter submissions from the observed fields. In the Code field, watch the character counter against its 7-character limit, and in the Search term field focus the field to reveal the trailing clear action and press it, noting that it clears without dropping focus. Compare the error Email field and the Promo code error-with-counter field with the disabled field, which ignores edits and focus, and the read-only Account ID field, where selecting and copying still work.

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
