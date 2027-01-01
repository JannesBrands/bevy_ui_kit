//! Search view content: the panel slot plan, the heading/row spawns,
//! the suggestion commit observers, and the row-focus capture and
//! restore.
//!
//! Split out of `search_bar.rs` (the builder + bar shell) to keep both
//! files under the line limit; `search_bar` re-exports these items so
//! the animation sync and the panel keep importing them from there.

use bevy::color::{Alpha, Color};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::observer::On;
use bevy::ecs::query::{With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query};
use bevy::ecs::world::{DeferredWorld, World};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::events::PointerClick;
use bevy::picking::hover::PickingInteraction;
use bevy::text::{FontSize, TextColor, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{AlignItems, BackgroundColor, BorderRadius, Node, Val};
use bevy::ui_widgets::Button as UiWidgetButton;

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::events::Activate;
use crate::core::states::Md3Disabled;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::theme::{ThemeBackgroundColor, ThemeColorAlpha, ThemeTextColor};

use crate::foundations::state_layer::srgb_matched_alpha;

use super::markers::{
    Md3SearchBarContainer, Md3SearchBarHoverLayer, Md3SearchBarOverlayColor,
    Md3SearchSuggestionButton, Md3SearchViewHeading,
};
use super::search_state::{Md3SearchItem, Md3SearchState};

/// Bundled search-bar hover access for the visual sync: the hover
/// layer paint rides one system parameter so
/// `sync_text_field_visuals_system` (in `visual_sync`) stays within
/// Bevy's 16-parameter limit.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct SearchHoverAccess<'w, 's> {
    /// Hover overlay layers of search bars.
    pub(super) layers: Query<
        'w,
        's,
        (
            &'static mut BackgroundColor,
            &'static Md3SearchBarHoverLayer,
        ),
        (With<Md3SearchBarHoverLayer>, Without<Md3SearchBarContainer>),
    >,
    /// Bar containers with their painted fill and themed overlay.
    pub(super) containers: Query<
        'w,
        's,
        (
            &'static BackgroundColor,
            Option<&'static Md3SearchBarOverlayColor>,
        ),
        (With<Md3SearchBarContainer>, Without<Md3SearchBarHoverLayer>),
    >,
    /// Parent links from a hover layer to its bar container.
    pub(super) parents: Query<'w, 's, &'static ChildOf>,
}

/// Paints the search-bar hover overlay on `child` when it is the
/// bar's hover layer (Flutter's `InkWell` overlay at 8 % while
/// hovered, `search_anchor.dart` defaults): the themed overlay
/// colour when set, else `onSurface`, solved in sRGB against the
/// container's painted fill. Returns whether `child` was a layer.
pub(super) fn paint_search_hover_layer(
    access: &mut SearchHoverAccess<'_, '_>,
    child: Entity,
    hovered: bool,
    on_surface: Color,
    fallback_fill: Color,
) -> bool {
    let Ok((mut layer, _marker)) = access.layers.get_mut(child) else {
        return false;
    };
    let (fill, overlay) = access
        .parents
        .get(child)
        .ok()
        .and_then(|parent| access.containers.get(parent.parent()).ok())
        .map_or((None, None), |(fill, overlay)| {
            (Some(fill.0), overlay.copied())
        });
    let base = overlay.map_or(on_surface, |overlay| overlay.0);
    let desired = if hovered {
        base.with_alpha(srgb_matched_alpha(
            base,
            fill.unwrap_or(fallback_fill),
            0.08,
        ))
    } else {
        Color::NONE
    };
    if layer.0 != desired {
        layer.0 = desired;
    }
    true
}

/// One rendered panel child, in spawn order: a group heading or a row.
///
/// The slot list is the single plan both the panel spawn and the
/// runtime recycling in `animation.rs` walk, so a recycled panel is
/// rebuilt to exactly the tree a fresh spawn would produce. Row
/// `position` is the render-order index across the suggestion and
/// result groups — the identity focus restoration keys on (see
/// `capture_search_row_focus`).
pub(super) enum Md3SearchViewSlot<'a> {
    /// Header/list divider (`Divider(height: 1)`,
    /// `search_anchor.dart:1110-1113`); always the first slot.
    Divider,
    /// Group heading text (non-empty groups only).
    Heading(&'a str),
    /// Suggestion/result row for one entry.
    Row {
        /// Entry rendered by the row.
        item: &'a Md3SearchItem,
        /// Whether this row is the highlighted entry.
        selected: bool,
        /// Render-order index of the row across all groups.
        position: usize,
    },
}

/// Plans the panel children for `state` in render order.
///
/// One filter pass for the suggestions: the ranked list drives both
/// the grouping and the highlight, instead of filtering again per
/// group. The render-path suggestion cap mirrors the results cap
/// (the public `grouped_suggestions()` API stays uncapped).
pub(super) fn search_view_slots(state: &Md3SearchState) -> Vec<Md3SearchViewSlot<'_>> {
    /// Pushes a heading (when the group name is non-empty) and its rows onto `slots`.
    fn push_group<'a>(
        slots: &mut Vec<Md3SearchViewSlot<'a>>,
        position: &mut usize,
        group: &'a str,
        items: &[&'a Md3SearchItem],
        selected_item: Option<&'a Md3SearchItem>,
    ) {
        if !group.is_empty() {
            slots.push(Md3SearchViewSlot::Heading(group));
        }
        for item in items {
            // Identity compare against the one highlighted entry: O(1)
            // per row instead of a `position` scan per row.
            let selected = selected_item.is_some_and(|selected| std::ptr::eq(selected, *item));
            slots.push(Md3SearchViewSlot::Row {
                item,
                selected,
                position: *position,
            });
            *position += 1;
        }
    }

    let filtered = state.filter_suggestions();
    let selected_item = state
        .selected_index
        .and_then(|index| filtered.get(index).copied());
    let suggestion_groups = Md3SearchState::group_items(filtered);
    // The divider between header and list is always rendered (the M3
    // default `shrinkWrap` is false, `search_anchor.dart:1188-1192`).
    let mut slots = vec![Md3SearchViewSlot::Divider];
    let mut position = 0usize;
    let mut suggestion_budget = state.max_results;
    for (group, items) in suggestion_groups {
        if suggestion_budget == Some(0) {
            break;
        }
        let take = suggestion_budget.map_or(items.len(), |budget| budget.min(items.len()));
        push_group(
            &mut slots,
            &mut position,
            group,
            &items[..take],
            selected_item,
        );
        if let Some(budget) = suggestion_budget.as_mut() {
            *budget -= take;
        }
    }
    // Results are rendered after the suggestions, which is where
    // `SearchAnchor` places its results view once the query is submitted.
    if !state.results.is_empty() {
        for (group, items) in state.grouped_results() {
            push_group(&mut slots, &mut position, group, &items, selected_item);
        }
    }
    slots
}

/// Spawns one group heading inside the panel.
pub(super) fn spawn_search_view_heading(
    parent: &mut ChildSpawnerCommands<'_>,
    group: &str,
    small_font_size: f32,
    heading_color: Color,
    heading_alpha: f32,
) -> Entity {
    parent
        .spawn((
            Md3SearchViewHeading,
            Text::new(group.to_owned()),
            TextFont {
                font_size: FontSize::Px(small_font_size),
                ..TextFont::default()
            },
            TextColor(heading_color),
            ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
            ThemeColorAlpha::new(heading_alpha),
        ))
        .id()
}

/// Spawns one suggestion/result row inside the panel.
///
/// The row entity carries the commit value, its focus identity, and
/// the a11y label; its single text child carries the visible label.
/// Recycled rows update exactly these components in place (see
/// `animation.rs`), so this spawn recipe is the parity reference for
/// both paths.
#[allow(
    clippy::too_many_arguments,
    reason = "row spawn mirrors the panel recipe (owner/entry/selection/position plus resolved colours)"
)]
pub(super) fn spawn_search_view_row(
    parent: &mut ChildSpawnerCommands<'_>,
    owner: Entity,
    item: &Md3SearchItem,
    selected: bool,
    position: usize,
    font_size: f32,
    scheme: &Md3ColorScheme,
    list_alpha: f32,
) -> Entity {
    let (token, color) = if selected {
        (SemanticToken::Primary, scheme.color(SemanticToken::Primary))
    } else {
        (
            SemanticToken::OnSurface,
            scheme.color(SemanticToken::OnSurface),
        )
    };
    let mut row_commands = parent.spawn((
        Md3SearchSuggestionButton {
            owner,
            value: item.value.clone(),
        },
        Md3SearchViewRowFocus {
            owner,
            value: item.value.clone(),
            position,
        },
        bevy_ui_foundation::TapSlopGuard,
        UiWidgetButton,
        PickingInteraction::default(),
        TabIndex(0),
        Md3FocusRing::new(),
        Md3A11yMeta::new(Md3A11yRole::Button).with_label(item.label.clone()),
        // One line box tall, like the text-only preview on the
        // Flutter side: the row stays clickable, but its 20 dp
        // height must not inflate the panel. A 32 dp minimum was
        // dragging every suggestion row 12 dp apart and pushed the
        // whole `Search – Search View` section 86 px past Flutter.
        Node {
            width: Val::Percent(100.0),
            min_height: Val::Px(20.0),
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(Val::Px(4.0)),
            ..Node::default()
        },
        BackgroundColor(if selected {
            scheme.color(SemanticToken::SecondaryContainer)
        } else {
            Color::NONE
        }),
    ));
    if selected {
        row_commands.insert((
            ThemeBackgroundColor::new(SemanticToken::SecondaryContainer),
            ThemeColorAlpha::new(list_alpha),
        ));
    }
    row_commands.observe(on_search_suggestion_click);
    row_commands.observe(on_search_suggestion_activate);
    row_commands.with_children(|row_child| {
        row_child.spawn((
            Text::new(item.label.clone()),
            TextFont {
                font_size: FontSize::Px(font_size),
                ..TextFont::default()
            },
            TextColor(color),
            ThemeTextColor::new(token),
            ThemeColorAlpha::new(list_alpha),
        ));
    });
    row_commands.id()
}

/// Commits the suggestion row that received a pointer click.
fn on_search_suggestion_click(
    click: On<PointerClick>,
    buttons: Query<&Md3SearchSuggestionButton>,
    parents: Query<&ChildOf>,
    mut searches: Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    mut commands: Commands,
) {
    commit_search_suggestion(
        click.original_event_target(),
        &buttons,
        &parents,
        &mut searches,
        &mut commands,
    );
}

/// Commits the suggestion row that received a keyboard `Activate`.
fn on_search_suggestion_activate(
    activate: On<Activate>,
    buttons: Query<&Md3SearchSuggestionButton>,
    parents: Query<&ChildOf>,
    mut searches: Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    mut commands: Commands,
) {
    commit_search_suggestion(
        activate.entity,
        &buttons,
        &parents,
        &mut searches,
        &mut commands,
    );
}

/// Writes the activated suggestion value into the owning search state.
fn commit_search_suggestion(
    target: Entity,
    buttons: &Query<&Md3SearchSuggestionButton>,
    parents: &Query<&ChildOf>,
    searches: &mut Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    commands: &mut Commands,
) {
    let mut current = Some(target);
    let mut row = None;
    while let Some(entity) = current {
        if buttons.contains(entity) {
            row = Some(entity);
            break;
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    let Some(row) = row else {
        return;
    };
    let Ok(button) = buttons.get(row) else {
        return;
    };
    let Ok((mut state, disabled)) = searches.get_mut(button.owner) else {
        return;
    };
    if disabled.is_some() {
        return;
    }
    if !state.expanded && state.query == button.value {
        return;
    }
    if let Some(changed) = state.set_query(button.owner, button.value.clone()) {
        commands.trigger(changed);
    }
    let _ = state.set_expanded(false);
    state.selected_index = None;
    commands.trigger(state.submit(button.owner));
}

/// Fingerprint of everything the rendered search view panel was built from.
///
/// Replaces the former deep-cloned snapshot (query + both item lists
/// cloned on every compare). [`Self::of`] computes a 64-bit `FNV-1a` hash
/// over:
///
/// - the length-prefixed string contents: the query, then every
///   suggestion/result label, group and value in order;
/// - the entry counts, the result cap, the selected index and the style.
///
/// It allocates nothing and makes one pass over the characters already in
/// `Md3SearchState`. Equality is hash equality: a change whose hash
/// collides is treated as unchanged and the panel keeps the previous rows.
///
/// With a 64-bit hash a collision is unlikely in normal use (birthday bound
/// around 2^32 distinct states), and the hashed state is local host data (not
/// adversarial input), so a missed repaint is the worst outcome. Hosts that
/// need exactness can force it by toggling any field.
///
/// Length prefixes keep field boundaries unambiguous (`"ab"+"c"` hashes
/// differently from `"a"+"bc"`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3SearchViewContent {
    /// FNV-1a fingerprint of the state the panel was built from.
    pub(super) hash: u64,
}

impl Md3SearchViewContent {
    /// Computes the fingerprint of the panel `state` would render.
    pub(super) fn of(state: &Md3SearchState) -> Self {
        Self {
            hash: Self::hash_of(state),
        }
    }

    /// Hashes the render-relevant fields of `state` (see the type docs
    /// for the collision contract).
    pub(super) fn hash_of(state: &Md3SearchState) -> u64 {
        /// Feeds `bytes` into the FNV-1a `hash`.
        fn mix(hash: &mut u64, bytes: &[u8]) {
            for byte in bytes {
                *hash ^= u64::from(*byte);
                *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        /// Feeds a length-prefixed string into `hash`.
        fn mix_str(hash: &mut u64, value: &str) {
            mix(hash, &value.len().to_le_bytes());
            mix(hash, value.as_bytes());
        }
        /// Feeds a presence tag and, when set, the value into `hash`.
        fn mix_opt_usize(hash: &mut u64, value: Option<usize>) {
            match value {
                Some(value) => {
                    mix(hash, &[1]);
                    mix(hash, &value.to_le_bytes());
                }
                None => mix(hash, &[0]),
            }
        }
        /// Feeds the count and the label, group and value of every item into `hash`.
        fn mix_items(hash: &mut u64, items: &[Md3SearchItem]) {
            mix(hash, &items.len().to_le_bytes());
            for item in items {
                mix_str(hash, &item.label);
                mix_str(hash, &item.group);
                mix_str(hash, &item.value);
            }
        }

        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        mix_str(&mut hash, &state.query);
        mix_items(&mut hash, &state.suggestions);
        mix_items(&mut hash, &state.results);
        mix_opt_usize(&mut hash, state.max_results);
        mix_opt_usize(&mut hash, state.selected_index);
        mix(&mut hash, &[u8::from(state.style.is_divided())]);
        mix(
            &mut hash,
            &state.panel_max_height_dp.to_bits().to_le_bytes(),
        );
        mix(
            &mut hash,
            &[u8::from(state.is_full_screen.unwrap_or(false))],
        );
        mix_opt_usize(&mut hash, state.is_full_screen.map(usize::from));
        mix(&mut hash, &state.view_min_width_dp.to_bits().to_le_bytes());
        mix(&mut hash, &state.view_min_height_dp.to_bits().to_le_bytes());
        match state.view_max_width_dp {
            Some(width) => {
                mix(&mut hash, &[1]);
                mix(&mut hash, &width.to_bits().to_le_bytes());
            }
            None => mix(&mut hash, &[0]),
        }
        hash
    }
}

/// Stores the fingerprint a rendered panel was built from.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub(super) struct Md3SearchViewRendered(pub(super) Md3SearchViewContent);

/// Focus identity of one rendered search-view row.
///
/// `sync_search_view_system` recycles rows by slot index, so a reused row
/// keeps its entity (and its focus) with the value and position rewritten
/// in place.
///
/// Only a despawned row would leave [`InputFocus`] dangling: an excess
/// slot, a heading/row kind mismatch, or a closing panel. Carrying the
/// owning search, the committed value and the render-order position on
/// the row lets the removal hooks remember which row held focus, so the
/// replacement row can receive it (see `restore_search_view_row_focus`).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[component(
    on_remove = capture_search_row_focus,
    on_despawn = capture_search_row_focus
)]
pub(super) struct Md3SearchViewRowFocus {
    /// Owning search entity.
    pub(super) owner: Entity,
    /// Committed value of the row as last rendered.
    pub(super) value: String,
    /// Render-order position of the row as last rendered.
    pub(super) position: usize,
}

/// One row whose focus must be restored onto its replacement.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Md3SearchViewFocusPending {
    owner: Entity,
    value: String,
    position: usize,
}

/// Rows captured at panel despawn, waiting for their replacement panel.
///
/// At most one entry per owning search: a rebuild replaces one panel, so
/// a second capture for the same owner supersedes the first.
#[derive(Resource, Debug, Default)]
pub(super) struct Md3SearchViewPendingFocus {
    pending: Vec<Md3SearchViewFocusPending>,
}

/// Remembers a row that held [`InputFocus`] at the moment it is removed.
///
/// Runs from both the `on_remove` and `on_despawn` hooks (whichever the
/// despawn path fires; writing the same pending entry twice is harmless).
/// Only the focused row is recorded — focus on the search field, the
/// clear button, or anywhere else leaves no entry, so the restore queued
/// by the replacement spawn stays a no-op instead of stealing focus.
fn capture_search_row_focus(mut world: DeferredWorld, context: HookContext) {
    let entity = context.entity;
    let Some(focused) = world.get_resource_mut::<InputFocus>() else {
        return;
    };
    if focused.get() != Some(entity) {
        return;
    }
    let Some(row) = world.get::<Md3SearchViewRowFocus>(entity) else {
        return;
    };
    let pending = Md3SearchViewFocusPending {
        owner: row.owner,
        value: row.value.clone(),
        position: row.position,
    };
    match world.get_resource_mut::<Md3SearchViewPendingFocus>() {
        Some(mut restore) => {
            restore.pending.retain(|entry| entry.owner != pending.owner);
            restore.pending.push(pending);
        }
        None => {
            world.commands().insert_resource(Md3SearchViewPendingFocus {
                pending: vec![pending],
            });
        }
    }
}

/// Moves [`InputFocus`] onto the replacement row for a captured focus.
///
/// Queued by `spawn_search_view_panel` (in `search_panel`) and by the recycling sync in
/// `animation.rs` behind the row spawns/despawns, so every replacement row
/// exists when this runs.
///
/// The match prefers the row with the same value *and* position, then the
/// same value, then the same position. Focus is only moved when it is
/// unset or still points at the despawned row (no longer a live entity):
/// if focus moved to a live entity in the meantime it is left where it is.
pub(super) fn restore_search_view_row_focus(world: &mut World, owner: Entity) {
    let pending = {
        let Some(mut restore) = world.get_resource_mut::<Md3SearchViewPendingFocus>() else {
            return;
        };
        let Some(index) = restore
            .pending
            .iter()
            .position(|entry| entry.owner == owner)
        else {
            return;
        };
        restore.pending.remove(index)
    };

    let mut candidates: Vec<(Entity, String, usize)> = Vec::new();
    {
        let mut rows = world.query::<(Entity, &Md3SearchViewRowFocus)>();
        for (entity, row) in rows.iter(world) {
            if row.owner == owner {
                candidates.push((entity, row.value.clone(), row.position));
            }
        }
    }
    let replacement = candidates
        .iter()
        .find(|(_, value, position)| *value == pending.value && *position == pending.position)
        .or_else(|| {
            candidates
                .iter()
                .filter(|(_, value, _)| *value == pending.value)
                .min_by_key(|(_, _, position)| *position)
        })
        .or_else(|| {
            candidates
                .iter()
                .find(|(_, _, position)| *position == pending.position)
        })
        .map(|(entity, _, _)| *entity);
    let Some(replacement) = replacement else {
        return;
    };

    let current_is_live = world
        .get_resource::<InputFocus>()
        .and_then(InputFocus::get)
        .is_some_and(|current| world.get_entity(current).is_ok());
    if current_is_live {
        return;
    }
    let Some(mut focus) = world.get_resource_mut::<InputFocus>() else {
        return;
    };
    focus.set(replacement, FocusCause::Navigated);
}
