//! Form-integrated text field row.
//!
//! [`CupertinoTextFormFieldRow`] wraps a [`CupertinoTextField`] in a
//! [`CupertinoFormRow`], mirrors the field value into [`FormFieldState`],
//! validates it on the configured schedule and paints the inline error text.

use super::{
    Commands, Component, CupertinoColors, CupertinoSubmitted, CupertinoTextCapitalization,
    CupertinoTextColor, CupertinoTextField, CupertinoTextFieldState, CupertinoTextFormFieldLink,
    CupertinoTextInputAction, CupertinoThemeData, Display, Entity,
    FormFieldNativeTextInputDelegated, FormFieldState, Node, On, Query, Res, ResMut, Text,
    TextColor, spawn_text_node,
};
use crate::components::containment::{
    CupertinoFormRow, CupertinoFormRowText, CupertinoFormRowTextRole, CupertinoFormValidator,
    FORM_ROW_ERROR_FONT_WEIGHT,
};
use bevy::ecs::event::EntityEvent;
use bevy::ecs::hierarchy::ChildOf;
use bevy::text::{FontSize, FontWeight, TextFont};
use bevy_ui_foundation::text::grapheme_count;
use bevy_ui_foundation::{
    AnnouncementPlatform, AutofillHint, AutovalidateMode, MediaQueryData, MediaQueryDataComponent,
    PendingAnnouncements, TextInputFormatter, deliver_form_announcement, supports_announce_for,
};
use std::sync::atomic::{AtomicU64, Ordering};

// ---------------------------------------------------------------------------
// Form field row
// ---------------------------------------------------------------------------

/// Static validator preset accepted by [`CupertinoTextFormFieldRow`].
///
/// A row can install a preset through [`CupertinoTextFormFieldRow::validator`], which
/// stores a closure-backed validator and keeps the id for introspection. Hosts can also
/// run the same logic through [`validate_text`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoValidatorId {
    /// The value must contain a non-whitespace character.
    Required,
    /// The value must have one `@` with text around it and a dot in the domain.
    Email,
    /// The value must have at least this many grapheme clusters.
    MinLength(usize),
    /// The value must have at most this many grapheme clusters.
    MaxLength(usize),
}

impl CupertinoValidatorId {
    /// Runs the validator, returning the inline error message on failure.
    #[must_use]
    pub fn validate(self, value: &str) -> Option<String> {
        match self {
            Self::Required => value.trim().is_empty().then(|| "Required".to_owned()),
            Self::Email => match value.trim().split_once('@') {
                Some((local, domain))
                    if !local.is_empty()
                        && !domain.is_empty()
                        && !domain.contains('@')
                        && domain.contains('.') =>
                {
                    None
                }
                _ => Some("Enter a valid email address".to_owned()),
            },
            // Lengths count grapheme clusters (the state's `grapheme_len`
            // semantics), not Unicode scalars: "e\u{301}" is one character
            // to the user even though it is two `char`s.
            Self::MinLength(min) => {
                (grapheme_count(value) < min).then(|| format!("Must be at least {min} characters"))
            }
            Self::MaxLength(max) => {
                (grapheme_count(value) > max).then(|| format!("Must be at most {max} characters"))
            }
        }
    }

    /// Returns the stable semantic name of the validator.
    ///
    /// The name identifies the variant for hosts and logs, for example
    /// `required` or `min_length`; it never includes the configured length.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Required => "required",
            Self::Email => "email",
            Self::MinLength(_) => "min_length",
            Self::MaxLength(_) => "max_length",
        }
    }
}

/// Free-function validator contract: `validate(&str) -> Option<String>`.
///
/// The preset counterpart of the row's closure validator
/// (WP-11/C59): hosts that need custom logic install a closure via
/// `validator_fn` or write
/// [`CupertinoTextFormFieldRowState::error`] themselves.
#[must_use]
pub fn validate_text(validator: CupertinoValidatorId, value: &str) -> Option<String> {
    validator.validate(value)
}

/// Stable spawn ordinal of a form row.
///
/// Used to pick the first validation error in form/spawn order
/// across all rows (found-text-input WP-29-1/TXT-09 rest, Flutter
/// `FormState._fields` registration order, `widgets/form.dart:395-431`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextFormFieldOrder(u64);

static NEXT_FORM_FIELD_ORDER: AtomicU64 = AtomicU64::new(0);

/// Returns the next spawn ordinal for a form row.
///
/// Rows are numbered in spawn order so the first validation error can be
/// picked deterministically.
fn next_form_field_order() -> CupertinoTextFormFieldOrder {
    CupertinoTextFormFieldOrder(NEXT_FORM_FIELD_ORDER.fetch_add(1, Ordering::Relaxed))
}

/// Row state of a [`CupertinoTextFormFieldRow`].
#[derive(Component, Debug, Clone, PartialEq, Default)]
pub struct CupertinoTextFormFieldRowState {
    /// Leading label of the row.
    pub label: String,
    /// Current inline error message.
    pub error: Option<String>,
    /// Validator applied to the field value (WP-11, C59): the
    /// closure form of Flutter's `validator`; a preset installed
    /// through the id builder lands here as a preset-backed closure.
    pub validator: Option<CupertinoFormValidator>,
    /// Static validator preset, retained for introspection when the
    /// validator came from [`CupertinoValidatorId`].
    pub validator_id: Option<CupertinoValidatorId>,
    /// When validation runs automatically (Flutter's
    /// `autovalidateMode`, WP-11/C59 — replaces the former bool).
    pub autovalidate_mode: AutovalidateMode,
    /// Set by a submit event so the next sync validates once.
    pub validate_requested: bool,
    /// Last value both sides agreed on (the bidirectional-sync
    /// witness, WP-11/C59).
    pub last_value: String,
    /// Focus flag of the previous sync pass (for
    /// `AutovalidateMode::OnUnfocus` blur detection).
    pub was_focused: bool,
}

impl CupertinoTextFormFieldRowState {
    /// Validates `value` and stores the resulting error.
    ///
    /// Returns `true` when the value is valid.
    pub fn validate_value(&mut self, value: &str) -> bool {
        self.error = match (&self.validator, self.validator_id) {
            (Some(validator), _) => validator.validate(value),
            (None, Some(id)) => id.validate(value),
            (None, None) => None,
        };
        self.validate_requested = false;
        self.error.is_none()
    }

    /// Returns `true` while an error message is shown.
    #[must_use]
    pub const fn has_error(&self) -> bool {
        self.error.is_some()
    }
}

/// Inline error [`Text`] child of a [`CupertinoTextFormFieldRow`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextFormFieldErrorText {
    /// Owning form row entity.
    pub owner: Entity,
}

/// Emitted when a [`CupertinoTextFormFieldRow`] is saved (on submit).
///
/// Flutter's `FormField.onSaved`
/// (`cupertino/text_form_field_row.dart:142`, WP-11/C59). The event
/// is entity-scoped to the row root and carries the saved value.
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct CupertinoTextFormFieldSaved {
    /// The form-field row entity.
    pub entity: Entity,
    /// The field value at save time.
    pub value: String,
}

/// Builder for the form-integrated text field row.
#[derive(Debug, Clone)]
pub struct CupertinoTextFormFieldRow {
    pub(super) field: CupertinoTextField,
    pub(super) label: String,
    pub(super) validator: Option<CupertinoFormValidator>,
    pub(super) validator_id: Option<CupertinoValidatorId>,
    autovalidate_mode: AutovalidateMode,
}

impl CupertinoTextFormFieldRow {
    /// Creates a row with `label` shown before the field.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            field: CupertinoTextField::borderless(),
            label: label.into(),
            validator: None,
            validator_id: None,
            autovalidate_mode: AutovalidateMode::Disabled,
        }
    }

    /// Sets the field placeholder.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.field = self.field.placeholder(placeholder);
        self
    }

    /// Sets the autofill hints forwarded to the wrapped field.
    #[must_use]
    pub fn autofill_hints(self, hints: impl IntoIterator<Item = AutofillHint>) -> Self {
        Self {
            field: self.field.autofill_hints(hints),
            ..self
        }
    }

    /// Sets the initial field value.
    #[must_use]
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.field = self.field.value(value);
        self
    }

    /// Installs a static validator preset.
    #[must_use]
    pub fn validator(mut self, validator: CupertinoValidatorId) -> Self {
        self.validator_id = Some(validator);
        self.validator = Some(CupertinoFormValidator::from_id(validator));
        self
    }

    /// Installs a validator closure (Flutter's `validator` shape,
    /// WP-11/C59). Non-capturing `fn` pointers work unchanged.
    #[must_use]
    pub fn validator_fn(
        mut self,
        validator: impl Fn(&str) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        self.validator_id = None;
        self.validator = Some(CupertinoFormValidator::new(validator));
        self
    }

    /// Sets when validation runs automatically (Flutter's
    /// `autovalidateMode`).
    #[must_use]
    pub const fn autovalidate_mode(mut self, mode: AutovalidateMode) -> Self {
        self.autovalidate_mode = mode;
        self
    }

    /// Deprecated bool spelling: `true` maps to
    /// [`AutovalidateMode::OnUserInteraction`] (validate after the
    /// first edit — every edit thereafter re-checks), `false` to
    /// [`AutovalidateMode::Disabled`].
    #[deprecated(note = "use autovalidate_mode(AutovalidateMode::OnUserInteraction) (WP-11/C59)")]
    #[must_use]
    pub const fn autovalidate(mut self, autovalidate: bool) -> Self {
        self.autovalidate_mode = if autovalidate {
            AutovalidateMode::OnUserInteraction
        } else {
            AutovalidateMode::Disabled
        };
        self
    }

    /// Replaces the leading label (the form-row prefix).
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Sets what Enter does in the wrapped field (Flutter
    /// `textInputAction`; WP-14/C52 forwarding).
    #[must_use]
    pub fn text_input_action(mut self, action: CupertinoTextInputAction) -> Self {
        self.field = self.field.text_input_action(action);
        self
    }

    /// Appends one formatter to the wrapped field's chain
    /// (WP-14/C52 forwarding).
    #[must_use]
    pub fn input_formatter(mut self, formatter: TextInputFormatter) -> Self {
        self.field = self.field.input_formatter(formatter);
        self
    }

    /// Sets capitalization for inserted text in the wrapped field
    /// (WP-14/F7 forwarding).
    #[must_use]
    pub fn text_capitalization(mut self, mode: CupertinoTextCapitalization) -> Self {
        self.field = self.field.text_capitalization(mode);
        self
    }

    /// Selects the whole value on focus gain in the wrapped field
    /// (WP-14/F7 forwarding).
    #[must_use]
    pub const fn select_all_on_focus(mut self, select: bool) -> Self {
        // `field` is moved through the builder below; const-ness is
        // kept by writing the state directly.
        self.field.state.select_all_on_focus = select;
        self
    }

    /// Replaces the wrapped text-field builder wholesale — the
    /// forwarding path for every `CupertinoTextField` setter not
    /// mirrored above (re-audit C-43).
    #[must_use]
    pub fn text_field(mut self, field: CupertinoTextField) -> Self {
        self.field = field;
        self
    }

    /// Returns the wrapped text field builder.
    #[must_use]
    pub const fn field(&self) -> &CupertinoTextField {
        &self.field
    }

    /// Runs the configured validator against the current field value.
    ///
    /// Returns the inline error message (or `None` when valid). The spawned row
    /// stores the same message in its [`CupertinoTextFormFieldRowState`], which
    /// the sync system paints as inline red text.
    #[must_use]
    pub fn validate(&self) -> Option<String> {
        match (&self.validator, self.validator_id) {
            (Some(validator), _) => validator.validate(&self.field.state().value),
            (None, Some(id)) => id.validate(&self.field.state().value),
            (None, None) => None,
        }
    }

    /// Spawns the row under `parent` and returns the row root entity.
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        // WP-11/C46: the row *is* a `CupertinoFormRow` (Flutter
        // builds `CupertinoTextFormFieldRow` as a form row whose
        // child is the borderless field,
        // `cupertino/text_form_field_row.dart:190-247`): the label
        // becomes its prefix, the field its end-aligned child, and
        // the row's own padding/direction/min-height rules apply —
        // the former invented 44 dp head row is gone.
        let initial_value = self.field.state().value.clone();
        let placeholder = self.field.state().placeholder.clone();
        // The row label is the field's accessibility label (the inner
        // field falls back to its placeholder when the row label is
        // empty, and to an explicit builder label otherwise set).
        let mut field_builder = self.field.clone().flex(true);
        if !self.label.is_empty() {
            field_builder = field_builder.accessibility_label(self.label.clone());
        }
        let mut spawned_field: Option<Entity> = None;
        let mut form_row = CupertinoFormRow::new(String::new());
        if !self.label.is_empty() {
            form_row = form_row.prefix(self.label.clone());
        }
        let row = form_row.spawn_with_child_slot(commands, parent, theme, |commands, slot| {
            let field = field_builder.spawn(commands, slot, theme);
            spawned_field = Some(field);
            field
        });
        if let Some(field) = spawned_field {
            commands
                .entity(field)
                .insert(CupertinoTextFormFieldLink { row });
        }
        let order = next_form_field_order();
        commands.entity(row).insert((
            CupertinoTextFormFieldRowState {
                label: self.label.clone(),
                validator: self.validator.clone(),
                validator_id: self.validator_id,
                autovalidate_mode: self.autovalidate_mode,
                last_value: initial_value.clone(),
                ..CupertinoTextFormFieldRowState::default()
            },
            // `with_value` seeds `initial_value` too, so a host
            // reset restores the authored initial value (which the
            // bidirectional sync then pushes into the field).
            FormFieldState::new(self.label.clone(), placeholder).with_value(initial_value),
            // Editing is owned by the child field; the marker keeps
            // native adoption from attaching a second editor here.
            FormFieldNativeTextInputDelegated,
            order,
        ));

        // The error line is the form row's own error slot
        // (WP-11/C46): styled by the form-row error path (theme
        // text size at w500 in destructive red, no fixed 13 pt —
        // `cupertino/form_row.dart:137-148`), inside the row's
        // padding. Explicit zero letter spacing: Flutter's const
        // error style sets no tracking.
        let error_font_size = theme.scaled_font_size(theme.text_theme.text.font_size);
        let mut error_style = theme.text_theme.text.clone();
        error_style.font_weight = FORM_ROW_ERROR_FONT_WEIGHT;
        error_style.letter_spacing = 0.0;
        let error = spawn_text_node(
            commands,
            row,
            String::new(),
            &error_style,
            error_font_size,
            Node {
                display: Display::None,
                ..Node::default()
            },
        );
        commands.entity(error).insert((
            CupertinoTextFormFieldErrorText { owner: row },
            CupertinoFormRowText {
                role: CupertinoFormRowTextRole::Error,
            },
            CupertinoTextColor(CupertinoColors::DESTRUCTIVE_RED),
            TextColor(theme.resolved_color(&CupertinoColors::DESTRUCTIVE_RED)),
            TextFont {
                font_size: FontSize::Px(error_font_size),
                weight: FontWeight(FORM_ROW_ERROR_FONT_WEIGHT),
                ..TextFont::default()
            },
        ));

        row
    }
}

/// Mirrors values between fields and form rows, validates, and paints errors.
///
/// Bidirectionally syncs each field value with its row's [`FormFieldState`],
/// validates per the row's [`AutovalidateMode`] and paints the inline error
/// text (WP-11, C59).
///
/// `last_value` is the last agreed value: a field-side divergence (user edit
/// or programmatic field write) flows into the form state through
/// `didChange`; a form-side divergence (host `set_value`/`reset_to_initial`)
/// flows back into the field state instead of being overwritten next frame.
///
/// When any validation error changes in one sync pass, the announcement is
/// the first non-empty error across all rows in stable form/spawn order (not
/// merely the lowest field entity index among this pass's changed rows), on
/// that field's entity.
///
/// It is gated by the field's effective `MediaQuery.supports_announce` and
/// delivered through the shared platform delay policy (WP-26-3/TXT-09 +
/// WP-28-1/TXT-09 + WP-29-1/TXT-09 rest; Flutter's `validate()`
/// announcement, `form.dart:395-431`).
///
/// The error is mirrored into the field state so its node publishes
/// `invalid` at runtime.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system signature: the optional media/platform/pending resources preserve the standalone host contract"
)]
pub fn sync_text_form_fields_system(
    mut commands: Commands,
    media: Option<Res<MediaQueryData>>,
    media_components: Query<&MediaQueryDataComponent>,
    parents: Query<&ChildOf>,
    platform: Option<Res<AnnouncementPlatform>>,
    mut pending_announcements: Option<ResMut<PendingAnnouncements>>,
    mut rows: Query<(
        Entity,
        &mut CupertinoTextFormFieldRowState,
        &mut FormFieldState,
        Option<&CupertinoTextFormFieldOrder>,
    )>,
    mut fields: Query<(
        Entity,
        &CupertinoTextFormFieldLink,
        &mut CupertinoTextFieldState,
    )>,
    mut error_texts: Query<(&CupertinoTextFormFieldErrorText, &mut Text, &mut Node)>,
) {
    // Field lookup per pass: index the fields by their row once
    // instead of scanning every field for every row. First match
    // wins, exactly like the former linear find.
    let mut field_by_row: std::collections::HashMap<Entity, Entity> =
        std::collections::HashMap::with_capacity(fields.iter().len());
    for (field_entity, link, _state) in &fields {
        field_by_row.entry(link.row).or_insert(field_entity);
    }
    let mut error_changed = false;
    let mut current_errors: Vec<(u64, Entity, String)> = Vec::new();

    for (row_entity, mut row, mut form, order) in &mut rows {
        let Some(&field_entity) = field_by_row.get(&row_entity) else {
            continue;
        };
        let Ok((_, _, mut field)) = fields.get_mut(field_entity) else {
            continue;
        };

        if field.value != row.last_value {
            row.last_value.clone_from(&field.value);
            form.did_change(field.value.clone());
        } else if form.value != row.last_value {
            row.last_value.clone_from(&form.value);
            field.set_value(form.value.clone());
        }
        let agreed_value = row.last_value.clone();

        let focused = field.focused;
        let unfocused_now = row.was_focused && !focused;
        row.was_focused = focused;
        let unfocus_mode = row.autovalidate_mode == AutovalidateMode::OnUnfocus;
        if unfocus_mode && unfocused_now {
            form.touched = true;
        }
        let should_validate = row.validate_requested
            || row
                .autovalidate_mode
                .should_validate(form.touched, row.error.is_some())
            || (unfocus_mode && unfocused_now);
        // WP-26-3/TXT-09: remember the pre-pass error so a newly
        // appearing/changed validation error can be announced once
        // (Flutter's `validate()` announces the first error
        // assertively, `form.dart:405-431`).
        let previous_error = row.error.clone();
        if should_validate {
            row.validate_value(&agreed_value);
        }
        if form.error != row.error {
            form.error.clone_from(&row.error);
        }
        // WP-26-3/TXT-09: the field state carries the error so the
        // accessibility sync publishes `invalid` at runtime instead
        // of only from the spawn snapshot.
        if field.error != row.error {
            field.error.clone_from(&row.error);
        }
        if previous_error != row.error
            && row
                .error
                .as_deref()
                .is_some_and(|message| !message.is_empty())
        {
            error_changed = true;
        }
        if let Some(message) = row.error.as_deref().filter(|message| !message.is_empty()) {
            let order =
                order.map_or_else(|| u64::from(field_entity.index().index()), |order| order.0);
            current_errors.push((order, field_entity, message.to_owned()));
        }

        for (marker, mut text, mut node) in &mut error_texts {
            if marker.owner != row_entity {
                continue;
            }
            // Compare without cloning the error string: the owned copy
            // is only materialised when the painted text actually differs.
            let (content, display) = row
                .error
                .as_deref()
                .map_or(("", Display::None), |error| (error, Display::Flex));
            if text.0 != content {
                content.clone_into(&mut text.0);
            }
            if node.display != display {
                node.display = display;
            }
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

/// Marks a form row field for one-shot validation on submit and
/// emits the row's saved event (Flutter's `onSaved`, WP-11/C59).
pub(super) fn on_text_submitted_validate(
    submitted: On<CupertinoSubmitted>,
    links: Query<&CupertinoTextFormFieldLink>,
    fields: Query<&CupertinoTextFieldState>,
    mut rows: Query<&mut CupertinoTextFormFieldRowState>,
    mut commands: Commands,
) {
    let Ok(link) = links.get(submitted.entity) else {
        return;
    };
    if let Ok(mut row) = rows.get_mut(link.row) {
        row.validate_requested = true;
    }
    let value = fields
        .get(submitted.entity)
        .map_or_else(|_| String::new(), |state| state.value.clone());
    commands.trigger(CupertinoTextFormFieldSaved {
        entity: link.row,
        value,
    });
}
