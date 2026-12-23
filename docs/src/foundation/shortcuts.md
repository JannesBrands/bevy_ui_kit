# Shortcuts

`Shortcuts` binds keyboard activators to named intents, modelled on Flutter's `Shortcuts`. Spawn it around the content that should receive keys. It carries a `ShortcutMap`, `Actions`, and an `ActionListener` on the spawned node.

## Usage

Start with `Shortcuts::new()` for no bindings, or `Shortcuts::with_defaults()` for the standard set. Add each binding with an activator and an intent id, for example `bind(KeyChord::new(KeyCode::KeyS).control(), "save")`. Bind a handler with `action(...)`, then spawn the surface into its parent.

## Options

| Method | Effect |
| --- | --- |
| `Shortcuts::new()` | Creates a surface with no bindings. |
| `Shortcuts::with_defaults()` | Binds `Escape` to `dismiss`, `PageUp` to `page_up`, and `PageDown` to `page_down`. |
| `bind(KeyChord, intent)` | Binds a physical key chord to an intent. |
| `KeyChord::shift()` | Adds the Shift modifier to a chord. |
| `KeyChord::control()` | Adds the Control modifier to a chord. |
| `KeyChord::alt()` | Adds the Alt modifier to a chord. |
| `KeyChord::super_key()` | Adds the Super modifier to a chord. |
| `KeyChord::include_repeats(bool)` | Sets whether key repeats count. |
| `bind_logical(LogicalKeyChord, intent)` | Binds a logical key chord to an intent. |
| `bind_character(CharacterChord, intent)` | Binds a produced character to an intent. |
| `bind_activator(ShortcutActivator, intent)` | Binds any activator, including logical-key sets. |
| `action(...)` | Registers a handler for an intent. |
| `action_outcome(...)` | Registers a handler with enabled and consumes-key outcome predicates. |
| `override_action(...)` | Registers a dispatcher override for an intent. |
| `listen(...)` | Adds a listener for an intent. |
| `enabled(...)` | Sets whether the action map is enabled. |
| `focus_id(...)` | Gates dispatch on a `FocusScopeState` focus id. |

The default intent ids are also exported as `DISMISS_INTENT`, `PAGE_UP_INTENT`, and `PAGE_DOWN_INTENT`. A new binding replaces any existing binding for the same activator.

## Behaviour

Dispatch runs along the focused entity's `ChildOf` chain only. If nothing is focused, no shortcut fires. At each ancestor, the `FocusKeyHandler` runs before that entity's shortcut step. Handlers or actions that return stopping outcomes suppress lower handling.

Actions receive the entity and `&mut Commands`. `ActionInvoked` is emitted when a handler runs. The `handle_shortcuts_system` performs dispatch. It uses native focused-input dispatch when active, and polling fallback otherwise.

In the demo, the surface autofocuses. Press `K` to increment, `J` to decrement, or `Shift+R` to reset. The status line reports the invoked intent and the current value.

## Accessibility

`Shortcuts` adds no focus semantics and no visual hints of its own. Give the surface a `FocusSurface`. Render the focus state and the shortcut labels yourself. Keep modifier conventions platform-appropriate, and use `TextEditShortcutProfile` for text editing.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-shortcuts" title="Shortcuts interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-shortcuts)

## Try it

- Click the shortcut surface to focus it.
- Press `K` to increment, `J` to decrement, and `Shift+R` to reset.
- Watch the value in the status line update for each invoked intent.

## Minimal example

```rust
use bevy::input::keyboard::KeyCode;
use bevy::prelude::*;
use bevy_ui_foundation::{FocusSurface, IntoUiElement, KeyChord, ParentElement, Shortcuts, UiText};

fn spawn_shortcuts(commands: &mut Commands, parent: Entity) {
    FocusSurface::new("shortcut-surface")
        .autofocus(true)
        .child(
            Shortcuts::with_defaults()
                .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
                .action("save", |_entity, _commands| info!("saved"))
                .child(UiText::new("Press Ctrl+S")),
        )
        .spawn_into(commands, Some(parent));
}
```
