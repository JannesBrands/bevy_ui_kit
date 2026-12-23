//! `Md3Autocomplete`: text field plus filtered options pane
//! (md-inputs WP-12/AC1+AC2).
//!
//! Flutter's `Autocomplete`/`RawAutocomplete` model on the crate's
//! `Md3TextField`: typing recomputes the visible options through a
//! synchronous `options_builder` (default case-insensitive contains).
//!
//! Arrow/Page/Ctrl navigation moves the highlight without wrapping, Escape
//! closes only the pane, and Enter (or a row tap) writes the chosen option
//! back into the field, fires [`Md3AutocompleteSelected`], and suppresses the
//! requery that the write-back would otherwise trigger.
//!
//! Generic option types and async builders stay a documented follow-up
//! (WP-12); options are display strings and `display_string_for_option` is
//! the identity.
//!
//! WP-18/F-04: the pane is an upstream `ListBox` and its rows are
//! `ListItem`s (see `listbox_bridge` for the adoption boundary, the a11y
//! writer decision, and why keyboard ownership stays with the Md3 state
//! machine).
//!
//! Rows are no longer tab stops or buttons — Flutter excludes the options
//! overlay from Tab traversal — and a row click commits through upstream's
//! `ValueChange`/`ReselectListRow` events instead of a per-row `Activate`
//! observer.

use super::Md3TextField;
use super::autocomplete_state::{
    AutocompleteNavKey, AutocompleteNavOutcome, Md3AutocompleteDirection, Md3AutocompleteState,
    default_autocomplete_options_builder,
};
use super::text_state::Md3TextFieldState;
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::events::Md3TextChanged;
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use crate::foundations::typography::TypeScaleToken;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input::ButtonInput;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::FocusedInput;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{Color, EntityEvent};
use bevy::ui::{
    AlignItems, BackgroundColor, Display, FlexDirection, Node, Overflow, PositionType, Selected,
    UiRect, Val,
};
use bevy::ui_widgets::{ActiveDescendant, ListBox, ListItem};
use bevy_ui_foundation::SemanticsProperties;

/// Height of one options-pane row in dp.
const AUTOCOMPLETE_ROW_DP: f32 = 48.0;

/// Emitted when an autocomplete option is selected (WP-12/AC1):
/// the chosen option's index into the builder's `options` list and
/// its display text.
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct Md3AutocompleteSelected {
    /// The autocomplete root entity.
    pub entity: Entity,
    /// Index of the chosen option in the full options list.
    pub index: usize,
    /// Display text written back into the field.
    pub text: String,
}

/// Links the inner text field entity back to its autocomplete root.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the owner marker is crate-internal navigation wiring since WP-26-9 bundled it into the keyboard access param; pub(crate) states that intent despite the private module"
)]
pub(crate) struct Md3AutocompleteOwner {
    pub(super) root: Entity,
}

/// One row of the options pane.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3AutocompleteOption {
    /// Owning autocomplete root.
    pub(super) root: Entity,
    /// *Position* within the filtered list (highlight identity).
    pub(super) position: usize,
    /// Index into the full options list.
    pub(super) option_index: usize,
}

/// Builder for a Material Design 3 autocomplete (WP-12/AC1).
#[derive(Debug, Clone)]
pub struct Md3Autocomplete {
    label: String,
    hint: Option<String>,
    options: Vec<String>,
    options_builder: fn(&str, &[String]) -> Vec<usize>,
    options_max_height: f32,
    open_direction: Md3AutocompleteDirection,
}

impl Default for Md3Autocomplete {
    fn default() -> Self {
        Self::new("")
    }
}

impl Md3Autocomplete {
    /// Creates an autocomplete whose inner field floats `label`.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            hint: None,
            options: Vec::new(),
            options_builder: default_autocomplete_options_builder,
            options_max_height: 200.0,
            open_direction: Md3AutocompleteDirection::Down,
        }
    }

    /// Sets the placeholder (hint) text of the inner field.
    #[must_use]
    pub fn hint(mut self, text: impl Into<String>) -> Self {
        self.hint = Some(text.into());
        self
    }

    /// Sets the full option list (display strings).
    #[must_use]
    pub fn options(mut self, options: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.options = options.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the synchronous options builder mapping query + options
    /// to the filtered indices (WP-12/AC1; default: case-insensitive
    /// contains via [`default_autocomplete_options_builder`]).
    #[must_use]
    pub const fn options_builder(mut self, builder: fn(&str, &[String]) -> Vec<usize>) -> Self {
        self.options_builder = builder;
        self
    }

    /// Caps the options pane height in dp (default 200).
    #[must_use]
    pub const fn options_max_height(mut self, height_dp: f32) -> Self {
        if height_dp.is_finite() && height_dp > 0.0 {
            self.options_max_height = height_dp;
        }
        self
    }

    /// Sets the direction the pane opens toward (default down).
    #[must_use]
    pub const fn open_direction(mut self, direction: Md3AutocompleteDirection) -> Self {
        self.open_direction = direction;
        self
    }

    /// Spawns the autocomplete as a child of `parent` and returns
    /// the root entity (the state component lives there).
    #[must_use]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        let scheme = theme.color_scheme();
        let root = commands
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    ..Node::default()
                },
                ChildOf(parent),
            ))
            .id();

        // Inner text field (WP-4 shell; label/hint passthrough).
        let mut builder = Md3TextField::new(self.label.clone());
        if let Some(hint) = &self.hint {
            builder = builder.placeholder(hint.clone());
        }
        let mut field_entity = Entity::PLACEHOLDER;
        commands.entity(root).with_children(|child| {
            field_entity = builder.spawn(child, theme);
        });

        // Options pane: overlay sibling anchored to the root, with a
        // rows container the scroll-to-highlight margin trick shifts.
        let (pane_top, pane_bottom) = match self.open_direction {
            Md3AutocompleteDirection::Down => (Val::Percent(100.0), Val::Auto),
            Md3AutocompleteDirection::Up => (Val::Auto, Val::Percent(100.0)),
        };
        let pane = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: pane_top,
                    bottom: pane_bottom,
                    left: Val::Px(0.0),
                    width: Val::Percent(100.0),
                    max_height: Val::Px(self.options_max_height),
                    flex_direction: FlexDirection::Column,
                    overflow: Overflow::clip(),
                    display: Display::None,
                    border_radius: bevy::ui::BorderRadius::all(Val::Px(8.0)),
                    ..Node::default()
                },
                BackgroundColor(scheme.color(SemanticToken::SurfaceContainer)),
                ThemeBackgroundColor::new(SemanticToken::SurfaceContainer),
                // WP-18/F-04: the pane is the upstream ListBox (its
                // `#[require(ActiveDescendant)]` and ListBox-role
                // node come with the marker). The foundation
                // properties below pin the a11y writer: the
                // foundation sync publishes `Role::ListBox`, the
                // same role the required node starts with (see
                // `listbox_bridge`).
                ListBox,
                SemanticsProperties::new(accesskit::Role::ListBox),
                ChildOf(root),
            ))
            .id();
        commands
            .entity(pane)
            .observe(super::listbox_bridge::on_autocomplete_listbox_value_change)
            .observe(super::listbox_bridge::on_autocomplete_listbox_reselect);
        let rows_container = commands
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    ..Node::default()
                },
                ChildOf(pane),
            ))
            .id();

        commands.entity(root).insert(Md3AutocompleteState {
            options: self.options,
            filtered_indices: Vec::new(),
            highlighted: None,
            is_open: false,
            suppress_requery: false,
            open_direction: self.open_direction,
            options_max_height: self.options_max_height,
            query: String::new(),
            field: field_entity,
            pane,
            rows_container,
            options_builder: self.options_builder,
            rows_dirty: true,
        });
        commands
            .entity(field_entity)
            .insert(Md3AutocompleteOwner { root })
            .observe(on_autocomplete_text_changed)
            .observe(on_autocomplete_key);
        root
    }
}

/// Applies a chosen option: writes its text into the field (with
/// requery suppression), closes the pane, and fires the event.
pub(super) fn apply_autocomplete_selection(
    root: Entity,
    option_index: usize,
    states: &mut Query<&mut Md3AutocompleteState>,
    fields: &mut Query<&mut Md3TextFieldState>,
    commands: &mut Commands,
) {
    let Ok(mut state) = states.get_mut(root) else {
        return;
    };
    let field = state.field;
    let Ok(mut field_state) = fields.get_mut(field) else {
        return;
    };
    apply_autocomplete_selection_to(
        root,
        field,
        option_index,
        &mut state,
        &mut field_state,
        commands,
    );
}

/// Resolved-references core of [`apply_autocomplete_selection`].
///
/// Shared by the row/observer paths and the native keyboard delegation
/// (WP-10/A-04), where the caller already holds both states.
fn apply_autocomplete_selection_to(
    root: Entity,
    field: Entity,
    option_index: usize,
    state: &mut Md3AutocompleteState,
    field_state: &mut Md3TextFieldState,
    commands: &mut Commands,
) {
    let Some(text) = state.options.get(option_index).cloned() else {
        return;
    };
    state.is_open = false;
    state.query.clone_from(&text);
    state.rows_dirty = true;
    // Suppress only a change event that is really coming: an unchanged text
    // emits none, and a flag left armed would swallow the next user input.
    if let Some(changed) = field_state.set_value(field, text.clone()) {
        state.suppress_requery = true;
        commands.trigger(changed);
    }
    commands.trigger(Md3AutocompleteSelected {
        entity: root,
        index: option_index,
        text,
    });
}

/// Applies one navigation key to resolved states and reports whether the
/// autocomplete owned it (anything but `Ignored`).
///
/// Shared by the `FocusedInput` observer (headless + bubbling keys) and the
/// native-mode keyboard delegation for the arrow keys the upstream editor
/// consumes before they can bubble (WP-10/A-04 step 5).
pub(super) fn handle_autocomplete_nav_key(
    root: Entity,
    field: Entity,
    key: AutocompleteNavKey,
    state: &mut Md3AutocompleteState,
    field_state: &mut Md3TextFieldState,
    commands: &mut Commands,
) -> bool {
    match state.handle_nav_key(key) {
        AutocompleteNavOutcome::Ignored => false,
        AutocompleteNavOutcome::SubmitQuery => {
            commands.trigger(crate::core::events::Md3TextSubmitted {
                entity: field,
                value: state.query.clone(),
            });
            true
        }
        AutocompleteNavOutcome::Selected(index) => {
            apply_autocomplete_selection_to(root, field, index, state, field_state, commands);
            true
        }
        AutocompleteNavOutcome::Opened
        | AutocompleteNavOutcome::Moved
        | AutocompleteNavOutcome::Closed => true,
    }
}

/// Recomputes the filter from a field text change (WP-12/AC2),
/// unless the change is a selection write-back (suppressed once).
pub(super) fn on_autocomplete_text_changed(
    event: On<Md3TextChanged>,
    owners: Query<&Md3AutocompleteOwner>,
    fields: Query<&Md3TextFieldState>,
    mut states: Query<&mut Md3AutocompleteState>,
) {
    let Ok(owner) = owners.get(event.entity) else {
        return;
    };
    let root = owner.root;
    let focused = fields.get(event.entity).is_ok_and(|state| state.focused);
    let Ok(mut state) = states.get_mut(root) else {
        return;
    };
    if state.suppress_requery {
        state.suppress_requery = false;
        return;
    }
    state.recompute(&event.value);
    if !focused {
        state.is_open = false;
    }
}

/// Drives pane navigation from the field's focused keyboard input
/// (WP-12/AC2).
///
/// Arrows/Page/Ctrl move the highlight, Escape closes only the pane, and
/// Enter selects or submits the query.
pub(super) fn on_autocomplete_key(
    mut input: On<FocusedInput<KeyboardInput>>,
    owners: Query<&Md3AutocompleteOwner>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mut states: Query<&mut Md3AutocompleteState>,
    mut fields: Query<&mut Md3TextFieldState>,
    mut commands: Commands,
) {
    let Ok(owner) = owners.get(input.focused_entity) else {
        return;
    };
    let root = owner.root;
    let event = &input.event().input;
    if event.state != bevy::input::ButtonState::Pressed || event.repeat {
        return;
    }
    let ctrl = keys.is_some_and(|keys| {
        keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight)
    });
    let key = match event.key_code {
        KeyCode::ArrowDown if ctrl => AutocompleteNavKey::CtrlDown,
        KeyCode::ArrowDown => AutocompleteNavKey::Down,
        KeyCode::ArrowUp if ctrl => AutocompleteNavKey::CtrlUp,
        KeyCode::ArrowUp => AutocompleteNavKey::Up,
        KeyCode::PageDown => AutocompleteNavKey::PageDown,
        KeyCode::PageUp => AutocompleteNavKey::PageUp,
        // WP-18/F-04: Home/End jump while the pane is open (the
        // state machine ignores them while closed, leaving caret
        // Home/End to the editor).
        KeyCode::Home => AutocompleteNavKey::Home,
        KeyCode::End => AutocompleteNavKey::End,
        KeyCode::Enter | KeyCode::NumpadEnter => AutocompleteNavKey::Enter,
        KeyCode::Escape => AutocompleteNavKey::Escape,
        _ => return,
    };
    let Ok(mut state) = states.get_mut(root) else {
        return;
    };
    let field = state.field;
    let Ok(mut field_state) = fields.get_mut(field) else {
        return;
    };
    if handle_autocomplete_nav_key(
        root,
        field,
        key,
        &mut state,
        &mut field_state,
        &mut commands,
    ) {
        input.propagate(false);
    }
}

/// Spawns one option row of the pane as a `ListItem` child of `container`.
///
/// The row shows `text`, paints the highlight background and selected a11y
/// state when `highlighted` is set, and carries the position/option index
/// used by the frame sync.
fn spawn_autocomplete_row(
    commands: &mut Commands,
    container: Entity,
    theme: &Md3Theme,
    root: Entity,
    position: usize,
    option_index: usize,
    text: &str,
    highlighted: bool,
) {
    let scheme = theme.color_scheme();
    let background = if highlighted {
        scheme.color(SemanticToken::PrimaryContainer)
    } else {
        Color::NONE
    };
    // WP-18/F-04: a ListItem row, not a button — Flutter excludes
    // the options overlay from Tab traversal (`ExcludeFocus`, see
    // `listbox_bridge`), so the row carries no `TabIndex` and no
    // focus ring; the text field keeps focus and owns the arrows.
    // `ListItem` requires `Selectable` (and its ListItem-role
    // node); `Selected` is mirrored onto the highlighted row here
    // and by the frame sync afterwards.
    let mut a11y = Md3A11yMeta::new(Md3A11yRole::ListItem)
        .with_label(text.to_owned())
        .with_mutually_exclusive();
    if highlighted {
        a11y = a11y.with_selected();
    }
    let row = commands
        .spawn((
            ListItem,
            Md3AutocompleteOption {
                root,
                position,
                option_index,
            },
            PickingInteraction::default(),
            crate::core::interaction::Md3InteractionState {
                selected: highlighted,
                ..crate::core::interaction::Md3InteractionState::new()
            },
            a11y,
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(AUTOCOMPLETE_ROW_DP),
                flex_shrink: 0.0,
                align_items: AlignItems::Center,
                padding: UiRect::horizontal(Val::Px(12.0)),
                ..Node::default()
            },
            BackgroundColor(background),
            ChildOf(container),
        ))
        .id();
    if highlighted {
        commands.entity(row).insert((
            ThemeBackgroundColor::new(SemanticToken::PrimaryContainer),
            Selected,
        ));
    }
    commands.entity(row).with_children(|child| {
        crate::components::containment::spawn_text(
            child,
            theme,
            text,
            if highlighted {
                SemanticToken::OnPrimaryContainer
            } else {
                SemanticToken::OnSurface
            },
            TypeScaleToken::BodyLarge,
        );
    });
}

/// Rebuilds the rows of every dirty pane.
///
/// The old rows are despawned, the pane's `ActiveDescendant` is cleared while
/// they are gone, and the filtered rows are spawned.
///
/// Returns, per rebuilt root, the rows whose despawn is queued. The caller's
/// paint pass (same system, commands not yet applied) must not write
/// `Selected` or an `ActiveDescendant` onto them; the rebuilt rows settle next
/// frame.
fn rebuild_dirty_pane_rows(
    theme: Option<&Md3Theme>,
    pending: Vec<(Entity, Md3AutocompleteState, Vec<Entity>)>,
    children_of_pane: &Query<&Children>,
    active_descendants: &Query<&ActiveDescendant>,
    commands: &mut Commands,
) -> Vec<(Entity, Vec<Entity>)> {
    let mut rebuilt: Vec<(Entity, Vec<Entity>)> = Vec::new();
    for (root, state, _) in pending {
        if let Some(theme) = theme
            && let Ok(pane_children) = children_of_pane.get(state.pane)
            && let Some(container) = pane_children.iter().next().copied()
        {
            let mut old_rows: Vec<Entity> = Vec::new();
            if let Ok(rows_children) = children_of_pane.get(container) {
                old_rows = rows_children.iter().copied().collect();
                for child in &old_rows {
                    commands.entity(*child).despawn();
                }
            }
            if !old_rows.is_empty()
                && active_descendants
                    .get(state.pane)
                    .is_ok_and(|current| current.0.is_some())
            {
                commands.entity(state.pane).insert(ActiveDescendant(None));
            }
            rebuilt.push((root, old_rows));
            for (position, option_index) in state.filtered_indices.iter().enumerate() {
                let Some(text) = state.options.get(*option_index) else {
                    continue;
                };
                spawn_autocomplete_row(
                    commands,
                    container,
                    theme,
                    root,
                    position,
                    *option_index,
                    text,
                    state.highlighted == Some(position),
                );
            }
        }
    }
    rebuilt
}

/// Frame sync: rebuilds dirty pane rows, paints the highlight with the
/// negative-margin scroll trick, and gates pane visibility on field focus
/// (WP-12/AC2).
///
/// WP-18/F-04: the same pass is the single writer mirroring the highlight
/// onto the upstream `ListBox` model — `Selected` on the highlighted row and
/// `ActiveDescendant` on the pane (see `listbox_bridge`).
#[allow(
    clippy::too_many_lines,
    reason = "cohesive autocomplete frame sync: pane visibility gating, dirty-row rebuild, highlight painting and the ListBox ActiveDescendant mirroring share one pass over the pane/row/field queries"
)]
pub(super) fn sync_autocomplete_system(
    theme: Option<Res<Md3Theme>>,
    mut states: Query<(Entity, &mut Md3AutocompleteState)>,
    fields: Query<&Md3TextFieldState>,
    mut panes: Query<&mut Node>,
    mut rows: Query<
        (
            Entity,
            &Md3AutocompleteOption,
            &mut BackgroundColor,
            &mut crate::core::interaction::Md3InteractionState,
            &mut Md3A11yMeta,
            bevy::ecs::query::Has<Selected>,
        ),
        With<Md3AutocompleteOption>,
    >,
    active_descendants: Query<&ActiveDescendant>,
    children_of_pane: Query<&Children>,
    mut commands: Commands,
) {
    let theme_ref = theme.as_deref();
    let mut pending: Vec<(Entity, Md3AutocompleteState, Vec<Entity>)> = Vec::new();
    for (root, mut state) in &mut states {
        let focused = fields.get(state.field).is_ok_and(|field| field.focused);
        let visible = focused && state.is_open && !state.filtered_indices.is_empty();
        if let Ok(mut pane_node) = panes.get_mut(state.pane) {
            let display = if visible {
                Display::Flex
            } else {
                Display::None
            };
            if pane_node.display != display {
                pane_node.display = display;
            }
        }
        if state.rows_dirty {
            pending.push((root, (*state).clone(), Vec::new()));
            state.rows_dirty = false;
        }
    }
    let rebuilt = rebuild_dirty_pane_rows(
        theme_ref,
        pending,
        &children_of_pane,
        &active_descendants,
        &mut commands,
    );
    // Highlight paint + scroll-to-highlight margin trick. Rows are
    // visited once: the per-root highlight/despawn data is folded into
    // lookup maps keyed by the row's owning root instead of rescanning
    // every row for every root, and every write is equality-guarded so
    // an unchanged frame dirties nothing.
    let mut highlighted_by_root: std::collections::HashMap<
        Entity,
        (Option<usize>, f32, Entity, Entity, bool, Vec<Entity>),
    > = std::collections::HashMap::new();
    for (root, state) in states.iter() {
        let was_rebuilt = rebuilt
            .iter()
            .any(|(rebuilt_root, _)| *rebuilt_root == root);
        let despawned = rebuilt
            .iter()
            .find(|(rebuilt_root, _)| *rebuilt_root == root)
            .map_or_else(Vec::new, |(_, old_rows)| old_rows.clone());
        highlighted_by_root.insert(
            root,
            (
                state.highlighted,
                state.options_max_height,
                state.rows_container,
                state.pane,
                was_rebuilt,
                despawned,
            ),
        );
    }
    let mut active_row_by_root: std::collections::HashMap<Entity, Option<Entity>> =
        std::collections::HashMap::new();
    for (row_entity, row_marker, mut background, mut interaction, mut a11y, has_selected) in
        &mut rows
    {
        let Some((highlighted, .., despawned)) = highlighted_by_root.get(&row_marker.root) else {
            continue;
        };
        if despawned.contains(&row_entity) {
            continue;
        }
        let active = *highlighted == Some(row_marker.position);
        if interaction.selected != active {
            interaction.selected = active;
        }
        if a11y.selected != active {
            a11y.selected = active;
        }
        // WP-18/F-04: mirror the highlight onto the upstream
        // selection model (presence-checked, like the paint).
        if active {
            active_row_by_root.insert(row_marker.root, Some(row_entity));
            if !has_selected {
                commands.entity(row_entity).insert(Selected);
            }
        } else if has_selected {
            commands.entity(row_entity).remove::<Selected>();
        }
        let expected_background = if active {
            theme_ref.map(|theme| theme.color_scheme().color(SemanticToken::PrimaryContainer))
        } else {
            Some(Color::NONE)
        };
        if let Some(expected_background) = expected_background
            && background.0 != expected_background
        {
            background.0 = expected_background;
        }
    }
    for (root, (highlighted, max_height, container, pane, was_rebuilt, _despawned)) in
        &highlighted_by_root
    {
        let active_row = active_row_by_root.get(root).copied().flatten();
        // `ActiveDescendant` is immutable: mirror by inserting a
        // fresh value, and only when it actually changed (the
        // upstream click path also writes it transiently; this
        // state-derived write wins from the next frame on). A root
        // rebuilt this run already had the descendant cleared above
        // and settles next frame.
        if !was_rebuilt
            && let Ok(current) = active_descendants.get(*pane)
            && current.0 != active_row
        {
            commands.entity(*pane).insert(ActiveDescendant(active_row));
        }
        let visible_rows = usize::try_from(crate::f32_to_i32(
            (max_height / AUTOCOMPLETE_ROW_DP).floor().max(1.0),
        ))
        .unwrap_or(1);
        let margin_top = match *highlighted {
            Some(position) if position >= visible_rows => {
                -(crate::usize_to_f32(position - visible_rows + 1) * AUTOCOMPLETE_ROW_DP)
            }
            _ => 0.0,
        };
        if let Ok(mut node) = panes.get_mut(*container) {
            let margin = UiRect::top(Val::Px(margin_top));
            if node.margin != margin {
                node.margin = margin;
            }
        }
    }
}
