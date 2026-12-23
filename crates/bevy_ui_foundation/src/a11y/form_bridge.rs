//! Bridge from [`FormFieldState`] editing state to
//! [`SemanticsProperties`] (WP-15 step 3, SEM-02).
//!
//! [`sync_form_field_semantics_system`] mirrors the fields the
//! foundation text core owns — textual value, read-only, disabled,
//! validation state, the text-field flag, and the obscured/masked
//! marker — onto the entity's [`SemanticsProperties`], so the regular
//! properties sync writes one consistent AccessKit node.
//!
//! On an entity carrying both components the bridge owns those
//! fields; role, label, description, hint, live region, and custom
//! actions stay host-owned.
//!
//! Documented non-carriers (AccessKit 0.24 has no property for them):
//! * `max_length` — no AccessKit property carries it; dropped here.
//!
//! Obscured/masked fields (WP-28-1/SEM-04): the bridge mirrors
//! `masked` onto [`SemanticsProperties::obscured`], which forces
//! [`accesskit::Role::PasswordInput`] and publishes the masked
//! [`FormFieldState::display_text`] (bullets), never the secret. The
//! raw value never reaches the node.
//!
//! Selection publication (WP-16/SEM-07) lives here at the properties
//! level: per-grapheme `character_lengths` of the *published* display
//! text (masked bullets for obscured fields, so lengths never leak
//! the secret) and the `(anchor, focus)` grapheme selection.
//!
//! The node sync layer turns those into the AccessKit
//! `character_lengths` / `text_selection` properties, using the
//! entity's `NodeId`, which only it knows.

use crate::a11y::SemanticsProperties;
use crate::input::FormFieldState;
use crate::text::grapheme_byte_lengths;
use accesskit::Invalid;
use bevy::ecs::query::Changed;
use bevy::ecs::system::Query;

/// Mirrors the bridge-owned fields of `field` onto `properties`.
///
/// Masked fields publish their [`FormFieldState::display_text`];
/// empty values clear the property (the node sync drops empty strings
/// anyway). A present error (validation or forced) publishes
/// [`Invalid::True`]; no error clears it.
pub fn apply_form_field_to_semantics(field: &FormFieldState, properties: &mut SemanticsProperties) {
    let display = if field.masked {
        field.display_text()
    } else {
        field.value.clone()
    };
    // Selection publication (WP-16/SEM-07) is computed over the same
    // published display text, so a masked field's lengths/selection
    // describe the bullets assistive technology sees, never the secret.
    let lengths = grapheme_byte_lengths(&display);
    let grapheme_len = lengths.len();
    let (anchor, focus) = field.selection_range().unwrap_or_else(|| {
        let caret = field.cursor_char.min(grapheme_len);
        (caret, caret)
    });
    properties.character_lengths = lengths;
    properties.text_selection = Some((anchor.min(grapheme_len), focus.min(grapheme_len)));
    properties.value = (!display.is_empty()).then_some(display);
    properties.read_only = Some(field.read_only);
    properties.disabled = Some(field.disabled);
    properties.obscured = Some(field.masked);
    properties.invalid = field
        .error
        .as_ref()
        .or(field.force_error_text.as_ref())
        .map(|_| Invalid::True);
    properties.text_field = true;
}

/// Syncs [`FormFieldState`] bridges onto [`SemanticsProperties`].
///
/// Change-gated on the form field: runs only for entities whose field
/// changed (or was just inserted), and writes the properties in place
/// so [`sync_semantics_properties_system`](super::sync_semantics_properties_system)
/// republishes the node in the same frame when registered after this
/// system (the `UiFoundationPlugin` chain does).
pub fn sync_form_field_semantics_system(
    mut fields: Query<(&FormFieldState, &mut SemanticsProperties), Changed<FormFieldState>>,
) {
    for (field, mut properties) in &mut fields {
        apply_form_field_to_semantics(field, &mut properties);
    }
}

#[cfg(test)]
mod tests {
    use super::apply_form_field_to_semantics;
    use crate::a11y::SemanticsProperties;
    use crate::input::FormFieldState;
    use accesskit::{Invalid, Role};

    #[test]
    fn bridge_publishes_value_read_only_disabled_and_invalid() {
        let mut field = FormFieldState::new("name", "Your name").with_value("Ada");
        field.read_only = true;
        field.error = Some("Required".to_owned());

        let mut properties = SemanticsProperties::text_field("Name");
        apply_form_field_to_semantics(&field, &mut properties);

        let node = properties.to_accesskit_node();
        assert_eq!(node.role(), Role::TextInput);
        assert_eq!(node.value(), Some("Ada"));
        assert!(node.is_read_only());
        assert_eq!(node.invalid(), Some(Invalid::True));
        // Host-owned label survives the bridge untouched.
        assert_eq!(node.label(), Some("Name"));
    }

    #[test]
    fn bridge_publishes_masked_display_instead_of_the_secret() {
        // SEM-02/T01: an obscured field must never publish its raw
        // value onto the node.
        let mut field = FormFieldState::new("pass", "").with_value("hunter2");
        field.masked = true;

        let mut properties = SemanticsProperties::text_field("Password");
        apply_form_field_to_semantics(&field, &mut properties);

        let node = properties.to_accesskit_node();
        let masked = field.display_text();
        assert_eq!(node.role(), Role::PasswordInput);
        assert_eq!(node.value(), Some(masked.as_str()));
        assert_ne!(node.value(), Some("hunter2"));
        assert!(!node.is_disabled());
    }

    #[test]
    fn bridge_publishes_character_lengths_and_selection() {
        // SEM-07/WP-16: lengths are per-grapheme byte lengths of the
        // published value ("é" as e+combining is one 3-byte cluster);
        // the selection rides along as (anchor, focus) grapheme indices.
        let mut field = FormFieldState::new("name", "").with_value("e\u{301}x");
        field.set_selection(0, 1);

        let mut properties = SemanticsProperties::text_field("Name");
        apply_form_field_to_semantics(&field, &mut properties);

        assert_eq!(properties.character_lengths, vec![3, 1]);
        assert_eq!(properties.text_selection, Some((0, 1)));
        let node = properties.to_accesskit_node();
        assert_eq!(node.character_lengths(), &[3, 1]);

        // No selection: the caret publishes as a degenerate selection.
        let field = FormFieldState::new("name", "").with_value("ab");
        let mut properties = SemanticsProperties::text_field("Name");
        apply_form_field_to_semantics(&field, &mut properties);
        assert_eq!(properties.text_selection, Some((2, 2)));
    }

    #[test]
    fn bridge_clears_value_and_invalid_when_absent() {
        let field = FormFieldState::new("name", "");
        let mut properties = SemanticsProperties::text_field("Name")
            .value("stale")
            .invalid(Invalid::True);
        apply_form_field_to_semantics(&field, &mut properties);
        assert_eq!(properties.value, None);
        assert_eq!(properties.invalid, None);
        assert_eq!(properties.read_only, Some(false));
        assert_eq!(properties.disabled, Some(false));
        assert!(properties.text_field);
    }
}
