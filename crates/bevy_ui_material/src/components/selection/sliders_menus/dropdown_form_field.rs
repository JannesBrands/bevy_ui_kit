//! Dropdown form fields (md-inputs WP-26-9/MAT-18): validator and
//! autovalidate wrappers over [`Md3DropdownMenu`] and
//! [`Md3DropdownButton`], mirroring Flutter's
//! `DropdownMenuFormField` (`dropdown_menu_form_field.dart:31`) and
//! `DropdownButtonFormField` (`dropdown.dart:1792`).
//!
//! The pattern copies `text_inputs/form_field.rs`
//! (`Md3TextFormField`): a thin builder plus a `Changed`-gated sync
//! system.
//!
//! The validator receives the selected entry's committed *value*
//! (empty string when nothing is selected — Flutter passes `null`),
//! `force_error_text` always wins, and a newly appearing error is
//! announced assertively.
//!
//! For the menu the error lands on the inner text field's decoration
//! state (border/label, exactly like the builder's own `error_text`
//! spawn path); for the button it lands on the trigger's underline
//! colour and accessibility error hint.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::ui::BorderColor;
use bevy_ui_foundation::{
    AnnouncementPlatform, AutovalidateMode, MediaQueryData, MediaQueryDataComponent,
    PendingAnnouncements, deliver_form_announcement, supports_announce_for,
};

use super::dropdown::{
    Md3DropdownMenu, Md3DropdownMenuState, Md3DropdownSupportingLine, SUPPORTING_LINE_HEIGHT_DP,
    SUPPORTING_TOP_GAP_DP,
};
use super::dropdown_button::{Md3DropdownButton, Md3DropdownButtonState};
use super::dropdown_controller::Md3DropdownCloseBehavior;
use super::menu_state::Md3MenuItem;
use crate::components::text_inputs::Md3TextFieldState;
use crate::core::a11y::Md3A11yMeta;
use crate::core::form_order::{Md3FormFieldOrder, next_form_field_order};
use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::SemanticToken;
use crate::foundations::state_layer::{DISABLED_CONTENT_OPACITY, disabled_color};
use crate::foundations::theme::{Md3Theme, ThemeBorderColor, ThemeTextColor};
use bevy::picking::Pickable;
use bevy::prelude::{Text, TextColor};
use bevy::text::TextFont;
use bevy::ui::{Node, UiRect, Val};

/// Resolves the next error text/decoration flag for `value` under
/// `focused`, mirroring `sync_text_form_field_system`: forced text
/// wins in every mode; otherwise the autovalidate mode decides.
/// `None` means "do not validate this pass".
#[allow(
    clippy::too_many_arguments,
    reason = "sync bookkeeping mirrors the text form field pass (validator/mode/force plus touched/last/focus history)"
)]
fn resolve_dropdown_form_error(
    validator: Option<fn(&str) -> Option<String>>,
    autovalidate: AutovalidateMode,
    force_error_text: Option<&str>,
    touched: &mut bool,
    last_value: &mut String,
    was_focused: &mut bool,
    current_error: &str,
    value: &str,
    focused: bool,
) -> Option<(String, bool)> {
    if *last_value != value {
        *touched = true;
        value.clone_into(last_value);
    }
    let unfocused_now = *was_focused && !focused;
    *was_focused = focused;
    if let Some(forced) = force_error_text {
        return Some((forced.to_owned(), forced.is_empty()));
    }
    let should_validate = match autovalidate {
        AutovalidateMode::Always => true,
        AutovalidateMode::OnUserInteraction => *touched,
        AutovalidateMode::OnUnfocus => unfocused_now,
        AutovalidateMode::OnUserInteractionIfError => *touched && !current_error.is_empty(),
        _ => false,
    };
    if !should_validate {
        return None;
    }
    let message = validator.and_then(|validate| validate(value));
    Some((message.unwrap_or_default(), false))
}

/// Validation state attached by [`Md3DropdownMenuFormField::spawn`].
#[derive(Component, Debug, Clone)]
pub struct Md3DropdownMenuFormFieldState {
    /// Validation function over the selected entry value; `Some`
    /// message means invalid.
    pub validator: Option<fn(&str) -> Option<String>>,
    /// When validation runs automatically.
    pub autovalidate: AutovalidateMode,
    /// Error text forced over the validator result, if set.
    pub force_error_text: Option<String>,
    /// Whether the selection changed since spawn (user interaction).
    pub touched: bool,
    /// Currently displayed error text (empty when valid).
    pub error_text: String,
    /// Last validated value, for touched detection.
    last_value: String,
    /// Focus flag on the previous sync pass (for `OnUnfocus`).
    was_focused: bool,
}

/// Builder for a validated dropdown menu (Flutter
/// `DropdownMenuFormField`, `dropdown_menu_form_field.dart:31`).
#[derive(Debug, Clone)]
pub struct Md3DropdownMenuFormField {
    menu: Md3DropdownMenu,
    validator: Option<fn(&str) -> Option<String>>,
    autovalidate: AutovalidateMode,
    force_error_text: Option<String>,
}

impl Md3DropdownMenuFormField {
    /// Creates a form field whose dropdown trigger floating label
    /// is `label`.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            menu: Md3DropdownMenu::new(label),
            validator: None,
            autovalidate: AutovalidateMode::Disabled,
            force_error_text: None,
        }
    }

    /// Wraps a fully configured dropdown-menu builder.
    #[must_use]
    pub fn dropdown(mut self, menu: Md3DropdownMenu) -> Self {
        self.menu = menu;
        self
    }

    /// Adds one entry to the wrapped dropdown.
    #[must_use]
    pub fn item(mut self, item: Md3MenuItem) -> Self {
        self.menu = self.menu.item(item);
        self
    }

    /// Adds several entries to the wrapped dropdown.
    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = Md3MenuItem>) -> Self {
        self.menu = self.menu.items(items);
        self
    }

    /// Preselects an entry by index.
    #[must_use]
    pub fn selected_index(mut self, index: usize) -> Self {
        self.menu = self.menu.selected_index(index);
        self
    }

    /// Preselects the entry with the given committed value.
    #[must_use]
    pub fn initial_selection_value(mut self, value: impl Into<String>) -> Self {
        self.menu = self.menu.initial_selection_value(value);
        self
    }

    /// Sets the hint shown while no entry is selected.
    #[must_use]
    pub fn hint_text(mut self, hint: impl Into<String>) -> Self {
        self.menu = self.menu.hint_text(hint);
        self
    }

    /// Sets the helper line rendered below the trigger.
    #[must_use]
    pub fn helper_text(mut self, helper: impl Into<String>) -> Self {
        self.menu = self.menu.helper_text(helper);
        self
    }

    /// Disables the wrapped dropdown.
    #[must_use]
    pub fn disabled(mut self) -> Self {
        self.menu = self.menu.disabled();
        self
    }

    /// Sets the trigger width in logical pixels.
    #[must_use]
    pub fn width(mut self, width_dp: f32) -> Self {
        self.menu = self.menu.width(width_dp);
        self
    }

    /// Enables menu filtering as the user types.
    #[must_use]
    pub fn enable_filter(mut self, enable: bool) -> Self {
        self.menu = self.menu.enable_filter(enable);
        self
    }

    /// Enables search highlighting as the user types (default on).
    #[must_use]
    pub fn enable_search(mut self, enable: bool) -> Self {
        self.menu = self.menu.enable_search(enable);
        self
    }

    /// Makes the wrapped field select-only.
    #[must_use]
    pub fn select_only(mut self, select_only: bool) -> Self {
        self.menu = self.menu.select_only(select_only);
        self
    }

    /// Sets what a selection does to open menus.
    #[must_use]
    pub fn close_behavior(mut self, behavior: Md3DropdownCloseBehavior) -> Self {
        self.menu = self.menu.close_behavior(behavior);
        self
    }

    /// Sets the validator: `Some(message)` means invalid. Receives
    /// the selected entry value (empty when nothing is selected).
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

    /// Spawns the wrapped dropdown and attaches the form state.
    #[must_use]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        // B9: a forced error is passed into the wrapped menu at
        // spawn so its supporting line and inner-field error
        // decoration paint from frame one; the sync below keeps it
        // winning over the validator afterwards.
        let menu = match &self.force_error_text {
            Some(forced) => self.menu.error_text(forced.clone()),
            None => self.menu,
        };
        let root = menu.spawn(commands, parent, theme);
        let order = next_form_field_order();
        commands.entity(root).insert(order);
        let validator = self.validator;
        let autovalidate = self.autovalidate;
        let force_error_text = self.force_error_text;
        commands.queue(move |world: &mut bevy::ecs::world::World| {
            let last_value = world
                .get::<Md3DropdownMenuState>(root)
                .and_then(Md3DropdownMenuState::selected_value)
                .unwrap_or_default();
            let was_focused = world
                .get::<Md3DropdownMenuState>(root)
                .and_then(|state| world.get::<Md3TextFieldState>(state.field))
                .is_some_and(|field| field.focused);
            world
                .entity_mut(root)
                .insert(Md3DropdownMenuFormFieldState {
                    validator,
                    autovalidate,
                    force_error_text,
                    touched: false,
                    error_text: String::new(),
                    last_value,
                    was_focused,
                });
        });
        root
    }
}

/// Validation state attached by [`Md3DropdownButtonFormField::spawn`].
#[derive(Component, Debug, Clone)]
pub struct Md3DropdownButtonFormFieldState {
    /// Validation function over the selected entry value; `Some`
    /// message means invalid.
    pub validator: Option<fn(&str) -> Option<String>>,
    /// When validation runs automatically.
    pub autovalidate: AutovalidateMode,
    /// Error text forced over the validator result, if set.
    pub force_error_text: Option<String>,
    /// Whether the selection changed since spawn (user interaction).
    pub touched: bool,
    /// Currently displayed error text (empty when valid).
    pub error_text: String,
    /// Last validated value, for touched detection.
    last_value: String,
    /// Focus flag on the previous sync pass (for `OnUnfocus`).
    was_focused: bool,
}

/// Builder for a validated dropdown button (Flutter
/// `DropdownButtonFormField`, `dropdown.dart:1792`).
#[derive(Debug, Clone)]
pub struct Md3DropdownButtonFormField {
    button: Md3DropdownButton,
    validator: Option<fn(&str) -> Option<String>>,
    autovalidate: AutovalidateMode,
    force_error_text: Option<String>,
}

impl Md3DropdownButtonFormField {
    /// Creates an empty form field.
    #[must_use]
    pub fn new() -> Self {
        Self {
            button: Md3DropdownButton::new(),
            validator: None,
            autovalidate: AutovalidateMode::Disabled,
            force_error_text: None,
        }
    }

    /// Wraps a fully configured dropdown-button builder.
    #[must_use]
    pub fn button(mut self, button: Md3DropdownButton) -> Self {
        self.button = button;
        self
    }

    /// Sets the entries (labels in menu order).
    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.button = self.button.items(items);
        self
    }

    /// Adds one entry whose value is its label.
    #[must_use]
    pub fn item(mut self, label: impl Into<String>) -> Self {
        self.button = self.button.item(label);
        self
    }

    /// Adds one entry with a value distinct from its label.
    #[must_use]
    pub fn item_with_value(mut self, label: impl Into<String>, value: impl Into<String>) -> Self {
        self.button = self.button.item_with_value(label, value);
        self
    }

    /// Replaces the entries with `(label, value)` pairs.
    #[must_use]
    pub fn items_with_values(
        mut self,
        items: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
    ) -> Self {
        self.button = self.button.items_with_values(items);
        self
    }

    /// Preselects an entry by index.
    #[must_use]
    pub fn selected_index(mut self, index: usize) -> Self {
        self.button = self.button.selected_index(index);
        self
    }

    /// Sets the hint shown while nothing is selected.
    #[must_use]
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.button = self.button.hint(hint);
        self
    }

    /// Disables the trigger.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.button = self.button.disabled(disabled);
        self
    }

    /// Shrinks the trigger and menu rows to the dense height.
    #[must_use]
    pub fn is_dense(mut self, dense: bool) -> Self {
        self.button = self.button.is_dense(dense);
        self
    }

    /// Sets the validator: `Some(message)` means invalid. Receives
    /// the selected entry value (empty when nothing is selected).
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

    /// Spawns the wrapped dropdown button and attaches the form state.
    #[must_use]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        let root = self.button.spawn(commands, parent, theme);
        let order = next_form_field_order();
        commands.entity(root).insert(order);
        let validator = self.validator;
        let autovalidate = self.autovalidate;
        let force_error_text = self.force_error_text;
        commands.queue(move |world: &mut bevy::ecs::world::World| {
            let last_value = world
                .get::<Md3DropdownButtonState>(root)
                .and_then(|state| {
                    state
                        .selected_index
                        .and_then(|index| state.value_of(index).map(ToOwned::to_owned))
                })
                .unwrap_or_default();
            let was_focused = world
                .get::<Md3DropdownButtonState>(root)
                .is_some_and(|state| {
                    world
                        .get::<Md3InteractionState>(state.trigger)
                        .is_some_and(|interaction| interaction.focused)
                })
                || world
                    .get::<Md3InteractionState>(root)
                    .is_some_and(|interaction| interaction.focused);
            world
                .entity_mut(root)
                .insert(Md3DropdownButtonFormFieldState {
                    validator,
                    autovalidate,
                    force_error_text,
                    touched: false,
                    error_text: String::new(),
                    last_value,
                    was_focused,
                });
        });
        root
    }
}

impl Default for Md3DropdownButtonFormField {
    /// Creates an empty form field (see [`Self::new`]).
    fn default() -> Self {
        Self::new()
    }
}

/// Re-validates dropdown menus (WP-26-9/MAT-18), mirroring the error
/// onto the inner field decoration. Announcements go through the shared
/// TXT-09 path: `supports_announce_for`, one-second iOS delay, and
/// only the first non-empty error across all dropdown menu form fields
/// in stable form/spawn order (found-text-input WP-29-1/TXT-09 rest;
/// Flutter `form.dart:395-431`).
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system signature: the optional media/platform/pending resources preserve the standalone host contract"
)]
#[allow(clippy::too_many_lines)]
pub(crate) fn sync_dropdown_menu_form_field_system(
    mut commands: Commands,
    theme: Option<Res<Md3Theme>>,
    media: Option<Res<MediaQueryData>>,
    media_components: Query<&MediaQueryDataComponent>,
    parents: Query<&ChildOf>,
    platform: Option<Res<AnnouncementPlatform>>,
    mut pending_announcements: Option<ResMut<PendingAnnouncements>>,
    mut dropdowns: Query<(
        Entity,
        &Md3DropdownMenuState,
        &mut Md3DropdownMenuFormFieldState,
        Option<&Md3FormFieldOrder>,
    )>,
    mut fields: Query<&mut Md3TextFieldState>,
    mut lines: Query<(
        Entity,
        &Md3DropdownSupportingLine,
        &mut Text,
        &mut TextColor,
        Option<&mut ThemeTextColor>,
    )>,
) {
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    // A disabled supporting line paints the solved tint directly
    // (no theme binding); re-solve it when the scheme changes, even
    // when no validator resolution runs this frame.
    if theme
        .as_ref()
        .is_some_and(bevy::ecs::change_detection::DetectChanges::is_changed)
        && let Some(scheme) = &scheme
    {
        let expected = disabled_color(scheme, DISABLED_CONTENT_OPACITY);
        for (_, _, _, mut color, binding) in &mut lines {
            if binding.is_none() && color.0 != expected {
                color.0 = expected;
            }
        }
    }
    let mut error_changed = false;
    let mut current_errors: Vec<(u64, Entity, String)> = Vec::new();
    for (root, dropdown, mut form, order) in &mut dropdowns {
        let value = dropdown.selected_value().unwrap_or_default();
        let field_entity = dropdown.field;
        let focused = fields.get(field_entity).is_ok_and(|field| field.focused);
        let forced = form.force_error_text.clone();
        let current_error = form.error_text.clone();
        let form_state: &mut Md3DropdownMenuFormFieldState = &mut form;
        let resolved = resolve_dropdown_form_error(
            form_state.validator,
            form_state.autovalidate,
            forced.as_deref(),
            &mut form_state.touched,
            &mut form_state.last_value,
            &mut form_state.was_focused,
            &current_error,
            &value,
            focused,
        );
        if let Some((next_text, next_decoration)) = resolved {
            let changed = form.error_text != next_text;
            form.error_text.clone_from(&next_text);
            if let Ok(mut field_state) = fields.get_mut(field_entity) {
                if field_state.error_text != next_text {
                    field_state.error_text.clone_from(&next_text);
                }
                if field_state.error_decoration != next_decoration {
                    field_state.error_decoration = next_decoration;
                }
            }
            // B9: mirror the outcome into the supporting line below
            // the trigger (the error replaces the helper; the
            // helper returns once valid), spawning the line on
            // demand when the menu was built without one.
            let desired_line = if next_text.is_empty() {
                dropdown.helper_text.clone()
            } else {
                next_text.clone()
            };
            let line_disabled = dropdown.disabled;
            let mut line_found = false;
            for (line_entity, line, mut text, mut color, mut theme_color) in &mut lines {
                if line.dropdown != root {
                    continue;
                }
                line_found = true;
                if text.0 != desired_line {
                    text.0.clone_from(&desired_line);
                }
                if line_disabled {
                    if let Some(scheme) = &scheme {
                        let expected = disabled_color(scheme, DISABLED_CONTENT_OPACITY);
                        if color.0 != expected {
                            color.0 = expected;
                        }
                    }
                    if theme_color.is_some() {
                        commands.entity(line_entity).remove::<ThemeTextColor>();
                    }
                } else {
                    let token = if next_text.is_empty() {
                        SemanticToken::OnSurfaceVariant
                    } else {
                        SemanticToken::Error
                    };
                    if let Some(scheme) = &scheme {
                        let expected = scheme.color(token);
                        if color.0 != expected {
                            color.0 = expected;
                        }
                    }
                    match theme_color.as_deref_mut() {
                        Some(binding) if binding.0 != token => binding.0 = token,
                        Some(_) => {}
                        None => {
                            commands
                                .entity(line_entity)
                                .insert(ThemeTextColor::new(token));
                        }
                    }
                }
                break;
            }
            if !line_found && !next_text.is_empty() {
                let scale = theme.as_deref().map_or(1.0, Md3Theme::effective_text_scale);
                let font_size = theme.as_deref().map_or(12.0, |theme| theme.scaled_sp(12.0));
                let color = if line_disabled {
                    scheme.map_or(bevy::color::Color::NONE, |scheme| {
                        disabled_color(&scheme, DISABLED_CONTENT_OPACITY)
                    })
                } else {
                    scheme.map_or(bevy::color::Color::NONE, |scheme| {
                        scheme.color(SemanticToken::Error)
                    })
                };
                let mut spawned_line = commands.spawn((
                    Md3DropdownSupportingLine { dropdown: root },
                    ChildOf(root),
                    Text::new(next_text.clone()),
                    TextFont {
                        font_size: bevy::text::FontSize::Px(font_size),
                        ..TextFont::default()
                    },
                    TextColor(color),
                    Node {
                        height: Val::Px(SUPPORTING_LINE_HEIGHT_DP * scale),
                        margin: UiRect {
                            left: Val::Px(16.0 * scale),
                            right: Val::Px(16.0 * scale),
                            top: Val::Px(SUPPORTING_TOP_GAP_DP * scale),
                            bottom: Val::Px(0.0),
                        },
                        ..Node::default()
                    },
                    Pickable::IGNORE,
                ));
                if !line_disabled {
                    spawned_line.insert(ThemeTextColor::new(SemanticToken::Error));
                }
            }
            if changed && !next_text.is_empty() {
                error_changed = true;
            }
        }
        if !form.error_text.is_empty() && fields.get(field_entity).is_ok() {
            let order = order.map_or_else(|| u64::from(root.index().index()), |order| order.0);
            current_errors.push((order, field_entity, form.error_text.clone()));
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

/// Re-validates dropdown buttons (WP-26-9/MAT-18), mirroring the error
/// onto the trigger underline and accessibility error hint. Shares the
/// TXT-09 announcement gate/delay/first-error-selection path with the
/// menu form field (found-text-input WP-29-1/TXT-09 rest).
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive form pass: resolve, paint underline/hint, restore on clear"
)]
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system signature: the optional media/platform/pending resources preserve the standalone host contract"
)]
pub(crate) fn sync_dropdown_button_form_field_system(
    mut commands: Commands,
    theme: Option<Res<Md3Theme>>,
    media: Option<Res<MediaQueryData>>,
    media_components: Query<&MediaQueryDataComponent>,
    parents: Query<&ChildOf>,
    platform: Option<Res<AnnouncementPlatform>>,
    mut pending_announcements: Option<ResMut<PendingAnnouncements>>,
    mut buttons: Query<(
        Entity,
        &mut Md3DropdownButtonState,
        &mut Md3DropdownButtonFormFieldState,
        Option<&Md3FormFieldOrder>,
    )>,
    interactions: Query<&Md3InteractionState>,
    token_borders: Query<(), With<ThemeBorderColor>>,
    mut metas: Query<&mut Md3A11yMeta>,
    mut borders: Query<&mut BorderColor>,
) {
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    let mut error_changed = false;
    let mut current_errors: Vec<(u64, Entity, String)> = Vec::new();
    for (root, button, mut form, order) in &mut buttons {
        let value = button
            .selected_index
            .and_then(|index| button.value_of(index).map(ToOwned::to_owned))
            .unwrap_or_default();
        let focused = interactions
            .get(button.trigger)
            .is_ok_and(|interaction| interaction.focused)
            || interactions
                .get(root)
                .is_ok_and(|interaction| interaction.focused);
        let forced = form.force_error_text.clone();
        let current_error = form.error_text.clone();
        let form_state: &mut Md3DropdownButtonFormFieldState = &mut form;
        let resolved = resolve_dropdown_form_error(
            form_state.validator,
            form_state.autovalidate,
            forced.as_deref(),
            &mut form_state.touched,
            &mut form_state.last_value,
            &mut form_state.was_focused,
            &current_error,
            &value,
            focused,
        );
        if let Some((next_text, _decoration)) = resolved {
            let changed = form.error_text != next_text;
            let was_error = !form.error_text.is_empty();
            form.error_text.clone_from(&next_text);
            let trigger = button.trigger;
            let disabled = button.disabled;
            let underline_color = button.underline_color;
            if next_text.is_empty() {
                if let Ok(mut meta) = metas.get_mut(trigger)
                    && meta.error_hint.is_some()
                {
                    meta.error_hint = None;
                }
                if was_error {
                    if !disabled && underline_color.is_none() {
                        commands
                            .entity(trigger)
                            .insert(ThemeBorderColor::new(SemanticToken::OutlineVariant));
                        if let (Some(scheme), Ok(mut border)) =
                            (scheme.as_ref(), borders.get_mut(trigger))
                        {
                            *border = BorderColor::all(scheme.color(SemanticToken::OutlineVariant));
                        }
                    } else if let Ok(mut border) = borders.get_mut(trigger) {
                        let fallback = underline_color.unwrap_or_else(|| {
                            scheme.as_ref().map_or(bevy::color::Color::NONE, |scheme| {
                                scheme.color(SemanticToken::OutlineVariant)
                            })
                        });
                        if border.top != fallback {
                            *border = BorderColor::all(fallback);
                        }
                    }
                }
            } else {
                if let Ok(mut meta) = metas.get_mut(trigger)
                    && meta.error_hint.as_deref() != Some(next_text.as_str())
                {
                    meta.error_hint = Some(next_text);
                }
                if let (Some(scheme), Ok(mut border)) = (scheme.as_ref(), borders.get_mut(trigger))
                {
                    let error_color = scheme.color(SemanticToken::Error);
                    if border.top != error_color {
                        *border = BorderColor::all(error_color);
                    }
                }
                if token_borders.contains(trigger) {
                    commands.entity(trigger).remove::<ThemeBorderColor>();
                }
                if changed {
                    error_changed = true;
                }
            }
        }
        if !form.error_text.is_empty() {
            let order = order.map_or_else(|| u64::from(root.index().index()), |order| order.0);
            current_errors.push((order, button.trigger, form.error_text.clone()));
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

#[allow(
    clippy::expect_used,
    reason = "inline tests assert on the fixture entities they spawned"
)]
#[cfg(test)]
mod tests {
    use super::*;
    use bevy::app::App;
    use bevy::prelude::{MinimalPlugins, Node, Update};

    fn reject_bad(value: &str) -> Option<String> {
        (value == "bad").then(|| "bad value".to_owned())
    }

    #[test]
    fn dropdown_button_form_field_validates_on_trigger_unfocus() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_systems(Update, sync_dropdown_button_form_field_system);
        let theme = Md3Theme::default();
        let parent = app.world_mut().spawn(Node::default()).id();
        let dropdown = {
            let mut commands = app.world_mut().commands();
            Md3DropdownButtonFormField::new()
                .items_with_values([("Bad", "bad"), ("Good", "good")])
                .selected_index(0)
                .validator(reject_bad)
                .autovalidate(AutovalidateMode::OnUnfocus)
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        app.update();

        let trigger = app
            .world()
            .get::<Md3DropdownButtonState>(dropdown)
            .expect("button state")
            .trigger;
        assert_eq!(
            app.world()
                .get::<Md3DropdownButtonFormFieldState>(dropdown)
                .expect("form state")
                .error_text,
            "",
            "OnUnfocus must not validate before focus is gained and lost"
        );

        app.world_mut()
            .get_mut::<Md3InteractionState>(trigger)
            .expect("trigger interaction")
            .focused = true;
        app.update();
        assert_eq!(
            app.world()
                .get::<Md3DropdownButtonFormFieldState>(dropdown)
                .expect("form state")
                .error_text,
            "",
            "gaining focus on the trigger must not validate"
        );

        app.world_mut()
            .get_mut::<Md3InteractionState>(trigger)
            .expect("trigger interaction")
            .focused = false;
        app.update();
        assert_eq!(
            app.world()
                .get::<Md3DropdownButtonFormFieldState>(dropdown)
                .expect("form state")
                .error_text,
            "bad value",
            "losing focus on the trigger validates"
        );
    }
}
