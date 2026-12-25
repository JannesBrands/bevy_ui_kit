//! `Md3TextFormField`: validator/autovalidate wrapper (WP-5/T9).
//!
//! A thin builder over [`Md3TextField`] plus a sync system mirroring
//! the foundation's [`AutovalidateMode`] contract
//! (`text_form_field.dart:114-152`): changed text re-validates per the
//! mode and the result lands in the field's `error_text`.
//! `force_error_text` always wins over the validator.
//!
//! The foundation `FormFieldState` stays the host's group-form state;
//! this wrapper drives the Md3 field state directly so the visual shell
//! needs no second state machine.

use bevy::ecs::change_detection::{DetectChanges, Mut};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy_ui_foundation::{
    AnnouncementPlatform, AutofillHint, AutovalidateMode, MediaQueryData, MediaQueryDataComponent,
    PendingAnnouncements, deliver_form_announcement, supports_announce_for,
};

use crate::core::form_order::{Md3FormFieldOrder, next_form_field_order};
use crate::foundations::theme::Md3Theme;

use super::text_field::Md3TextField;
use super::text_state::Md3TextFieldState;

/// Validator/autovalidate state attached by [`Md3TextFormField::spawn`].
#[derive(Component, Debug, Clone)]
pub struct Md3TextFormFieldState {
    /// Validation function returning the error message, if any.
    pub validator: Option<fn(&str) -> Option<String>>,
    /// When validation runs automatically.
    pub autovalidate: AutovalidateMode,
    /// Error text forced over the validator result, if set.
    pub force_error_text: Option<String>,
    /// Whether the value changed since spawn (user interaction).
    pub touched: bool,
    /// Last synced value, for touched detection.
    pub(super) last_value: String,
    /// Focus flag on the previous sync pass (for `OnUnfocus`).
    pub(super) was_focused: bool,
}

/// Builder for a validated text form field (WP-5/T9).
#[derive(Debug, Clone)]
pub struct Md3TextFormField {
    field: Md3TextField,
    validator: Option<fn(&str) -> Option<String>>,
    autovalidate: AutovalidateMode,
    force_error_text: Option<String>,
}

impl Md3TextFormField {
    /// Creates a form field with a floating `label`.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            field: Md3TextField::new(label),
            validator: None,
            autovalidate: AutovalidateMode::Disabled,
            force_error_text: None,
        }
    }

    /// Sets the initial value.
    #[must_use]
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.field = self.field.value(value);
        self
    }

    /// Sets the placeholder shown while empty.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.field = self.field.placeholder(placeholder);
        self
    }

    /// Sets the autofill hints forwarded to the inner text field.
    #[must_use]
    pub fn autofill_hints(self, hints: impl IntoIterator<Item = AutofillHint>) -> Self {
        Self {
            field: self.field.autofill_hints(hints),
            ..self
        }
    }

    /// Sets the validator: `Some(message)` means invalid.
    #[must_use]
    pub const fn validator(mut self, validator: fn(&str) -> Option<String>) -> Self {
        self.validator = Some(validator);
        self
    }

    /// Sets the autovalidate mode (foundation [`AutovalidateMode`]).
    #[must_use]
    pub const fn autovalidate(mut self, mode: AutovalidateMode) -> Self {
        self.autovalidate = mode;
        self
    }

    /// Forces error text over the validator result, if set.
    #[must_use]
    pub fn force_error_text(mut self, text: impl Into<String>) -> Self {
        self.force_error_text = Some(text.into());
        self
    }

    /// Sets the supporting helper text shown below the field while
    /// it is valid (a validation/forced error replaces it, B25-05).
    #[must_use]
    pub fn supporting_text(mut self, text: impl Into<String>) -> Self {
        self.field = self.field.supporting_text(text);
        self
    }

    /// Returns the configured inner text-field state.
    #[must_use]
    pub const fn state(&self) -> &Md3TextFieldState {
        self.field.state()
    }

    /// Spawns the inner text field and attaches the form state.
    #[must_use]
    pub fn spawn(&self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        // B25-05: a forced error is baked into the inner field state
        // at spawn (footer + border paint from frame one); the sync
        // below keeps it winning over the validator afterwards.
        let mut field = self.field.clone();
        if let Some(forced) = &self.force_error_text {
            field = field.error_text(forced.clone());
        }
        let entity = field.spawn(parent, theme);
        let order = next_form_field_order();
        parent.commands().entity(entity).insert((
            Md3TextFormFieldState {
                validator: self.validator,
                autovalidate: self.autovalidate,
                force_error_text: self.force_error_text.clone(),
                touched: false,
                last_value: self.field.state().value.clone(),
                was_focused: self.field.state().focused,
            },
            order,
        ));
        entity
    }
}

/// Re-validates form fields whose text state changed (WP-5/T9).
///
/// `force_error_text` wins in every mode; otherwise the mode decides
/// (always / touched / unfocus transition / touched-if-error). Writes
/// are diff-guarded so the Changed event from an error write does not
/// loop.
///
/// When any error changes in a sync pass, the announcement is the first
/// non-empty error across all fields in stable form/spawn order (not
/// merely the smallest entity index among this frame's changed fields)
/// on that field's entity. It is gated by its effective
/// `MediaQuery.supports_announce` and delivered through the shared
/// platform delay policy (WP-26-3/TXT-09 + WP-28-1/TXT-09 +
/// WP-29-1/TXT-09 rest; Flutter's `validate()` announces only the
/// first error, `form.dart:395-431`).
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system signature: the optional media/platform/pending resources preserve the standalone host contract"
)]
pub(super) fn sync_text_form_field_system(
    mut commands: Commands,
    media: Option<Res<MediaQueryData>>,
    media_components: Query<&MediaQueryDataComponent>,
    parents: Query<&ChildOf>,
    platform: Option<Res<AnnouncementPlatform>>,
    mut pending_announcements: Option<ResMut<PendingAnnouncements>>,
    mut fields: Query<(
        Entity,
        Mut<'_, Md3TextFieldState>,
        &mut Md3TextFormFieldState,
        Option<&Md3FormFieldOrder>,
    )>,
) {
    let mut error_changed = false;
    let mut current_errors: Vec<(u64, Entity, String)> = Vec::new();
    for (entity, mut state, mut form, order) in &mut fields {
        if state.is_changed() {
            if form.last_value != state.value {
                form.touched = true;
                form.last_value.clone_from(&state.value);
            }
            let unfocused_now = form.was_focused && !state.focused;
            form.was_focused = state.focused;

            let next = if let Some(forced) = form.force_error_text.as_ref() {
                Some((forced.clone(), forced.is_empty()))
            } else {
                let should_validate = match form.autovalidate {
                    AutovalidateMode::Always => true,
                    AutovalidateMode::OnUserInteraction => form.touched,
                    AutovalidateMode::OnUnfocus => unfocused_now,
                    AutovalidateMode::OnUserInteractionIfError => form.touched && state.is_error(),
                    _ => false,
                };
                should_validate.then(|| {
                    let message = form.validator.and_then(|validate| validate(&state.value));
                    (message.unwrap_or_default(), false)
                })
            };
            if let Some((next_text, next_decoration)) = next {
                if state.error_text != next_text {
                    state.error_text.clone_from(&next_text);
                    if !next_text.is_empty() {
                        error_changed = true;
                    }
                }
                if state.error_decoration != next_decoration {
                    state.error_decoration = next_decoration;
                }
            }
        }
        let error_text = {
            let state_ref: &Md3TextFieldState = &state;
            state_ref.error_text.clone()
        };
        if !error_text.is_empty() {
            let order = order.map_or_else(|| u64::from(entity.index().index()), |order| order.0);
            current_errors.push((order, entity, error_text));
        }
    }
    if error_changed
        && let Some((_, entity, message)) = current_errors
            .iter()
            .min_by_key(|(order, entity, _)| (*order, entity.index().index()))
        && supports_announce_for(*entity, media.as_deref(), &media_components, &parents)
    {
        deliver_form_announcement(
            &mut commands,
            pending_announcements.as_deref_mut(),
            platform.as_deref().copied().unwrap_or_default(),
            *entity,
            message,
        );
    }
}
