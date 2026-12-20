# Shortcuts

`Shortcuts` is the keyboard shortcut surface modeled on Flutter's `Shortcuts`. It spawns a fluent node carrying `ShortcutMap`, `Actions`, and `ActionListener`, and binds keyboard activators to intent IDs. Build it with `Shortcuts::new()` for no bindings, or `Shortcuts::with_defaults()` to opt into `Escape` to `dismiss`, `PageUp` to `page_up`, and `PageDown` to `page_down` (`DISMISS_INTENT`, `PAGE_UP_INTENT`, `PAGE_DOWN_INTENT`). Add bindings with `bind(KeyChord::new(KeyCode::KeyS).control(), "save")`, where `KeyChord` supports `shift()`, `control()`, `alt()`, `super_key()`, and `include_repeats(bool)`; `bind_logical(LogicalKeyChord, intent)` and `bind_character(CharacterChord, intent)` cover logical keys and produced characters, and `bind_activator(ShortcutActivator, intent)` accepts any activator including logical-key sets. A new binding replaces any existing binding for the same activator.

Dispatch runs along the focused entity's `ChildOf` chain only—if nothing is focused, no shortcut fires. At each ancestor the `FocusKeyHandler` runs before that entity's shortcut step, and handlers or actions returning stopping outcomes suppress lower handling. `Shortcuts` also exposes `action`, `action_outcome`, `override_action`, `listen`, `enabled`, and `focus_id`; actions receive the entity and `&mut Commands`, while `listen` attaches an `ActionListener` callback and `ActionInvoked` is emitted when a handler runs. `handle_shortcuts_system` performs dispatch, using native focused-input dispatch when active and polling fallback otherwise. In the demo, the shortcut surface autofocuses; press K to increment, J to decrement, or Shift+R to reset and watch the status line report the invoked intent and current value. Shortcuts add no focus semantics or visual hints of their own: give the surface a `FocusSurface`, render focus state and shortcut labels, and keep modifier conventions platform-appropriate using `TextEditShortcutProfile` for text editing.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-shortcuts" title="Shortcuts interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-shortcuts)

## Try it

Click the shortcut surface to focus it, then press K to increment, J to decrement, and Shift+R to reset. Watch the value in the status line update for each invoked intent.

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
