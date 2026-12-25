//! The on-screen keyboard for native [`EditableText`] editors on the web.
//!
//! Winit does not open the keyboard of a browser. A browser opens it only for
//! a focused HTML text element, so this module does what the web engine of
//! Flutter does: a hidden `<input>` or `<textarea>` holds the text and the
//! selection of the focused editor. The keyboard, its autocorrection and its
//! composition work on this element, and the changes go to the editor.
//!
//! The element gets the focus only if the user works by touch. With a mouse
//! and a real keyboard, the canvas keeps the focus.
//!
//! A field with [`AutofillHints`] gets an element of its own, in one HTML form
//! with the other fields of its [`AutofillGroup`]. The browser then fills and
//! saves them like those of any login form. For this, the element of a password
//! holds the real text. All other fields share two elements outside of a form,
//! and those only get the mask characters of a password.
//!
//! [`AutofillGroup`]: crate::input::AutofillGroup
//! [`AutofillHints`]: crate::input::AutofillHints
//! [`EditableText`]: bevy::text::EditableText

#[cfg(any(target_arch = "wasm32", test))]
mod autofill;
#[cfg(any(target_arch = "wasm32", test))]
mod composition;
#[cfg(target_arch = "wasm32")]
mod dom;
#[cfg(target_arch = "wasm32")]
mod dom_element;
#[cfg(target_arch = "wasm32")]
mod dom_form;
#[cfg(any(target_arch = "wasm32", test))]
mod editing;

use crate::TextCapitalization;
use bevy::app::App;
use bevy::ecs::prelude::*;

/// The kind of keyboard for an editor (Flutter `TextInputType`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SoftKeyboardInputMode {
    /// Plain text.
    #[default]
    Text,
    /// Text with more than one line.
    Multiline,
    /// No on-screen keyboard.
    None,
    /// Digits.
    Number,
    /// Digits and a decimal separator.
    Decimal,
    /// A telephone number.
    Tel,
    /// An email address.
    Email,
    /// A web address.
    Url,
    /// A search term.
    Search,
}

/// The label of the Enter key (Flutter `TextInputAction`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SoftKeyboardEnterKey {
    /// The label that the platform selects.
    #[default]
    Default,
    /// Ends the input.
    Done,
    /// Goes to the entered target.
    Go,
    /// Goes to the next field.
    Next,
    /// Goes to the previous field.
    Previous,
    /// Starts a search.
    Search,
    /// Sends the text.
    Send,
}

/// What an editor asks of the on-screen keyboard.
///
/// The component goes on the entity with the
/// [`EditableText`](bevy::text::EditableText). The kits keep it in step with
/// the state of their fields. An editor without it gets the default.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SoftKeyboardHints {
    /// Whether the text is a password.
    pub obscured: bool,
    /// Whether the keyboard may correct the text.
    pub autocorrect: bool,
    /// The kind of keyboard.
    pub input_mode: SoftKeyboardInputMode,
    /// The label of the Enter key.
    pub enter_key: SoftKeyboardEnterKey,
    /// What the keyboard writes in capitals.
    pub capitalization: TextCapitalization,
}

impl Default for SoftKeyboardHints {
    fn default() -> Self {
        Self {
            obscured: false,
            autocorrect: true,
            input_mode: SoftKeyboardInputMode::default(),
            enter_key: SoftKeyboardEnterKey::default(),
            capitalization: TextCapitalization::default(),
        }
    }
}

/// Writes `hints` to the editor `entity` if they differ from `current`.
pub fn sync_soft_keyboard_hints(
    commands: &mut Commands<'_, '_>,
    entity: Entity,
    current: Option<&mut Mut<'_, SoftKeyboardHints>>,
    hints: SoftKeyboardHints,
) {
    if let Some(current) = current {
        current.set_if_neq(hints);
    } else {
        commands.entity(entity).insert(hints);
    }
}

/// Whether the hidden element of the on-screen keyboard has the focus.
///
/// The window then reports that it has no focus, but the app still has it.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SoftKeyboardActive(pub bool);

/// Connects the native editors to the on-screen keyboard of the browser.
pub(super) fn register_soft_keyboard(app: &mut App) {
    app.init_resource::<SoftKeyboardActive>();
    #[cfg(target_arch = "wasm32")]
    {
        composition::register(app);
        dom::register(app);
    }
}
