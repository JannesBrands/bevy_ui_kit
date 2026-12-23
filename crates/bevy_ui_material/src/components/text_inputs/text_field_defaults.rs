//! Interaction-default and decoration-slot builders of
//! [`Md3TextField`] (md-inputs WP-28-1/MAT-25/MAT-24), split out
//! of `text_field/mod.rs` for the file-size limit.
//!
//! These methods store Flutter's text-field interaction defaults
//! on the builder state: submit/tap-outside unfocus and
//! `selectAllOnFocus` (MAT-25), plus the `decoration: null` flag,
//! the counter-text override, and the pre-spawned prefix/suffix
//! entity slots (MAT-24).

use bevy::ecs::entity::Entity;

use super::text_field::Md3TextField;

impl Md3TextField {
    /// Sets a pre-spawned prefix widget entity (md-inputs
    /// WP-28-1/MAT-24; Flutter `InputDecoration.prefix`,
    /// `input_decorator.dart:634-637`).
    ///
    /// At spawn the entity is reparented into the content row ahead of
    /// the value (the `search_bar` leading/trailing slot pattern) and
    /// marked [`super::markers::Md3TextFieldPrefixText`] so the affix
    /// sync recolours and hides it with the other affixes. It wins over
    /// the prefix string/icon when both are set.
    ///
    /// The host owns the entity's content and size; its laid-out width
    /// is applied to the caret/selection/handle prefix metric like the
    /// string affix (md-inputs WP-30-1/MAT-24).
    #[must_use]
    pub const fn prefix_entity(mut self, entity: Entity) -> Self {
        self.prefix_entity = Some(entity);
        self
    }

    /// Sets a pre-spawned suffix widget entity (md-inputs
    /// WP-28-1/MAT-24; Flutter `InputDecoration.suffix`).
    ///
    /// It is reparented behind the value at spawn, marked
    /// [`super::markers::Md3TextFieldSuffixText`], and wins over the
    /// suffix string/icon when both are set. See
    /// [`Self::prefix_entity`].
    #[must_use]
    pub const fn suffix_entity(mut self, entity: Entity) -> Self {
        self.suffix_entity = Some(entity);
        self
    }

    /// Enables or disables the whole decoration (md-inputs
    /// WP-28-1/29-1/MAT-24; Flutter `decoration: null`,
    /// `text_field.dart:421-428`).
    ///
    /// `false` spawns the bare editable (no border/fill/padding/radius/
    /// width/height reserve, label, placeholder, affixes, supporting
    /// text, counter, hover layer, or notch) and hides those children
    /// and shell reserves when toggled on the live state. Default
    /// `true`.
    ///
    /// Decoration children are spawn-shaped (md-inputs WP-30-1/MAT-24):
    /// flipping the field's state flag from `false` to `true` at runtime
    /// restores the shell reserves/fill/border and their token bindings,
    /// but never creates decoration children that were omitted at spawn.
    ///
    /// Spawn with the decoration enabled when runtime off/on restoration
    /// of the children is required.
    #[must_use]
    pub const fn decoration_enabled(mut self, enabled: bool) -> Self {
        self.state.decoration_enabled = enabled;
        self
    }

    /// Overrides the generated character counter with host text
    /// (md-inputs WP-28-1/MAT-24; Flutter
    /// `InputDecoration.counterText`).
    ///
    /// The override paints and is announced verbatim, including an
    /// empty string.
    #[must_use]
    pub fn counter_text(mut self, text: impl Into<String>) -> Self {
        self.state.counter_text_override = Some(text.into());
        self
    }

    /// Whether a submitting `Enter` unfocuses the field
    /// (md-inputs WP-28-1/MAT-25; Flutter `_finalizeEditing`
    /// default, `editable_text.dart:3994-4010`). Default `true`;
    /// `Next`/`Previous` actions traverse regardless.
    #[must_use]
    pub const fn unfocus_on_submit(mut self, unfocus: bool) -> Self {
        self.state.unfocus_on_submit = unfocus;
        self
    }

    /// Whether an outside press unfocuses the field (md-inputs
    /// WP-28-1/29-1/MAT-25; Flutter `EditableTextTapOutsideIntent`
    /// default, `editable_text.dart:6958-6989`).
    ///
    /// Desktop and mouse/stylus presses unfocus; touch on mobile keeps
    /// focus while the `Md3TextFieldTapOutside` notification still
    /// fires. Default `true`.
    #[must_use]
    pub const fn unfocus_on_tap_outside(mut self, unfocus: bool) -> Self {
        self.state.unfocus_on_tap_outside = unfocus;
        self
    }

    /// Whether gaining focus selects the whole value (md-inputs
    /// WP-28-1/MAT-25; Flutter `selectAllOnFocus`,
    /// `editable_text.dart:1859-1867`).
    ///
    /// On desktop/web the default is `true`, for single-line fields
    /// with selection enabled only.
    #[must_use]
    pub const fn select_all_on_focus(mut self, select: bool) -> Self {
        self.state.select_all_on_focus = select;
        self
    }
}
