//! Tri-state checkbox state, builder, and visuals.

use super::common::{
    CHECKBOX_STROKE_DP, Md3CheckboxIndicator, Md3CheckboxMarkPlate, Md3CheckboxStroke,
    Md3CheckboxStrokeKind, Md3ListTileControlRow, SELECTION_INDICATOR_DP,
    TOGGLE_REACTION_RADIUS_DP, ToggleRootSpec, checkbox_border_token, checkbox_fill_token,
    checkbox_glyph_token, checkbox_mark_placements, checkbox_overlay_token,
    checkbox_overlay_token_for_state, checkbox_toggled, disabled_content_color,
    finish_toggle_activation, spawn_labelled_toggle_row, spawn_selection_label,
    spawn_toggle_reaction_disc, spawn_toggle_root, sync_toggle_disabled_marker,
};
use super::transition::{CHECKBOX_TOGGLE_SECS, Md3SelectionTransition, Md3SelectionTransitionKind};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, sync_tab_stop};
use crate::core::events::{Activate, Md3CheckboxChanged, Md3CheckboxValue};
use crate::core::interaction::{
    Md3InteractionState, Md3TouchGestureState, track_md3_pointer_move, track_md3_pointer_press,
};
use crate::core::states::{Md3Disabled, Md3Selected};
use crate::effects::Md3RippleState;
use crate::effects::ripple::Md3RipplePaintTarget;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::state_property::{
    Md3CheckboxThemeData, Md3StateProperty, resolve_state_property,
};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeBorderColor};
use bevy::color::Color;
use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::{Has, With, Without};
use bevy::ecs::system::{Commands, Query, Res, SystemParam};
use bevy::math::Rot2;
use bevy::picking::Pickable;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, Checked, InteractionDisabled,
    JustifyContent, Node, PositionType, UiRect, UiTransform, Val, ZIndex,
};
use bevy::ui_widgets::Checkbox as UiCheckbox;
use bevy::ui_widgets::ValueChange;
use bevy_ui_foundation::{ControlledSync, reconcile};

/// Runtime state of a Material Design 3 checkbox.
///
/// `value` is the current tri-state value. `error` switches the outline to the
/// error role, and `disabled` suppresses activation while retaining the visual
/// hierarchy.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Md3CheckboxState {
    /// Current tri-state value.
    pub value: Md3CheckboxValue,
    /// Whether user activation cycles through all three states (`null -> false -> true -> null`).
    pub tristate: bool,
    /// Whether validation error styling is active.
    pub error: bool,
    /// Whether the checkbox ignores user activation.
    pub disabled: bool,
}

impl Md3CheckboxState {
    /// Creates a state with the given value and no error or disabled flags.
    #[must_use]
    pub const fn new(value: Md3CheckboxValue) -> Self {
        Self {
            value,
            tristate: matches!(value, Md3CheckboxValue::Indeterminate),
            error: false,
            disabled: false,
        }
    }

    /// Creates a state from a boolean.
    #[must_use]
    pub const fn from_bool(checked: bool) -> Self {
        Self::new(if checked {
            Md3CheckboxValue::Checked
        } else {
            Md3CheckboxValue::Unchecked
        })
    }

    /// Returns a copy with validation error styling enabled.
    #[must_use]
    pub const fn with_error(mut self) -> Self {
        self.error = true;
        self
    }

    /// Returns a copy with the disabled flag enabled.
    #[must_use]
    pub const fn with_disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Returns `true` when the checkbox is checked.
    #[must_use]
    pub const fn is_checked(self) -> bool {
        self.value.is_checked()
    }

    /// Returns `true` when the checkbox is indeterminate.
    #[must_use]
    pub const fn is_indeterminate(self) -> bool {
        matches!(self.value, Md3CheckboxValue::Indeterminate)
    }

    /// Applies one user activation and returns the resulting value.
    ///
    /// Disabled checkboxes keep their value. When `tristate` is enabled, the
    /// value cycles `Indeterminate -> Unchecked -> Checked -> Indeterminate`,
    /// matching Flutter's tristate order `null -> false -> true -> null`.
    /// Two-state checkboxes toggle between `Unchecked` and `Checked`.
    #[must_use]
    pub const fn activate(&mut self) -> Md3CheckboxValue {
        if !self.disabled {
            self.value = if self.tristate {
                match self.value {
                    Md3CheckboxValue::Indeterminate => Md3CheckboxValue::Unchecked,
                    Md3CheckboxValue::Unchecked => Md3CheckboxValue::Checked,
                    Md3CheckboxValue::Checked => Md3CheckboxValue::Indeterminate,
                }
            } else {
                match self.value {
                    Md3CheckboxValue::Unchecked => Md3CheckboxValue::Checked,
                    Md3CheckboxValue::Checked | Md3CheckboxValue::Indeterminate => {
                        Md3CheckboxValue::Unchecked
                    }
                }
            };
        }
        self.value
    }

    /// Sets the value directly and returns it.
    #[must_use]
    pub const fn set_value(&mut self, value: Md3CheckboxValue) -> Md3CheckboxValue {
        self.value = value;
        self.value
    }

    /// Builds the semantic event for the current value.
    #[must_use]
    pub const fn changed_event(self, entity: Entity) -> Md3CheckboxChanged {
        Md3CheckboxChanged {
            entity,
            state: self.value,
        }
    }

    /// Derives a parent checkbox state from its children.
    ///
    /// The parent is checked when every child is checked, unchecked when no
    /// child is checked, and indeterminate otherwise. A single indeterminate
    /// child makes the parent indeterminate.
    #[must_use]
    pub fn from_children(children: &[Self]) -> Self {
        Self {
            value: sync_checkbox_value(children),
            tristate: true,
            error: children.iter().any(|child| child.error),
            disabled: !children.is_empty() && children.iter().all(|child| child.disabled),
        }
    }
}

/// Derives a parent checkbox value from a slice of child states.
///
/// This is the parent-child synchronisation helper for grouped checkboxes. An
/// empty group is unchecked. Mixed selections produce
/// [`Md3CheckboxValue::Indeterminate`].
#[must_use]
pub fn sync_checkbox_value(children: &[Md3CheckboxState]) -> Md3CheckboxValue {
    if children.is_empty() {
        return Md3CheckboxValue::Unchecked;
    }

    let mut checked = 0_usize;
    let mut indeterminate = false;
    for child in children {
        match child.value {
            Md3CheckboxValue::Checked => checked = checked.saturating_add(1),
            Md3CheckboxValue::Indeterminate => indeterminate = true,
            Md3CheckboxValue::Unchecked => {}
        }
    }

    if indeterminate {
        Md3CheckboxValue::Indeterminate
    } else if checked == children.len() {
        Md3CheckboxValue::Checked
    } else if checked == 0 {
        Md3CheckboxValue::Unchecked
    } else {
        Md3CheckboxValue::Indeterminate
    }
}

/// Projects the tri-state value onto the binary level the native `Checked`
/// component can represent.
///
/// Checked is `Some(true)`, unchecked is `Some(false)`, and indeterminate —
/// which has no native counterpart — is `None`. The bridge reconciles on this
/// projected level only; it never overwrites the tri-state state from a
/// projected native value.
const fn projected_checked(value: Md3CheckboxValue) -> Option<bool> {
    match value {
        Md3CheckboxValue::Checked => Some(true),
        Md3CheckboxValue::Unchecked => Some(false),
        Md3CheckboxValue::Indeterminate => None,
    }
}

/// Creates the bridge consensus marker adopted with the spawn-time projection.
const fn adopted_checkbox_sync(value: Md3CheckboxValue) -> ControlledSync<Option<bool>> {
    ControlledSync::adopted(projected_checked(value))
}

/// Builder for a Material Design 3 checkbox.
#[derive(Debug, Clone, Default)]
pub struct Md3Checkbox {
    pub(super) value: Md3CheckboxValue,
    pub(super) tristate: bool,
    pub(super) error: bool,
    pub(super) disabled: bool,
    pub(super) label: Option<String>,
    pub(super) semantic_label: Option<String>,
    pub(super) tap_target_size: Option<super::common::Md3TapTargetSize>,
    pub(super) fill_color: Option<Md3StateProperty<SemanticToken>>,
    pub(super) border_color: Option<Md3StateProperty<SemanticToken>>,
    pub(super) theme_data: Option<Md3CheckboxThemeData>,
}

impl Md3Checkbox {
    /// Creates an unchecked checkbox with no error or disabled flags.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            value: Md3CheckboxValue::Unchecked,
            tristate: false,
            error: false,
            disabled: false,
            label: None,
            semantic_label: None,
            tap_target_size: None,
            fill_color: None,
            border_color: None,
            theme_data: None,
        }
    }

    /// Creates a checked checkbox.
    #[must_use]
    pub const fn checked() -> Self {
        Self::new().with_value(Md3CheckboxValue::Checked)
    }

    /// Creates an indeterminate checkbox.
    #[must_use]
    pub const fn indeterminate() -> Self {
        Self::new().with_value(Md3CheckboxValue::Indeterminate)
    }

    /// Sets the tri-state value.
    #[must_use]
    pub const fn with_value(mut self, value: Md3CheckboxValue) -> Self {
        self.value = value;
        self
    }

    /// Enables the tri-state cycle even for a non-indeterminate value.
    ///
    /// Flutter's `Checkbox(tristate: true)` cycles `false -> true -> null ->
    /// false` (`checkbox.dart`), while a plain two-state checkbox toggles
    /// between checked and unchecked.
    #[must_use]
    pub const fn tristate(mut self, tristate: bool) -> Self {
        self.tristate = tristate;
        self
    }

    /// Enables validation error styling.
    #[must_use]
    pub const fn error(mut self) -> Self {
        self.error = true;
        self
    }

    /// Disables user activation.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Sets the accessible label.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the tap-target size (WP-3/X2): 48 dp padded or 40 dp
    /// shrink-wrap for dense slots. Without this call the spawn
    /// resolves `theme.material_tap_target_size` (WP-27-1/MAT-14;
    /// `checkbox.dart:510-525`).
    #[must_use]
    pub const fn tap_target_size(mut self, size: super::common::Md3TapTargetSize) -> Self {
        self.tap_target_size = Some(size);
        self
    }

    /// Sets an invisible accessibility label (Flutter `semanticLabel`),
    /// overriding the visible label for assistive technology (WP-3/SE1).
    #[must_use]
    pub fn semantic_label(mut self, label: impl Into<String>) -> Self {
        self.semantic_label = Some(label.into());
        self
    }

    /// Sets the indicator fill colour per interaction state (WP-2).
    ///
    /// Mirrors Flutter's `Checkbox.fillColor` `WidgetStateProperty`
    /// (`checkbox.dart:542-613`); resolved once at spawn against the
    /// initial state, then carried by the theme token mirror.
    #[must_use]
    pub const fn fill_color(mut self, fill_color: Md3StateProperty<SemanticToken>) -> Self {
        self.fill_color = Some(fill_color);
        self
    }

    /// Sets the indicator border colour per interaction state (WP-2).
    #[must_use]
    pub const fn border_color(mut self, border_color: Md3StateProperty<SemanticToken>) -> Self {
        self.border_color = Some(border_color);
        self
    }

    /// Sets the component-theme overrides (`CheckboxThemeData`,
    /// WP-24-5) resolved under the widget `fill_color`/`border_color`
    /// properties and over `Md3Theme::checkbox_theme`, per field and
    /// per interaction state.
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3CheckboxThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Returns the state that [`Self::spawn`] attaches.
    #[must_use]
    pub const fn state(&self) -> Md3CheckboxState {
        Md3CheckboxState {
            value: self.value,
            tristate: self.tristate || matches!(self.value, Md3CheckboxValue::Indeterminate),
            error: self.error,
            disabled: self.disabled,
        }
    }

    /// Spawns the checkbox as a child of `parent`.
    ///
    /// The returned entity carries [`Md3CheckboxState`], the widget behaviour,
    /// theme roles, and accessibility metadata. A rendered child node provides
    /// the 18 dp indicator inside the 48 dp touch target.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        let state = self.state();
        let label = self.label;
        let scheme = theme.color_scheme();

        // WP-2 + WP-24-5: builder state-properties resolve once at
        // spawn against the initial interaction state, layered
        // widget > builder theme > `Md3Theme.checkbox_theme` > M3
        // defaults (the spawn receives the theme; no `World` access
        // is needed). The theme properties ride on the style
        // component so repaint keeps the same stack.
        let spawn_interaction = Md3InteractionState {
            disabled: state.disabled,
            selected: state.is_checked() || state.is_indeterminate(),
            error: state.error,
            ..Md3InteractionState::new()
        };
        let theme_data = self
            .theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.checkbox_theme.as_ref());
        let fill_token = resolve_state_property(
            self.fill_color.as_ref(),
            theme_data.fill_color.as_ref(),
            spawn_interaction,
        )
        .copied()
        .or_else(|| checkbox_fill_token(state.value, state.error));
        let border_token = resolve_state_property(
            self.border_color.as_ref(),
            theme_data.border_color.as_ref(),
            spawn_interaction,
        )
        .copied()
        .unwrap_or_else(|| checkbox_border_token(state.value, state.error));
        let glyph_token =
            resolve_state_property(None, theme_data.check_color.as_ref(), spawn_interaction)
                .copied()
                .unwrap_or_else(|| checkbox_glyph_token(state.value, state.error));
        let overlay_token =
            resolve_state_property(None, theme_data.overlay_color.as_ref(), spawn_interaction)
                .copied()
                .unwrap_or_else(|| checkbox_overlay_token(state.value, state.error));
        let indicator_radius_dp = theme_data.shape.map_or(2.0, |shape| {
            shape.clamped_to(SELECTION_INDICATOR_DP).top_left
        });
        // Disabled checkbox defaults (`checkbox_defaults_m3.g.dart:20-54`):
        // an unchecked box keeps a transparent fill with an `onSurface` 38 %
        // outline, a checked/indeterminate box fills with `onSurface` 38 %,
        // drops its outline, and draws the glyph in `surface`.
        let (fill, border_color, glyph_color) = if state.disabled {
            if state.is_checked() || state.is_indeterminate() {
                (
                    disabled_content_color(&scheme),
                    Color::NONE,
                    scheme.color(SemanticToken::Surface),
                )
            } else {
                (Color::NONE, disabled_content_color(&scheme), Color::NONE)
            }
        } else {
            (
                fill_token.map_or(Color::NONE, |token| scheme.color(token)),
                scheme.color(border_token),
                scheme.color(glyph_token),
            )
        };
        // Disabled controls paint resolved colours directly instead of through
        // theme markers, because the theme bindings cannot carry the required
        // 38 %/12 % alpha.
        let theme_fill_token = (!state.disabled).then_some(fill_token).flatten();
        let theme_border_token = (!state.disabled).then_some(border_token);
        let theme_glyph_token = (!state.disabled).then_some(glyph_token);
        // Flutter's `Checkbox` semantics carry only checked/mixed
        // (`checkbox.dart` `Semantics(checked: ..., mixed: ...)`) — never a
        // selected flag, whatever the value. The visual selected state lives
        // on `Md3InteractionState`/`Md3Selected`, not the a11y meta.
        let mut a11y =
            Md3A11yMeta::new(Md3A11yRole::Checkbox).with_toggled(checkbox_toggled(state.value));
        if state.disabled {
            a11y = a11y.with_disabled();
        }
        // WP-3/SE1: an explicit semantic label overrides the visible one.
        if let Some(semantic_label) = &self.semantic_label {
            a11y = a11y.with_label(semantic_label.clone());
        } else if let Some(label) = &label {
            a11y = a11y.with_label(label.clone());
        }
        let tap_dp = super::common::effective_tap_target_dp(self.tap_target_size, theme);
        // md-inputs WP-3/T31: a visible label gets a flex row measured by
        // Taffy; without one the root spawns directly under `parent`.
        let row_parent = spawn_labelled_toggle_row(commands, parent, theme, label.is_some());

        // Hover/press state layer on the density-adjusted touch-target root,
        // mirroring `spawn_action_surface` in `actions/buttons.rs`:
        // Flutter's toggleable paints the M3 `overlayColor` as a
        // radial reaction centred on the control (`checkbox.dart`,
        // `toggleable.dart` `paintRadialReaction`). The material base
        // stays transparent so the indicator child composites
        // underneath, and `Md3StateLayerFade` drives the 50 ms hover
        // fade (200 ms pressed; Reduced Motion snaps in the effects
        // runtime). The tint role follows the value and is rewritten
        // by the activation observers.
        let entity = spawn_toggle_root(
            commands,
            row_parent,
            ToggleRootSpec {
                node: Node {
                    width: Val::Px(tap_dp),
                    height: Val::Px(tap_dp),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..Node::default()
                },
                interaction: Md3InteractionState {
                    disabled: state.disabled,
                    error: state.error,
                    selected: state.is_checked() || state.is_indeterminate(),
                    ..Md3InteractionState::new()
                },
                transition: Md3SelectionTransition::settled(
                    Md3SelectionTransitionKind::Checkbox,
                    f32::from(u8::from(state.is_checked() || state.is_indeterminate())),
                ),
                ripple: Md3RippleState {
                    base_alpha: 0.0,
                    state_layer_token: overlay_token,
                    ..Md3RippleState::new(fill_token.unwrap_or(SemanticToken::Surface))
                }
                .with_corner_radii_array([TOGGLE_REACTION_RADIUS_DP; 4]),
                a11y,
                tabbable: !state.disabled,
            },
            (
                state,
                Md3CheckboxStyleProperties {
                    fill: self.fill_color,
                    border: self.border_color,
                    theme_fill: theme_data.fill_color,
                    theme_border: theme_data.border_color,
                    theme_check: theme_data.check_color,
                    theme_overlay: theme_data.overlay_color,
                },
                UiCheckbox,
                Md3TouchGestureState::default(),
                adopted_checkbox_sync(state.value),
            ),
        );

        if state.is_checked() {
            commands.entity(entity).insert(Checked);
        }
        if state.is_checked() || state.is_indeterminate() {
            commands.entity(entity).insert(Md3Selected);
        }
        if state.disabled {
            commands
                .entity(entity)
                .insert((InteractionDisabled, Md3Disabled));
        }

        let indicator = commands
            .spawn((
                Md3CheckboxIndicator,
                Node {
                    width: Val::Px(SELECTION_INDICATOR_DP),
                    height: Val::Px(SELECTION_INDICATOR_DP),
                    // A transparent outline (the filled disabled box) takes
                    // no border width: Bevy fills the background only inside
                    // the border box, so a 2 dp transparent ring would clip
                    // the fill to 14 dp (`switch/mod.rs` track, same pattern).
                    border: UiRect::all(Val::Px(if border_color == Color::NONE {
                        0.0
                    } else {
                        2.0
                    })),
                    border_radius: BorderRadius::all(Val::Px(indicator_radius_dp)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..Node::default()
                },
                BackgroundColor(fill),
                BorderColor::all(border_color),
                // The indicator never takes the hit: picking must land on
                // the root so its `PickingInteraction` (the hover/press
                // mirror) follows the pointer over the box centre instead
                // of stopping at this child.
                Pickable::IGNORE,
                ChildOf(entity),
            ))
            .id();

        if let Some(token) = theme_border_token {
            commands
                .entity(indicator)
                .insert(ThemeBorderColor::new(token));
        }
        if let Some(token) = theme_fill_token {
            commands
                .entity(indicator)
                .insert(ThemeBackgroundColor::new(token));
        }

        // Flutter paints the check/dash as 2 dp stroke paths inside the
        // 18 dp mark square (`_drawCheck`/`_drawDash`,
        // `checkbox.dart:818-866`): three rotated stroke rectangles on
        // a fixed plate centred like the indicator (see
        // `Md3CheckboxMarkPlate`). The plate sits above the indicator
        // so the strokes paint over the fill (`ZIndex(1)`), and the
        // transition system grows them per frame.
        let settled_progress = f32::from(u8::from(state.is_checked() || state.is_indeterminate()));
        let placements = checkbox_mark_placements(
            settled_progress,
            matches!(state.value, Md3CheckboxValue::Indeterminate),
        );
        let plate = commands
            .spawn((
                Md3CheckboxMarkPlate,
                ZIndex(1),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(50.0),
                    top: Val::Percent(50.0),
                    width: Val::Px(SELECTION_INDICATOR_DP),
                    height: Val::Px(SELECTION_INDICATOR_DP),
                    margin: UiRect::all(Val::Px(-SELECTION_INDICATOR_DP / 2.0)),
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(entity),
            ))
            .id();
        for (kind, (left, top, width, angle)) in [
            Md3CheckboxStrokeKind::CheckShort,
            Md3CheckboxStrokeKind::CheckLong,
            Md3CheckboxStrokeKind::Dash,
        ]
        .into_iter()
        .zip(placements)
        {
            let stroke = commands
                .spawn((
                    Md3CheckboxStroke(kind),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(left),
                        top: Val::Px(top),
                        width: Val::Px(width),
                        height: Val::Px(CHECKBOX_STROKE_DP),
                        ..Node::default()
                    },
                    UiTransform {
                        rotation: Rot2::radians(angle),
                        ..UiTransform::default()
                    },
                    BackgroundColor(glyph_color),
                    Pickable::IGNORE,
                    ChildOf(plate),
                ))
                .id();
            if let Some(token) = theme_glyph_token {
                commands
                    .entity(stroke)
                    .insert(ThemeBackgroundColor::new(token));
            }
        }

        // Flutter's radial reaction is a Ø40 dp disc centred on the box
        // (`paintRadialReaction` at the M3 splash radius 20,
        // `toggleable.dart`), painted behind the indicator. The disc node
        // carries the root's ripple material (see `Md3ToggleReactionDisc`).
        let disc = spawn_toggle_reaction_disc(
            commands,
            entity,
            TOGGLE_REACTION_RADIUS_DP,
            Val::Percent(50.0),
            Val::Percent(50.0),
            UiRect::all(Val::Px(-TOGGLE_REACTION_RADIUS_DP)),
            -1,
        );
        commands.entity(entity).insert(Md3RipplePaintTarget(disc));

        if let Some(label) = &label {
            spawn_selection_label(commands, row_parent, theme, label, state.disabled);
        }

        commands.entity(entity).observe(on_checkbox_activated);
        commands.entity(entity).observe(on_checkbox_value_changed);
        commands.entity(entity).observe(track_md3_pointer_press);
        commands.entity(entity).observe(track_md3_pointer_move);

        entity
    }
}

/// Builder state-properties carried on the entity so every repaint
/// resolves the same colours the spawn wrote (WP-2).
#[derive(Component, Debug, Clone, PartialEq, Default)]
pub(super) struct Md3CheckboxStyleProperties {
    pub(super) fill: Option<Md3StateProperty<SemanticToken>>,
    pub(super) border: Option<Md3StateProperty<SemanticToken>>,
    /// Effective theme fill (`Md3CheckboxThemeData.fillColor` after
    /// builder-over-`Md3Theme` composition, WP-24-5); repaint layers
    /// it under the widget property per state.
    pub(super) theme_fill: Option<Md3StateProperty<SemanticToken>>,
    /// Effective theme border colour (WP-24-5).
    pub(super) theme_border: Option<Md3StateProperty<SemanticToken>>,
    /// Effective theme check colour (WP-24-5).
    pub(super) theme_check: Option<Md3StateProperty<SemanticToken>>,
    /// Effective theme overlay colour (WP-24-5).
    pub(super) theme_overlay: Option<Md3StateProperty<SemanticToken>>,
}

/// Queries used to repaint a rendered checkbox for a given tri-state value.
///
/// The state component itself is deliberately not queried here: activation
/// observers mutate it through their own query and pass the resulting value
/// in, while the `Changed` sync system reads it — keeping every system free
/// of conflicting accesses.
#[derive(SystemParam)]
pub(in crate::components::selection) struct CheckboxVisuals<'w, 's> {
    pub(super) roots: Query<'w, 's, (&'static Md3InteractionState, &'static Children)>,
    pub(super) a11ys: Query<'w, 's, &'static mut Md3A11yMeta>,
    pub(super) children: Query<'w, 's, &'static Children>,
    pub(super) plate_markers: Query<'w, 's, (), With<Md3CheckboxMarkPlate>>,
    pub(super) indicator_markers: Query<'w, 's, (), With<Md3CheckboxIndicator>>,
    pub(super) strokes: Query<
        'w,
        's,
        (
            &'static mut BackgroundColor,
            &'static mut Node,
            &'static mut UiTransform,
            &'static Md3CheckboxStroke,
        ),
        With<Md3CheckboxStroke>,
    >,
    pub(super) indicators: Query<
        'w,
        's,
        (
            &'static mut BackgroundColor,
            &'static mut BorderColor,
            &'static mut Node,
        ),
        Without<Md3CheckboxStroke>,
    >,
    pub(super) transitions: Query<'w, 's, &'static mut Md3SelectionTransition>,
    pub(super) ripples: Query<'w, 's, &'static mut Md3RippleState>,
    pub(super) tabs: Query<'w, 's, (), With<bevy::input_focus::tab_navigation::TabIndex>>,
    pub(super) styles: Query<'w, 's, &'static Md3CheckboxStyleProperties>,
    pub(super) list_tile_rows: Query<'w, 's, &'static Md3ListTileControlRow>,
}

impl CheckboxVisuals<'_, '_> {
    /// Repaints `entity` for `value` and synchronises every state mirror.
    ///
    /// This is the single repaint path shared by both activation observers
    /// and the programmatic `Changed` sync: it never mutates
    /// [`Md3CheckboxState`] and never emits [`Md3CheckboxChanged`] (callers
    /// own the event), so a repaint triggered twice in one frame — observer
    /// write followed by the sync system — is harmless. A disabled repaint
    /// paints the M3 disabled palette and drops the tab stop; activation
    /// callers guard `disabled` before mutating state.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive widget visual synchronisation step"
    )]
    pub(super) fn apply_visuals(
        &mut self,
        entity: Entity,
        value: Md3CheckboxValue,
        error: bool,
        disabled: bool,
        scheme: Option<&Md3ColorScheme>,
        commands: &mut Commands,
    ) {
        let Ok((interaction, root_children)) = self.roots.get(entity) else {
            return;
        };
        let selected = value.is_checked() || matches!(value, Md3CheckboxValue::Indeterminate);
        // md-inputs WP-3/T12: the style/overlay resolvers below read the
        // live root interaction (hovered/focused/pressed as synchronised
        // by the backend/focus systems, preserved here) instead of a
        // blank state, so custom state-properties and the pressed hue
        // swap become reachable in the repaint.
        let mut style_interaction = *interaction;
        style_interaction.selected = selected;
        style_interaction.disabled = disabled;
        style_interaction.error = error;
        if style_interaction != *interaction {
            commands.entity(entity).insert(style_interaction);
        }
        if selected {
            commands.entity(entity).insert(Md3Selected);
        } else {
            commands.entity(entity).remove::<Md3Selected>();
        }
        if value.is_checked() {
            commands.entity(entity).insert(Checked);
        } else {
            commands.entity(entity).remove::<Checked>();
        }
        sync_toggle_disabled_marker(commands, entity, disabled);
        sync_tab_stop(commands, entity, !disabled, self.tabs.contains(entity));
        if let Ok(mut a11y) = self.a11ys.get_mut(entity) {
            // A checkbox is never "selected" in a11y terms (checked/mixed
            // only, see the spawn comment); keep the flag cleared even if a
            // host set it.
            a11y.selected = false;
            a11y.toggled = Some(checkbox_toggled(value));
            a11y.disabled = disabled;
        }
        // WP-3/SE1: keep the embedding list-tile row's meta in sync.
        if let Ok(row) = self.list_tile_rows.get(entity)
            && let Ok(mut row_meta) = self.a11ys.get_mut(row.0)
        {
            row_meta.selected = false;
            row_meta.toggled = Some(checkbox_toggled(value));
            row_meta.disabled = disabled;
        }
        let progress = if let Ok(mut transition) = self.transitions.get_mut(entity) {
            transition.retarget(f32::from(u8::from(selected)), CHECKBOX_TOGGLE_SECS);
            transition.progress
        } else {
            f32::from(u8::from(selected))
        };
        // The hover/press state layer follows the new value *and* the
        // live interaction: a pressed selected box swaps to `onSurface`,
        // a pressed unselected box to `primary` (md-inputs WP-3/T12).
        // WP-2 + WP-24-5: widget properties carried on the entity win
        // over the effective theme properties, which win over the M3
        // default tokens on every repaint, not only at spawn.
        let style = self.styles.get(entity).ok();
        if let Ok(mut ripple) = self.ripples.get_mut(entity) {
            ripple.state_layer_token = resolve_state_property(
                None,
                style.and_then(|style| style.theme_overlay.as_ref()),
                style_interaction,
            )
            .copied()
            .unwrap_or_else(|| checkbox_overlay_token_for_state(value, error, style_interaction));
        }

        let fill_token = resolve_state_property(
            style.and_then(|style| style.fill.as_ref()),
            style.and_then(|style| style.theme_fill.as_ref()),
            style_interaction,
        )
        .copied()
        .or_else(|| checkbox_fill_token(value, error));
        let border_token = super::common::checkbox_border_token_for_state(
            value,
            error,
            style_interaction,
            style.and_then(|style| style.border.as_ref()),
            style.and_then(|style| style.theme_border.as_ref()),
        );
        let glyph_token = resolve_state_property(
            None,
            style.and_then(|style| style.theme_check.as_ref()),
            style_interaction,
        )
        .copied()
        .unwrap_or_else(|| checkbox_glyph_token(value, error));

        // Marker-based lookup: the indicator is the child carrying
        // `Md3CheckboxIndicator`, never an assumed child position.
        let indicator = root_children
            .iter()
            .copied()
            .find(|child| self.indicator_markers.contains(*child));
        if let Some(indicator) = indicator {
            if let Ok((mut background, mut border, mut indicator_node)) =
                self.indicators.get_mut(indicator)
            {
                indicator_node.width = Val::Px(SELECTION_INDICATOR_DP);
                indicator_node.height = Val::Px(SELECTION_INDICATOR_DP);
                if disabled {
                    // Disabled defaults (see the spawn path): a filled box
                    // uses `onSurface` 38 % with no outline; an unchecked box
                    // keeps a transparent fill with the 38 % outline.
                    let filled = selected;
                    background.0 = if filled {
                        scheme.map_or(Color::NONE, disabled_content_color)
                    } else {
                        Color::NONE
                    };
                    *border = BorderColor::all(if filled {
                        Color::NONE
                    } else {
                        scheme.map_or(Color::NONE, disabled_content_color)
                    });
                } else {
                    background.0 = fill_token
                        .zip(scheme)
                        .map_or(Color::NONE, |(token, scheme)| scheme.color(token));
                    if let Some(color) = scheme.map(|scheme| scheme.color(border_token)) {
                        *border = BorderColor::all(color);
                    }
                }
                // A transparent outline (filled disabled box) takes no
                // border width, or Bevy clips the fill inside the ring
                // (see the spawn path).
                indicator_node.border =
                    UiRect::all(Val::Px(if border.left == Color::NONE { 0.0 } else { 2.0 }));
            }

            // The mark strokes live on the plate under the root (see
            // the spawn). `apply_visuals` repaints them at the current
            // eased progress — the value before this retarget's first
            // advance — so a settled or programmatic repaint never
            // leaves the mark at the wrong size; the transition
            // system grows them while the run is in flight.
            let plate = root_children
                .iter()
                .copied()
                .find(|child| self.plate_markers.contains(*child));
            if let Some(plate) = plate
                && let Ok(plate_children) = self.children.get(plate)
            {
                let placements = checkbox_mark_placements(
                    progress,
                    matches!(value, Md3CheckboxValue::Indeterminate),
                );
                // Flutter resolves the check colour against the
                // *current* value (`checkbox_defaults_m3.g.dart`
                // checkColor): unselected is transparent, so the
                // shrinking check stays invisible while untoggling.
                let stroke_color = if disabled {
                    if selected {
                        scheme.map_or(Color::NONE, |scheme| scheme.color(SemanticToken::Surface))
                    } else {
                        Color::NONE
                    }
                } else if matches!(value, Md3CheckboxValue::Unchecked) {
                    Color::NONE
                } else {
                    scheme.map_or(Color::NONE, |scheme| scheme.color(glyph_token))
                };
                for stroke_entity in plate_children.iter().copied() {
                    let Ok((mut background, mut node, mut transform, kind)) =
                        self.strokes.get_mut(stroke_entity)
                    else {
                        continue;
                    };
                    let (left, top, width, angle) = placements[match kind.0 {
                        Md3CheckboxStrokeKind::CheckShort => 0,
                        Md3CheckboxStrokeKind::CheckLong => 1,
                        Md3CheckboxStrokeKind::Dash => 2,
                    }];
                    background.0 = stroke_color;
                    node.position_type = PositionType::Absolute;
                    node.left = Val::Px(left);
                    node.top = Val::Px(top);
                    node.width = Val::Px(width);
                    node.height = Val::Px(CHECKBOX_STROKE_DP);
                    transform.rotation = Rot2::radians(angle);
                    if disabled || matches!(value, Md3CheckboxValue::Unchecked) {
                        commands
                            .entity(stroke_entity)
                            .remove::<ThemeBackgroundColor>();
                    } else {
                        commands
                            .entity(stroke_entity)
                            .insert(ThemeBackgroundColor::new(glyph_token));
                    }
                }
            }

            if disabled {
                commands
                    .entity(indicator)
                    .remove::<(ThemeBackgroundColor, ThemeBorderColor)>();
            } else {
                if let Some(token) = fill_token {
                    commands
                        .entity(indicator)
                        .insert(ThemeBackgroundColor::new(token));
                } else {
                    commands.entity(indicator).remove::<ThemeBackgroundColor>();
                }
                commands
                    .entity(indicator)
                    .insert(ThemeBorderColor::new(border_token));
            }
        }
    }
}

/// Applies the semantic [`Activate`] event to a checkbox.
///
/// This is the custom-widget path (a host triggering `Activate` directly,
/// or the keyboard path for entities the native checkbox widget does not
/// own): the tri-state cycle is owned by [`Md3CheckboxState::activate`].
/// Bevy-backed checkboxes instead arrive through [`ValueChange<bool>`],
/// whose payload is authoritative — see [`on_checkbox_value_changed`].
pub(super) fn on_checkbox_activated(
    activate: On<Activate>,
    mut states: Query<(
        &mut Md3CheckboxState,
        Option<&mut ControlledSync<Option<bool>>>,
    )>,
    mut visuals: CheckboxVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let entity = activate.entity;
    let Ok((mut state, mut sync)) = states.get_mut(entity) else {
        return;
    };
    // Single source of truth: the state flag (the marker is derived output
    // and only propagates in PostUpdate).
    if state.disabled {
        return;
    }
    let previous = state.value;
    let value = state.activate();
    let error = state.error;
    let disabled = state.disabled;
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    visuals.apply_visuals(
        entity,
        value,
        error,
        disabled,
        scheme.as_ref(),
        &mut commands,
    );
    // The semantic activation is an own-side write: the repaint above already
    // mirrored it into `Checked`, so the projection becomes the consensus.
    finish_toggle_activation(
        sync.as_deref_mut(),
        projected_checked(value),
        value != previous,
        &mut commands,
        |commands| {
            commands.trigger(Md3CheckboxChanged {
                entity,
                state: value,
            });
        },
    );
}

/// Applies the native [`ValueChange<bool>`] event to a checkbox.
///
/// The payload is authoritative when the native side moved, exactly like the
/// switch bridge: `true` selects [`Md3CheckboxValue::Checked`] and `false`
/// unselects. Unlike the semantic [`Activate`] path this never re-runs the
/// tri-state cycle, so a Bevy-driven interaction can never double-toggle.
///
/// The payload, the own tri-state projection, and the last agreed projection
/// are reconciled three-way on the binary level (see [`projected_checked`]):
/// a payload that still equals the consensus while the own state moved in
/// the same frame is stale and only repaints the own value — no revert and
/// no event. Entities without a consensus marker keep the plain
/// payload-authoritative behaviour.
pub(super) fn on_checkbox_value_changed(
    change: On<ValueChange<bool>>,
    mut states: Query<(
        &mut Md3CheckboxState,
        Has<UiCheckbox>,
        Option<&mut ControlledSync<Option<bool>>>,
    )>,
    mut visuals: CheckboxVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let entity = change.source;
    let Ok((mut state, native_present, mut sync)) = states.get_mut(entity) else {
        return;
    };
    if state.disabled {
        return;
    }
    let previous = state.value;
    // WP-1/C1 (Flutter `toggleable.dart:242-255`): for a tristate box the
    // native binary payload cannot name the next tri-state value, so it is
    // read only as a cycle trigger. The consensus reconcile below still
    // guards the stale-payload case (own side moved this frame), which
    // prevents a double advance when `Activate` already cycled.
    let payload_value = if change.value {
        Md3CheckboxValue::Checked
    } else {
        Md3CheckboxValue::Unchecked
    };
    let projected = projected_checked(payload_value);
    let native = native_present.then_some(projected);
    let outcome = sync
        .as_deref_mut()
        .map(|sync| reconcile(native.as_ref(), &projected_checked(previous), sync));
    let outcome_unchanged = outcome
        .as_ref()
        .is_some_and(bevy_ui_foundation::ControlledOutcome::is_unchanged);
    if outcome.is_some_and(|outcome| outcome.is_own()) {
        // Stale payload: the native side still sits at the consensus while
        // the own state moved. Repaint the own value (including its
        // `Checked` mirror) and emit nothing — the programmatic write owns
        // the frame.
        let error = state.error;
        let disabled = state.disabled;
        let scheme = theme.as_deref().map(Md3Theme::color_scheme);
        visuals.apply_visuals(
            entity,
            previous,
            error,
            disabled,
            scheme.as_ref(),
            &mut commands,
        );
        return;
    }
    // Tristate: cycle from the current value instead of adopting the
    // binary payload (C1). A stale payload must not advance twice: it
    // either reconciles `Unchanged` against the consensus, or — for
    // `Indeterminate`, whose binary projection is `None` — it still
    // equals the current native mirror level (`Checked` only when
    // checked; indeterminate/unchecked mirror `false`), whereas a
    // genuine native activation always flips that level first.
    let mirror_level = previous.is_checked();
    let stale_payload = outcome_unchanged || change.value == mirror_level;
    let value = if state.tristate && !stale_payload {
        state.activate()
    } else if state.tristate {
        previous
    } else {
        payload_value
    };
    if value == previous {
        return;
    }
    let _ = state.set_value(value);
    if state.tristate
        && let Some(sync) = sync.as_deref_mut()
    {
        sync.adopt(projected_checked(value));
    }
    let error = state.error;
    let disabled = state.disabled;
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    visuals.apply_visuals(
        entity,
        value,
        error,
        disabled,
        scheme.as_ref(),
        &mut commands,
    );
    commands.trigger(Md3CheckboxChanged {
        entity,
        state: value,
    });
}

/// Repaints checkboxes whose [`Md3CheckboxState`] was mutated directly,
/// and on live interaction changes (md-inputs WP-3/T12: hover/focus/press
/// repaints the border/overlay tokens against the synchronised
/// [`Md3InteractionState`]).
///
/// Registered by [`Md3SelectionPlugin`][super::super::Md3SelectionPlugin]; observer writes land
/// here too, so the repaint must stay idempotent and event-free (the
/// activation observers own [`Md3CheckboxChanged`]).
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered by selection/runtime.rs through the pub(in crate::components::selection) re-export in the private toggles module (toggles/mod.rs); pub(crate) on the definition keeps the effective ceiling at that re-export, pub would expose the system in the public API"
)]
pub(crate) fn sync_checkbox_state_system(
    mut visuals: CheckboxVisuals,
    changed: Query<(
        Entity,
        Ref<Md3CheckboxState>,
        Option<Ref<Md3InteractionState>>,
    )>,
    mut syncs: Query<&mut ControlledSync<Option<bool>>>,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    // A disabled repaint writes fixed colours and drops the theme
    // bindings, so a theme change must repaint it too (issue #29); the
    // chip sync tracks the theme the same way.
    let theme_dirty = theme.as_ref().is_some_and(DetectChanges::is_changed);
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    let pending: Vec<(Entity, Md3CheckboxValue, bool, bool)> = changed
        .iter()
        .filter(|(_, state, interaction)| {
            theme_dirty
                || state.is_changed()
                || interaction.as_ref().is_some_and(DetectChanges::is_changed)
        })
        .map(|(entity, state, _)| (entity, state.value, state.error, state.disabled))
        .collect();
    for (entity, value, error, disabled) in pending {
        // Own-side write: after the repaint below mirrors the projection
        // into `Checked`, it is the agreed value. Adopting here (rather than
        // reconciling against the `Checked` mirror) keeps the marker in the
        // tri-state projection space, where indeterminate stays `None`.
        if let Ok(mut sync) = syncs.get_mut(entity) {
            sync.adopt(projected_checked(value));
        }
        visuals.apply_visuals(
            entity,
            value,
            error,
            disabled,
            scheme.as_ref(),
            &mut commands,
        );
    }
}

/// Spawns an unchecked checkbox and returns its entity.
#[must_use]
pub fn md_checkbox(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    value: Md3CheckboxValue,
) -> Entity {
    Md3Checkbox::new()
        .with_value(value)
        .spawn(commands, parent, theme)
}
