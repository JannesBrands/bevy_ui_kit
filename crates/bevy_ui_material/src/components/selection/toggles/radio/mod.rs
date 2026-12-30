//! Radio button group state, builder, and visuals.

mod theme_methods;

use super::common::{
    Md3ListTileControlRow, RADIO_DOT_DP, ToggleRootSpec, bool_toggled, disabled_content_color,
    radio_fill_token_for_state, spawn_labelled_toggle_row, spawn_selection_label,
    spawn_toggle_reaction_disc, spawn_toggle_root, sync_toggle_disabled_marker,
};
use super::transition::{Md3SelectionTransition, Md3SelectionTransitionKind, RADIO_TOGGLE_SECS};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::events::{Activate, Md3SelectionChanged};
use crate::core::interaction::{
    Md3InteractionState, Md3TouchGestureState, track_md3_pointer_move, track_md3_pointer_press,
};
use crate::core::states::{Md3Disabled, Md3Selected};
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::state_property::Md3RadioThemeData;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeBorderColor};
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::{Changed, Has, With};
use bevy::ecs::system::{Commands, Query, Res, ResMut, SystemParam};
use bevy::ecs::world::World;
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::prelude::EntityEvent;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, Checked, InteractionDisabled,
    JustifyContent, Node, UiRect, Val,
};
use bevy::ui_widgets::RadioButton as UiRadioButton;
use bevy::ui_widgets::RadioGroup as UiRadioGroup;
use bevy::ui_widgets::ValueChange;
use bevy_ui_foundation::{ControlledSync, reconcile};

/// Runtime state of a single-selection radio group.
///
/// `count` bounds the valid indices. Selecting an index outside that range or
/// selecting while disabled is ignored. The group owns the selected index; the
/// individual [`Md3RadioButton`] entities only mirror the visual state.
#[derive(Component, Debug, Clone, PartialEq, Eq, Default)]
pub struct Md3RadioGroupState {
    /// Currently selected option index.
    pub selected_index: Option<usize>,
    /// Number of options in the group.
    pub count: usize,
    /// Whether the whole group ignores user activation.
    pub disabled: bool,
    /// Whether activating the selected option clears the selection.
    ///
    /// Flutter's `Radio.toggleable` deselects a selected radio when it is
    /// tapped again (`radio.dart`); the crate models the flag on the group
    /// because the group owns the single-selection value.
    pub toggleable: bool,
}

/// Result of activating one option of a [`Md3RadioGroupState`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3RadioActivation {
    /// The option became the group's selection.
    Selected,
    /// The already selected option was cleared by a toggleable group.
    Deselected,
    /// Activation was ignored (disabled group, invalid index, or the
    /// already selected option of a non-toggleable group).
    Unchanged,
}

impl Md3RadioGroupState {
    /// Creates a group with `count` options and no selection.
    #[must_use]
    pub const fn new(count: usize) -> Self {
        Self {
            selected_index: None,
            count,
            disabled: false,
            toggleable: false,
        }
    }

    /// Returns a copy with the disabled flag enabled.
    #[must_use]
    pub const fn with_disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Returns a copy that deselects the selected option when it is activated
    /// again.
    ///
    /// Mirrors Flutter's `Radio.toggleable`.
    #[must_use]
    pub const fn with_toggleable(mut self) -> Self {
        self.toggleable = true;
        self
    }

    /// Selects `index` and reports whether the selection changed.
    ///
    /// Selecting the already selected index is a no-op and returns `false`.
    #[must_use]
    pub fn select(&mut self, index: usize) -> bool {
        if self.disabled || index >= self.count || self.selected_index == Some(index) {
            return false;
        }
        self.selected_index = Some(index);
        true
    }

    /// Applies one user activation to `index`.
    ///
    /// A non-toggleable group behaves like [`Self::select`]. A toggleable
    /// group clears its selection when the selected option is activated
    /// again, matching Flutter's `Radio.toggleable` behaviour where
    /// `onChanged` receives `null`.
    #[must_use]
    pub fn activate(&mut self, index: usize) -> Md3RadioActivation {
        if self.disabled || index >= self.count {
            return Md3RadioActivation::Unchanged;
        }
        if self.selected_index == Some(index) {
            if self.toggleable {
                self.selected_index = None;
                return Md3RadioActivation::Deselected;
            }
            return Md3RadioActivation::Unchanged;
        }
        self.selected_index = Some(index);
        Md3RadioActivation::Selected
    }

    /// Clears the selection.
    pub const fn clear(&mut self) {
        self.selected_index = None;
    }

    /// Returns `true` when `index` is currently selected.
    #[must_use]
    pub const fn is_selected(&self, index: usize) -> bool {
        matches!(self.selected_index, Some(selected) if selected == index)
    }

    /// Builds the semantic selection event for the current selection.
    #[must_use]
    pub fn selected_event(&self, entity: Entity) -> Option<Md3SelectionChanged> {
        self.selected_index
            .map(|index| Md3SelectionChanged { entity, index })
    }
}

/// Component that mirrors a radio button's option index for observers.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3RadioButtonState {
    /// Index of the option inside its group.
    pub index: usize,
    /// Diameter of the selection dot in logical pixels.
    ///
    /// Flutter exposes this through `Radio.innerRadius`; the crate keeps the
    /// resolved diameter so the 200 ms scale transition can animate the
    /// caller's geometry instead of the constant default.
    pub dot_diameter: f32,
}

/// Emitted when a toggleable radio group clears its selection.
///
/// Flutter's `Radio.toggleable` calls `onChanged(null)` when the selected
/// option is tapped again; the crate reports the cleared option so hosts can
/// mirror that callback.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3RadioDeselected {
    /// The radio group whose selection was cleared.
    pub entity: Entity,
    /// Index of the option that was deselected.
    pub index: usize,
}

/// Per-button `toggleable` flag (WP-3/R2).
///
/// Stored as a sibling component instead of a field on
/// [`Md3RadioButtonState`] so existing exhaustive state literals in
/// downstream crates keep compiling. The group's `toggleable` remains
/// the group-wide default; either flag makes this button deselectable.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3RadioButtonToggleable(pub(super) bool);

/// Owner of a radio button's [`Md3RadioGroupState`] when it differs from the
/// button's visual parent.
///
/// Standalone radio groups keep the group state on the buttons' parent; list
/// tiles place the control inside a row, so the tile records the list
/// container here.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3RadioButtonGroup(pub Entity);

/// Builder state-properties carried on the entity so group repaints
/// resolve the spawned fill colour (WP-2).
#[derive(Component, Debug, Clone, PartialEq, Default)]
#[allow(
    clippy::struct_field_names,
    reason = "every field is a Flutter *Color state-property slot (fillColor/overlayColor/side color); the shared postfix names the slot family"
)]
pub(super) struct Md3RadioStyleProperties {
    pub(super) fill_color:
        Option<crate::foundations::state_property::Md3StateProperty<SemanticToken>>,
    /// Effective theme fill (`Md3RadioThemeData.fillColor` after
    /// builder-over-`Md3Theme` composition, WP-24-5).
    pub(super) theme_fill_color:
        Option<crate::foundations::state_property::Md3StateProperty<SemanticToken>>,
    /// Effective theme overlay (`Md3RadioThemeData.overlayColor`,
    /// WP-27-1): wins over the selection overlay token in the group
    /// repaint while set.
    pub(super) theme_overlay_color:
        Option<crate::foundations::state_property::Md3StateProperty<SemanticToken>>,
    /// Effective theme ring-side colour
    /// (`Md3RadioThemeData.side` colour half, WP-27-1).
    pub(super) theme_side_color:
        Option<crate::foundations::state_property::Md3StateProperty<SemanticToken>>,
}

/// Marker for the outer ring of a rendered radio button indicator.
#[derive(Component)]
pub(in crate::components::selection) struct Md3RadioRing;

/// Marker for the inner dot of a rendered radio button indicator.
#[derive(Component)]
pub(in crate::components::selection) struct Md3RadioDot;

/// Marker that records that the MD3 observer for a native radio group has been
/// attached, so spawning several options never registers it twice.
#[derive(Component)]
pub(super) struct Md3RadioGroupBound;

/// Creates the group bridge consensus marker adopted with the selection the
/// group carries when its first button binds it.
const fn adopted_radio_sync(selected_index: Option<usize>) -> ControlledSync<Option<usize>> {
    ControlledSync::adopted(selected_index)
}

/// Builder for a Material Design 3 radio button.
#[derive(Debug, Clone)]
pub struct Md3RadioButton {
    pub(super) index: usize,
    pub(super) selected: bool,
    pub(super) disabled: bool,
    pub(super) label: Option<String>,
    pub(super) group: Option<Entity>,
    pub(super) dot_diameter: f32,
    pub(super) toggleable: bool,
    pub(super) semantic_label: Option<String>,
    pub(super) tap_target_size: Option<super::common::Md3TapTargetSize>,
    pub(super) fill_color:
        Option<crate::foundations::state_property::Md3StateProperty<SemanticToken>>,
    pub(super) theme_data: Option<Md3RadioThemeData>,
}

impl Default for Md3RadioButton {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Md3RadioButton {
    /// Creates a radio button for `index`.
    #[must_use]
    pub const fn new(index: usize) -> Self {
        Self {
            index,
            selected: false,
            disabled: false,
            label: None,
            group: None,
            dot_diameter: RADIO_DOT_DP,
            toggleable: false,
            semantic_label: None,
            tap_target_size: None,
            fill_color: None,
            theme_data: None,
        }
    }

    /// Marks the button as selected.
    #[must_use]
    pub const fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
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

    /// Sets whether activating this (already selected) button clears
    /// the selection (WP-3/R2, Flutter `Radio.toggleable` per button).
    ///
    /// The group's `toggleable` flag is the group-wide default; this
    /// per-button flag enables mixed groups.
    #[must_use]
    pub const fn toggleable(mut self, toggleable: bool) -> Self {
        self.toggleable = toggleable;
        self
    }

    /// Sets the tap-target size (WP-3/X2). Without this call the
    /// spawn resolves `theme.material_tap_target_size`
    /// (WP-27-1/MAT-14).
    #[must_use]
    pub const fn tap_target_size(mut self, size: super::common::Md3TapTargetSize) -> Self {
        self.tap_target_size = Some(size);
        self
    }

    /// Sets an invisible accessibility label (`semanticLabel`, WP-3/SE1).
    #[must_use]
    pub fn semantic_label(mut self, label: impl Into<String>) -> Self {
        self.semantic_label = Some(label.into());
        self
    }

    /// Places the radio button in an external [`Md3RadioGroupState`] owner.
    ///
    /// Without this call the parent entity is the radio group, which matches
    /// the crate's standalone radio layout. A radio inside a
    /// [`Md3RadioListTile`](super::list_tiles::Md3RadioListTile) needs the
    /// list container as its group while the
    /// control itself lives inside the tile row.
    #[must_use]
    pub const fn group(mut self, group: Entity) -> Self {
        self.group = Some(group);
        self
    }

    /// Returns the option index of this button.
    #[must_use]
    pub const fn index(&self) -> usize {
        self.index
    }

    /// Spawns the radio button as a child of `parent`.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        // WP-24-5: effective theme = builder clone filled from
        // `Md3Theme.radio_theme`; the widget `fill_color` property
        // still wins per state at spawn and on group repaints.
        let theme_data = self
            .theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.radio_theme.as_ref());
        let scheme = theme.color_scheme();
        // Flutter's standalone `Radio` semantics always carry a checked
        // bool (`raw_radio.dart:225-227`): the selected option reports
        // toggled=true, every other option toggled=false, and every member
        // belongs to a mutually-exclusive group, so AT also receives an
        // explicit selected value per option (md-inputs WP-3/T13). (A
        // `RadioListTile` merges its tile's selected flag instead; that is
        // carried by the tile row meta, not the radio control.)
        let mut a11y = Md3A11yMeta::new(Md3A11yRole::RadioButton)
            .with_toggled(bool_toggled(self.selected))
            .with_mutually_exclusive();
        if self.disabled {
            a11y = a11y.with_disabled();
        }
        if let Some(semantic_label) = &self.semantic_label {
            a11y = a11y.with_label(semantic_label.clone());
        } else if let Some(label) = &self.label {
            a11y = a11y.with_label(label.clone());
        }
        // WP-27-1: themed spawn geometry (resolution in
        // `theme_methods`, split for the line limit).
        let theme_methods::ThemedRadioSpawn {
            tap_dp,
            dot_diameter,
            splash_radii,
            background_token,
            side_color_token,
            side_width_dp,
        } = theme_methods::themed_spawn(
            &theme_data,
            theme,
            self.tap_target_size,
            self.dot_diameter,
            self.disabled,
            self.selected,
        );
        // md-inputs WP-3/T31: a visible label gets a flex row measured by
        // Taffy; the group owner stays the host `parent` (the explicit
        // group marker below carries it, exactly like list-tile radios).
        let row_parent = spawn_labelled_toggle_row(commands, parent, theme, self.label.is_some());
        let group = self.group.unwrap_or(parent);

        // Flutter's bare `Radio` paints the M3 `overlayColor` as a
        // radial reaction centred on the ring (`radio.dart`,
        // `toggleable.dart`); the reaction disc below carries it
        // (see `reaction.rs`). The tab stop follows roving tabindex
        // (see the deferred `apply_roving_tabindex` pass below):
        // initially only a selected, enabled button is tabbable.
        let entity = spawn_toggle_root(
            commands,
            row_parent,
            ToggleRootSpec {
                node: Node {
                    width: Val::Px(tap_dp),
                    height: Val::Px(tap_dp),
                    // WP-27-1: a themed background paints inside the
                    // circular reaction area, not the square box.
                    border_radius: if background_token.is_some() {
                        BorderRadius::all(Val::Px(tap_dp / 2.0))
                    } else {
                        BorderRadius::ZERO
                    },
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..Node::default()
                },
                interaction: Md3InteractionState {
                    disabled: self.disabled,
                    selected: self.selected,
                    ..Md3InteractionState::new()
                },
                transition: Md3SelectionTransition::settled(
                    Md3SelectionTransitionKind::Radio,
                    f32::from(u8::from(self.selected)),
                ),
                reaction_splash_radius_dp: splash_radii[0],
                a11y,
                tabbable: self.selected && !self.disabled,
            },
            (
                Md3RadioButtonState {
                    index: self.index,
                    dot_diameter,
                },
                Md3RadioButtonGroup(group),
                Md3RadioButtonToggleable(self.toggleable),
                Md3RadioStyleProperties {
                    fill_color: self.fill_color,
                    theme_fill_color: theme_data.fill_color,
                    theme_overlay_color: theme_data.overlay_color,
                    theme_side_color: theme_data.side_color,
                },
                UiRadioButton,
                Md3TouchGestureState::default(),
            ),
        );

        // WP-27-1: the themed background colour rides the token
        // binding on the circular-clipped root box.
        if let Some(token) = background_token {
            commands.entity(entity).insert((
                ThemeBackgroundColor::new(token),
                BackgroundColor(scheme.color(token)),
            ));
        }
        if self.selected {
            commands.entity(entity).insert((Md3Selected, Checked));
        }
        if self.disabled {
            commands
                .entity(entity)
                .insert((InteractionDisabled, Md3Disabled));
        }

        theme_methods::spawn_radio_indicator(
            commands,
            entity,
            &scheme,
            self.fill_color.as_ref(),
            theme_data.fill_color.as_ref(),
            side_color_token,
            side_width_dp,
            dot_diameter,
            self.disabled,
            self.selected,
        );

        // Flutter's radial reaction disc (radius = the resolved splash
        // radius, 20 dp by default) centred on the ring, behind it;
        // the reaction system owns its paint (see `reaction.rs`).
        spawn_toggle_reaction_disc(
            commands,
            entity,
            splash_radii[0],
            Val::Percent(50.0),
            Val::Percent(50.0),
            UiRect::all(Val::Px(-splash_radii[0])),
            -1,
        );

        if let Some(label) = &self.label {
            spawn_selection_label(commands, row_parent, theme, label, self.disabled);
        }

        commands
            .entity(entity)
            .observe(on_radio_button_activated)
            .observe(on_radio_pointer_click)
            .observe(on_radio_focused_input)
            .observe(track_md3_pointer_press)
            .observe(track_md3_pointer_move);

        // Roving tabindex is a group property, but buttons spawn one at a
        // time: queue a pass that runs after this spawn batch lands and
        // leaves exactly one enabled button (the selected one, else the
        // first) as the group's tab stop.
        commands.queue(move |world: &mut World| {
            apply_roving_tabindex(world, group);
        });

        // Give the owning group the native radio-group widget and exactly one
        // observer for its selection events. The observer is attached lazily
        // because the group root is created by the caller, not by the builder.
        let spawn_selected = self.selected;
        let spawn_index = self.index;
        commands.queue(move |world: &mut World| {
            // A builder-selected button seeds an empty group selection (the
            // group state is the single source of truth the repaint sync
            // reads; without this the sync would strip this button's
            // `Checked` again). A selection the caller already seeded
            // always wins.
            if spawn_selected
                && let Some(mut state) = world.get_mut::<Md3RadioGroupState>(group)
                && state.selected_index.is_none()
            {
                let _ = state.select(spawn_index);
            }
            // Read the selection before borrowing the owner mutably: the
            // consensus marker starts at the value the group already carries.
            let selected_index = world
                .get::<Md3RadioGroupState>(group)
                .and_then(|state| state.selected_index);
            let group_disabled = world
                .get::<Md3RadioGroupState>(group)
                .is_some_and(|state| state.disabled);
            let Ok(mut owner) = world.get_entity_mut(group) else {
                return;
            };
            if owner.contains::<Md3RadioGroupBound>() {
                return;
            }
            if !owner.contains::<UiRadioGroup>() {
                owner.insert(UiRadioGroup);
            }
            if !owner.contains::<ControlledSync<Option<usize>>>() {
                owner.insert(adopted_radio_sync(selected_index));
            }
            // WP-3/SE1: the group owner is the RadioGroup a11y container
            // (Flutter `radio_group.dart:218-220`), unless the caller
            // already placed its own meta on the owner (list-tile rows).
            if !owner.contains::<Md3A11yMeta>() {
                let mut meta = Md3A11yMeta::new(Md3A11yRole::RadioGroup);
                if group_disabled {
                    meta = meta.with_disabled();
                }
                owner.insert(meta);
            }
            owner.insert(Md3RadioGroupBound);
            owner.observe(on_radio_group_value_changed);
        });

        entity
    }
}

/// Applies roving tabindex to every button of `group` in `world`.
///
/// Exactly one enabled button — the selected option, or the first enabled
/// option when nothing is selected — carries `TabIndex(0)` and a focus ring;
/// every sibling loses both. Runs deferred after each radio spawn (buttons
/// arrive one at a time, so only a queued pass sees the whole group) and is
/// re-applied by [`RadioVisuals::sync_group`] on every selection change.
fn apply_roving_tabindex(world: &mut World, group: Entity) {
    let selected_index = world
        .get::<Md3RadioGroupState>(group)
        .and_then(|state| state.selected_index);
    let mut buttons = world.query::<(
        Entity,
        &Md3RadioButtonState,
        Has<Md3Disabled>,
        Has<InteractionDisabled>,
        Option<&Md3RadioButtonGroup>,
    )>();
    let entries: Vec<(Entity, usize, bool)> = buttons
        .iter(world)
        .filter(|(_, _, _, _, marker)| marker.is_some_and(|marker| marker.0 == group))
        .map(|(entity, button, disabled, blocked, _)| (entity, button.index, disabled || blocked))
        .collect();
    drop(buttons);
    let target = roving_target(&entries, selected_index);
    for (entity, _, _) in entries {
        if Some(entity) == target && world.get::<TabIndex>(entity).is_some() {
            continue;
        }
        let Ok(mut entity_mut) = world.get_entity_mut(entity) else {
            continue;
        };
        if Some(entity) == target {
            entity_mut.insert((TabIndex(0), Md3FocusRing::new()));
        } else {
            entity_mut.remove::<(TabIndex, Md3FocusRing)>();
        }
    }
}

/// Resolves the roving-tabindex holder from `(entity, index, disabled)`
/// entries: the selected enabled button, else the lowest-index enabled one.
fn roving_target(
    entries: &[(Entity, usize, bool)],
    selected_index: Option<usize>,
) -> Option<Entity> {
    if let Some(selected) = selected_index
        && let Some((entity, _, _)) = entries
            .iter()
            .find(|(_, index, disabled)| *index == selected && !*disabled)
    {
        return Some(*entity);
    }
    entries
        .iter()
        .filter(|(_, _, disabled)| !*disabled)
        .min_by_key(|(_, index, _)| *index)
        .map(|(entity, _, _)| *entity)
}

/// Queries used to keep every rendered radio button in a group visually in
/// sync with the owning [`Md3RadioGroupState`].
#[derive(SystemParam)]
pub(in crate::components::selection) struct RadioVisuals<'w, 's> {
    pub(super) buttons: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3RadioButtonState,
            Has<Md3Disabled>,
            Has<InteractionDisabled>,
            Option<&'static Md3RadioButtonGroup>,
            Option<&'static Md3RadioStyleProperties>,
            Option<&'static Md3ListTileControlRow>,
        ),
    >,
    pub(super) children: Query<'w, 's, &'static Children>,
    pub(super) parents: Query<'w, 's, &'static ChildOf>,
    pub(super) interactions: Query<'w, 's, &'static Md3InteractionState>,
    /// Focus-highlight policy: pointer-acquired focus paints no
    /// focused fill variant (Flutter's `onShowFocusHighlight` gate).
    pub(super) focus_policy: Option<Res<'w, crate::core::a11y::Md3FocusRingPolicy>>,
    pub(super) a11ys: Query<'w, 's, &'static mut Md3A11yMeta>,
    pub(super) rings: Query<'w, 's, &'static mut BorderColor, With<Md3RadioRing>>,
    pub(super) dots: Query<'w, 's, &'static mut BackgroundColor, With<Md3RadioDot>>,
    pub(super) transitions: Query<'w, 's, &'static mut Md3SelectionTransition>,
    pub(super) tabs: Query<'w, 's, (), With<TabIndex>>,
    pub(super) toggleables: Query<'w, 's, &'static Md3RadioButtonToggleable>,
}

impl RadioVisuals<'_, '_> {
    /// Repaints every option of `owner` for the current group selection.
    ///
    /// Keeps the native [`Checked`] state, the MD3 selection markers, the
    /// interaction state, and the accessibility metadata in lockstep with the
    /// ring and dot visuals.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive group repaint: selection, disabled propagation, roving tabindex, and ring/dot colours"
    )]
    pub(super) fn sync_group(
        &mut self,
        owner: Entity,
        group: &Md3RadioGroupState,
        scheme: Option<&Md3ColorScheme>,
        commands: &mut Commands,
    ) {
        let mut entries: Vec<(Entity, usize, bool)> = Vec::new();
        for (child, radio, disabled, blocked, owner_marker, style, list_row) in &self.buttons {
            // A radio belongs to the group when its explicit group marker
            // matches, or – for the standalone layout – when the group is the
            // button's direct parent.
            let belongs = match owner_marker {
                Some(marker) => marker.0 == owner,
                None => self
                    .parents
                    .get(child)
                    .is_ok_and(|parent| parent.parent() == owner),
            };
            if !belongs {
                continue;
            }
            // WP-1/R2: a disabled group disables every button — colours,
            // tab stop, and a11y all follow the effective flag, not only
            // the per-button markers.
            let disabled = disabled || blocked || group.disabled;
            entries.push((child, radio.index, disabled));
            let selected = group.is_selected(radio.index);

            sync_toggle_disabled_marker(commands, child, disabled);
            // md-inputs WP-3/T12: snapshot the live root interaction
            // (hovered/focused/pressed preserved) for the fill/overlay
            // resolvers below; only the selected/disabled mirrors move.
            let live_interaction = {
                let current = self.interactions.get(child).ok().copied();
                let mut live = current.unwrap_or_else(Md3InteractionState::new);
                live.selected = selected;
                live.disabled = disabled;
                if current.is_some_and(|before| before != live) {
                    commands.entity(child).insert(live);
                }
                live
            };
            if let Ok(mut transition) = self.transitions.get_mut(child) {
                transition.retarget(f32::from(u8::from(selected)), RADIO_TOGGLE_SECS);
            }
            // The reaction disc resolves its overlay colours per frame
            // from the style properties (see `reaction.rs`).
            if let Ok(mut a11y) = self.a11ys.get_mut(child) {
                a11y.selected = false;
                // Group members are mutually exclusive (T13); the
                // explicit selected value rides on the interaction.
                a11y.mutually_exclusive = true;
                a11y.disabled = disabled;
                a11y.toggled = Some(bool_toggled(selected));
            }
            // WP-3/SE1: refresh the embedding list-tile row meta.
            if let Some(row) = list_row
                && let Ok(mut row_meta) = self.a11ys.get_mut(row.0)
            {
                row_meta.selected = false;
                row_meta.disabled = disabled;
                row_meta.toggled = Some(bool_toggled(selected));
            }
            if selected {
                commands.entity(child).insert((Md3Selected, Checked));
            } else {
                commands.entity(child).remove::<(Md3Selected, Checked)>();
            }

            // The fill resolves from the highlight-gated focused
            // flag (`highlighted_focus`); the stored flag stays raw.
            let paint_interaction = Md3InteractionState {
                focused: crate::core::a11y::highlighted_focus(
                    live_interaction.focused,
                    self.focus_policy.as_deref(),
                ),
                ..live_interaction
            };
            let border_token = radio_fill_token_for_state(
                selected,
                paint_interaction,
                style.and_then(|style| style.fill_color.as_ref()),
                style.and_then(|style| style.theme_fill_color.as_ref()),
            );
            // WP-27-1: the ring side colour (when themed) governs the
            // ring border only; the dot keeps the fill token below.
            let ring_token =
                theme_methods::themed_side_token(style, paint_interaction, border_token);
            let button_children: Vec<Entity> = self.children.get(child).map_or_else(
                |_| Vec::new(),
                |children| children.iter().copied().collect(),
            );
            for ring in button_children {
                let Ok(mut border) = self.rings.get_mut(ring) else {
                    continue;
                };
                // Signed-off groups never reach this system, but a disabled
                // option inside an enabled group must keep its 38 % disabled
                // ring when a sibling is selected
                // (`radio_defaults_m3.g.dart:20-40`).
                if disabled {
                    if let Some(scheme) = scheme {
                        *border = BorderColor::all(disabled_content_color(scheme));
                    }
                    commands.entity(ring).remove::<ThemeBorderColor>();
                } else {
                    if let Some(scheme) = scheme {
                        *border = BorderColor::all(scheme.color(ring_token));
                    }
                    commands
                        .entity(ring)
                        .insert(ThemeBorderColor::new(ring_token));
                }

                let dot_children: Vec<Entity> = self.children.get(ring).map_or_else(
                    |_| Vec::new(),
                    |children| children.iter().copied().collect(),
                );
                for dot in dot_children {
                    let Ok(mut background) = self.dots.get_mut(dot) else {
                        continue;
                    };
                    background.0 = if selected {
                        scheme.as_ref().map_or(Color::NONE, |scheme| {
                            if disabled {
                                disabled_content_color(scheme)
                            } else {
                                scheme.color(border_token)
                            }
                        })
                    } else {
                        Color::NONE
                    };
                    if selected && !disabled {
                        commands
                            .entity(dot)
                            .insert(ThemeBackgroundColor::new(border_token));
                    } else {
                        commands.entity(dot).remove::<ThemeBackgroundColor>();
                    }
                }
            }
        }
        // WP-3/SE1: keep the RadioGroup container meta's disabled flag
        // in step with the group when the owner carries that role.
        if let Ok(mut owner_meta) = self.a11ys.get_mut(owner)
            && owner_meta.role == Md3A11yRole::RadioGroup
        {
            owner_meta.disabled = group.disabled;
        }
        // Roving tabindex: only the selected (or first enabled) option is
        // the group's tab stop, so `Tab` enters the group once and arrows
        // move within it (see `on_radio_focused_input`).
        let target = roving_target(&entries, group.selected_index);
        for (entity, _, _) in entries {
            if Some(entity) == target {
                if !self.tabs.contains(entity) {
                    commands
                        .entity(entity)
                        .insert((TabIndex(0), Md3FocusRing::new()));
                }
            } else {
                commands.entity(entity).remove::<(TabIndex, Md3FocusRing)>();
            }
        }
    }
}

/// Selects the owning radio group from a semantic [`Activate`] event, repaints
/// every option, and emits [`Md3SelectionChanged`] (or
/// [`Md3RadioDeselected`] for a toggleable group) only when the value moved.
pub(super) fn on_radio_button_activated(
    activate: On<Activate>,
    buttons: Query<(
        &Md3RadioButtonState,
        Has<Md3Disabled>,
        Has<InteractionDisabled>,
        Option<&Md3RadioButtonGroup>,
        Option<&Md3RadioButtonToggleable>,
    )>,
    parents: Query<&ChildOf>,
    mut groups: Query<(
        &mut Md3RadioGroupState,
        Option<&mut ControlledSync<Option<usize>>>,
    )>,
    mut visuals: RadioVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let entity = activate.entity;
    let Ok((button, disabled, blocked, group_marker, button_toggleable)) = buttons.get(entity)
    else {
        return;
    };
    // A disabled option is not selectable, not even through the semantic
    // `Activate` event (M3 disabled radio buttons ignore activation,
    // `radio_defaults_m3.g.dart:20-40`).
    if disabled || blocked {
        return;
    }
    let index = button.index;
    let owner = if let Some(marker) = group_marker {
        marker.0
    } else {
        let Ok(parent) = parents.get(entity) else {
            return;
        };
        parent.parent()
    };
    let Ok((mut group, mut sync)) = groups.get_mut(owner) else {
        return;
    };

    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    apply_radio_activation(
        owner,
        index,
        button_toggleable.is_some_and(|toggleable| toggleable.0),
        &mut group,
        sync.as_deref_mut(),
        scheme.as_ref(),
        &mut visuals,
        &mut commands,
    );
}

/// Applies one radio activation and reports the resulting selection change.
///
/// A toggleable group clears its selection when the selected option is
/// activated again, so the helper emits either [`Md3SelectionChanged`] or
/// [`Md3RadioDeselected`] and repaints the group in both cases.
pub(super) fn apply_radio_activation(
    owner: Entity,
    index: usize,
    button_toggleable: bool,
    group: &mut Md3RadioGroupState,
    sync: Option<&mut ControlledSync<Option<usize>>>,
    scheme: Option<&Md3ColorScheme>,
    visuals: &mut RadioVisuals,
    commands: &mut Commands,
) {
    // Single source of truth: the group state flag. `activate` already
    // refuses a disabled group, but the direct `clear()` below bypassed
    // that check — and the per-button markers the callers gate on only
    // propagate in PostUpdate, so a group disabled this frame could
    // still be deselected through a toggleable button. Refuse every
    // user activation path here instead.
    if group.disabled {
        return;
    }
    // WP-3/R2: a per-button toggleable deselects even when the group
    // flag is off (mixed groups); the group flag alone keeps its
    // existing behaviour through `group.activate`.
    if group.is_selected(index) && button_toggleable && !group.toggleable {
        group.clear();
        if let Some(sync) = sync {
            sync.adopt(None);
        }
        commands.trigger(Md3RadioDeselected {
            entity: owner,
            index,
        });
        visuals.sync_group(owner, group, scheme, commands);
        return;
    }
    match group.activate(index) {
        Md3RadioActivation::Selected => {
            commands.trigger(Md3SelectionChanged {
                entity: owner,
                index,
            });
        }
        Md3RadioActivation::Deselected => {
            commands.trigger(Md3RadioDeselected {
                entity: owner,
                index,
            });
        }
        Md3RadioActivation::Unchanged => {
            // The own selection did not move, but it is still the consensus
            // (an intervening programmatic write may not have adopted yet).
            if let Some(sync) = sync {
                sync.adopt(group.selected_index);
            }
            return;
        }
    }
    // Own-side write: the repaint below mirrors the selection into every
    // button's `Checked`, so the resulting selection is the agreed value.
    if let Some(sync) = sync {
        sync.adopt(group.selected_index);
    }
    visuals.sync_group(owner, group, scheme, commands);
}

/// Toggles the selection off when a toggleable group's selected radio is
/// clicked again.
///
/// The native radio widget ignores a click on an already checked option
/// (`bevy_ui_widgets-0.20.1/src/radio.rs:207-214`), so `Radio.toggleable`
/// needs its own pointer path.
pub(super) fn on_radio_pointer_click(
    click: On<bevy::picking::events::PointerClick>,
    buttons: Query<(
        &Md3RadioButtonState,
        Has<Md3Disabled>,
        Has<InteractionDisabled>,
        Option<&Md3RadioButtonGroup>,
        Option<&Md3RadioButtonToggleable>,
    )>,
    parents: Query<&ChildOf>,
    mut groups: Query<(
        &mut Md3RadioGroupState,
        Option<&mut ControlledSync<Option<usize>>>,
    )>,
    mut visuals: RadioVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let Ok((button, disabled, blocked, group_marker, button_toggleable)) =
        buttons.get(click.entity)
    else {
        return;
    };
    if disabled || blocked {
        return;
    }
    let owner = if let Some(marker) = group_marker {
        marker.0
    } else {
        let Ok(parent) = parents.get(click.entity) else {
            return;
        };
        parent.parent()
    };
    let Ok((mut group, mut sync)) = groups.get_mut(owner) else {
        return;
    };
    let button_toggleable = button_toggleable.is_some_and(|toggleable| toggleable.0);
    if (!group.toggleable && !button_toggleable) || group.selected_index != Some(button.index) {
        return;
    }
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    apply_radio_activation(
        owner,
        button.index,
        button_toggleable,
        &mut group,
        sync.as_deref_mut(),
        scheme.as_ref(),
        &mut visuals,
        &mut commands,
    );
}

/// Selects the owning radio group from the native [`ValueChange<Entity>`]
/// emitted by [`UiRadioGroup`].
///
/// Bevy's radio widget does not mutate [`Checked`] itself, so this observer is
/// the single place that applies a native click or arrow-key selection.
pub(super) fn on_radio_group_value_changed(
    change: On<ValueChange<Entity>>,
    mut groups: Query<(
        &mut Md3RadioGroupState,
        Option<&mut ControlledSync<Option<usize>>>,
    )>,
    mut visuals: RadioVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let owner = change.source;
    let Ok((_, button, disabled, blocked, _, _, _)) = visuals.buttons.get(change.value) else {
        return;
    };
    // The native radio-group widget gates pointer and keyboard input on
    // `InteractionDisabled`, but a directly delivered `ValueChange<Entity>`
    // bypasses that gate; the crate therefore re-checks the option's own flags
    // before selecting (`radio.rs:200-228`, `radio_defaults_m3.g.dart:20-40`).
    if disabled || blocked {
        return;
    }
    let index = button.index;
    let Ok((mut group, mut sync)) = groups.get_mut(owner) else {
        return;
    };
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    // Three-way reconcile on the selected index: the payload, the own
    // selection, and the last agreed selection. A payload that still equals
    // the consensus while the own selection moved in the same frame is
    // stale — repaint the own selection and emit nothing instead of
    // reverting the intervening write. Groups without a marker (bound
    // before the bridge existed) keep the plain payload path.
    let native_selection = Some(index);
    let outcome = sync
        .as_deref_mut()
        .map(|sync| reconcile(Some(&native_selection), &group.selected_index, sync));
    if outcome.is_some_and(|outcome| outcome.is_own()) {
        visuals.sync_group(owner, &group, scheme.as_ref(), &mut commands);
        return;
    }
    let button_toggleable = visuals
        .toggleables
        .get(change.value)
        .is_ok_and(|toggleable| toggleable.0);
    apply_radio_activation(
        owner,
        index,
        button_toggleable,
        &mut group,
        sync.as_deref_mut(),
        scheme.as_ref(),
        &mut visuals,
        &mut commands,
    );
}

/// Moves a radio group's selection (and focus) from a per-button arrow key.
///
/// Bevy's native `radio_group_on_key_input` only reacts when the *group*
/// entity is focused, but roving tabindex leaves focus on the individual
/// button, so each button observes its own [`FocusedInput`]: arrow keys
/// select the next/previous enabled sibling (wrapping at both ends,
/// mirroring the native group handler) and move keyboard focus to it.
/// Like Flutter's `RadioGroup` shortcuts (`widgets/radio_group.dart`
/// maps Right/Down to next and Left/Up to previous unconditionally),
/// horizontal arrows step through reading order in both directions:
/// in RTL reading order starts at the right, so Right still advances
/// to the next option (#368).
pub(super) fn on_radio_focused_input(
    mut input: On<FocusedInput<KeyboardInput>>,
    mut visuals: RadioVisuals,
    mut groups: Query<(
        &mut Md3RadioGroupState,
        Option<&mut ControlledSync<Option<usize>>>,
    )>,
    focus: Option<ResMut<InputFocus>>,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let event = &input.event().input;
    if event.state != ButtonState::Pressed || event.repeat {
        return;
    }
    let forward = match event.key_code {
        KeyCode::ArrowDown | KeyCode::ArrowRight => true,
        KeyCode::ArrowUp | KeyCode::ArrowLeft => false,
        _ => return,
    };
    input.propagate(false);
    let entity = input.focused_entity;

    // Collect the group members (entity, index, disabled) in index order.
    let Ok((owner_marker, current_index)) = visuals
        .buttons
        .get(entity)
        .map(|(_, button, _, _, marker, _, _)| (marker.copied(), button.index))
    else {
        return;
    };
    let owner = match owner_marker {
        Some(marker) => marker.0,
        None => match visuals.parents.get(entity) {
            Ok(parent) => parent.parent(),
            Err(_) => return,
        },
    };
    let mut entries: Vec<(Entity, usize, bool)> = Vec::new();
    for (child, radio, disabled, blocked, marker, _style, _row) in &visuals.buttons {
        let belongs = match marker {
            Some(marker) => marker.0 == owner,
            None => visuals
                .parents
                .get(child)
                .is_ok_and(|parent| parent.parent() == owner),
        };
        if belongs {
            entries.push((child, radio.index, disabled || blocked));
        }
    }
    entries.sort_by_key(|(_, index, _)| *index);
    if !entries.iter().any(|(_, index, _)| *index == current_index) {
        return;
    }
    let enabled: Vec<(Entity, usize)> = entries
        .iter()
        .filter(|(_, _, disabled)| !*disabled)
        .map(|(entity, index, _)| (*entity, *index))
        .collect();
    let Some(enabled_position) = enabled
        .iter()
        .position(|(candidate, _)| *candidate == entity)
    else {
        return;
    };
    if enabled.len() <= 1 {
        return;
    }
    let next_position = if forward {
        (enabled_position + 1) % enabled.len()
    } else {
        (enabled_position + enabled.len() - 1) % enabled.len()
    };
    let (target_entity, target_index) = enabled[next_position];

    let Ok((mut group, mut sync)) = groups.get_mut(owner) else {
        return;
    };
    if group.disabled {
        return;
    }
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    apply_radio_activation(
        owner,
        target_index,
        false,
        &mut group,
        sync.as_deref_mut(),
        scheme.as_ref(),
        &mut visuals,
        &mut commands,
    );
    if let Some(mut focus) = focus {
        focus.set(target_entity, FocusCause::Navigated);
    }
}

/// Repaints radio groups whose [`Md3RadioGroupState`] was mutated directly,
/// and on per-button live interaction changes (md-inputs WP-3/T12:
/// hover/focus/press repaints that button's fill/overlay tokens).
///
/// Registered by [`Md3SelectionPlugin`][super::super::Md3SelectionPlugin]; activation writes
/// land here too, so the repaint stays idempotent and event-free (the
/// activation observers own [`Md3SelectionChanged`]).
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered by selection/runtime.rs through the pub(in crate::components::selection) re-export in the private toggles module (toggles/mod.rs); pub(crate) on the definition keeps the effective ceiling at that re-export, pub would expose the system in the public API"
)]
pub(crate) fn sync_radio_group_state_system(
    mut visuals: RadioVisuals,
    changed: Query<(Entity, &Md3RadioGroupState), Changed<Md3RadioGroupState>>,
    interaction_changed: Query<
        (Entity, Option<&Md3RadioButtonGroup>, &ChildOf),
        (Changed<Md3InteractionState>, With<Md3RadioButtonState>),
    >,
    focused_buttons: Query<
        (Option<&Md3RadioButtonGroup>, &ChildOf, &Md3InteractionState),
        With<Md3RadioButtonState>,
    >,
    groups: Query<(Entity, &Md3RadioGroupState)>,
    mut syncs: Query<&mut ControlledSync<Option<usize>>>,
    theme: Option<Res<Md3Theme>>,
    policy: Option<Res<crate::core::a11y::Md3FocusRingPolicy>>,
    mut last_highlight: bevy::ecs::system::Local<Option<bool>>,
    mut commands: Commands,
) {
    // A disabled repaint writes fixed colours and drops the theme
    // bindings, so a theme change must repaint every group too
    // (issue #29); the chip sync tracks the theme the same way.
    let theme_dirty = theme.as_ref().is_some_and(DetectChanges::is_changed);
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    let pending: Vec<(Entity, Md3RadioGroupState)> = if theme_dirty {
        groups
            .iter()
            .map(|(entity, group)| (entity, group.clone()))
            .collect()
    } else {
        changed
            .iter()
            .map(|(entity, group)| (entity, group.clone()))
            .collect()
    };
    let mut repainted: Vec<Entity> = Vec::new();
    for (entity, group) in pending {
        // Own-side write: the repaint below mirrors the selection into every
        // button's `Checked`, so it becomes the agreed value.
        if let Ok(mut sync) = syncs.get_mut(entity) {
            sync.adopt(group.selected_index);
        }
        repainted.push(entity);
        visuals.sync_group(entity, &group, scheme.as_ref(), &mut commands);
    }
    // Interaction-only repaints: resolve each changed button to its group
    // owner (explicit marker, else direct parent — the standalone layout)
    // and repaint that group once.
    let mut owners: Vec<Entity> = Vec::new();
    for (_, marker, parent) in &interaction_changed {
        let owner = marker.map_or_else(|| parent.parent(), |marker| marker.0);
        if !repainted.contains(&owner) && !owners.contains(&owner) {
            owners.push(owner);
        }
    }
    // A highlight-mode flip repaints only the focused button's group
    // (its ring/dot read the gated flag); value-compared because the
    // press observer rewrites the policy every press.
    let highlight_shown = crate::core::a11y::focus_highlight_shown(policy.as_deref());
    let highlight_flipped = last_highlight.is_some_and(|shown| shown != highlight_shown);
    *last_highlight = Some(highlight_shown);
    if highlight_flipped {
        for (marker, parent, interaction) in &focused_buttons {
            if !interaction.focused {
                continue;
            }
            let owner = marker.map_or_else(|| parent.parent(), |marker| marker.0);
            if !repainted.contains(&owner) && !owners.contains(&owner) {
                owners.push(owner);
            }
        }
    }
    for owner in owners {
        if let Ok((_, group)) = groups.get(owner) {
            let group = group.clone();
            visuals.sync_group(owner, &group, scheme.as_ref(), &mut commands);
        }
    }
}

/// Spawns a radio button.
#[must_use]
pub fn md_radio_button(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    index: usize,
    selected: bool,
) -> Entity {
    Md3RadioButton::new(index)
        .selected(selected)
        .spawn(commands, parent, theme)
}
