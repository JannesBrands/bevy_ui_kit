//! AccessKit sync systems for foundation semantics (WP-16).
//!
//! Properties are published to AccessKit nodes, with merge,
//! exclusion, blocking and announcement handling around them.
//!
//! This module covers:
//!
//! * Properties-to-node publication, with bounds, layout text
//!   direction and text selection.
//! * Properties-level `MergeSemantics`, including the
//!   `container: false` upward annotation merge.
//! * `ExcludeSemantics` and `BlockSemantics` runtime toggles.
//! * The [`announce`] TTL override expiry/restore
//!   (`SEM-04`..`SEM-07`, `FEH-10`).
//! * Passthrough nodes on nodeless ancestors of semantic nodes (the
//!   `passthrough` submodule, WP-23-5/SEM-01).
//!
//! [`announce`]: super::semantics::announce

use super::semantics::{
    AnnounceOverride, MergeSemanticsNode, SemanticsProperties, accessibility_sync_enabled,
};
use super::semantics_fields::{
    UNICODE_PDF, direction_embedding_prefix, is_container_boundary, merge_semantics_fields,
};
use crate::core::{MAX_ANCESTOR_WALK, hierarchy_depth, self_and_ancestors};
use accesskit::{
    Action, Affine, Node, NodeId, Role, TextDirection as AccessKitTextDirection, TextPosition,
    TextSelection, Toggled,
};
use bevy::ecs::change_detection::Ref;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::query::{Changed, Or, With, Without};
use bevy::ecs::system::{Commands, ParamSet, Query, Res};
use bevy::ecs::world::DeferredWorld;
use bevy::time::Time;
use bevy::ui::widget::Text;
use bevy::ui::{ComputedNode, InlineDirection, Node as UiNode, UiGlobalTransform};
use bevy::ui_widgets::Button as WidgetsButton;
use bevy::window::PrimaryWindow;
use bevy_a11y::{AccessibilityNode, AccessibilityRequested};
use std::collections::HashMap;

mod block;
mod passthrough;

pub use block::{BlockSemanticsNode, sync_blocked_semantics_system};
pub use passthrough::{SemanticsPassthroughNode, sync_semantics_passthrough_system};

/// Runtime exclusion toggle for a semantics subtree.
///
/// Flutter's `ExcludeSemantics{excluding}` (`basic.dart:8105-8126`)
/// hides this entity's node while `excluding` is true. `AccessKit`
/// drops the whole subtree under a hidden node.
///
/// Setting it back to `false` exposes the subtree again without a
/// respawn (WP-16/SEM-04). The
/// [`ExcludeSemantics`](crate::layout::ExcludeSemantics) builder
/// inserts this component on its root; hosts may equally insert or
/// mutate it on any entity at runtime.
///
/// The component owns the hidden flag of its own entity's node: do not
/// combine it with `Offstage`/`Visibility` hidden roots on the same
/// entity.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExcludeSemanticsNode {
    /// Whether the subtree is excluded from the semantics tree.
    pub excluding: bool,
}

impl ExcludeSemanticsNode {
    /// Creates the toggle with the given initial value.
    #[must_use]
    pub const fn new(excluding: bool) -> Self {
        Self { excluding }
    }
}

impl Default for ExcludeSemanticsNode {
    /// Defaults to excluding (Flutter's `excluding = true`).
    fn default() -> Self {
        Self { excluding: true }
    }
}

/// Unhides merged descendants and rebuilds the root node from its own
/// properties when a [`MergeSemanticsNode`] goes away (WP-16/SEM-04
/// hook): without it, removing `MergeSemantics` left every descendant
/// hidden forever. Descendants under an excluding
/// [`ExcludeSemanticsNode`] stay hidden.
pub(crate) fn unhide_merged_descendants_removed(mut world: DeferredWorld, context: HookContext) {
    let root = context.entity;
    if let Some(properties) = world.get::<SemanticsProperties>(root).cloned() {
        let mut node = properties.to_accesskit_node();
        if let Some(existing) = world.get::<AccessibilityNode>(root) {
            if existing.0.is_hidden() {
                node.set_hidden();
            }
            if let Some(bounds) = existing.0.bounds() {
                node.set_bounds(bounds);
            }
            if let Some(transform) = existing.0.transform() {
                node.set_transform(*transform);
            }
            if let Some(selection) = existing.0.text_selection() {
                node.set_text_selection(*selection);
            }
        }
        world
            .commands()
            .entity(root)
            .insert(AccessibilityNode(node));
    }
    let mut stack: Vec<(Entity, bool)> = world
        .get::<Children>(root)
        .map_or_else(Vec::new, |children| {
            children.iter().map(|&entity| (entity, false)).collect()
        });
    while let Some((entity, excluded_ancestor)) = stack.pop() {
        let excluded_here = excluded_ancestor
            || world
                .get::<ExcludeSemanticsNode>(entity)
                .is_some_and(|marker| marker.excluding);
        if !excluded_here
            && let Some(mut node) = world.get_mut::<AccessibilityNode>(entity)
            && node.0.is_hidden()
        {
            node.0.clear_hidden();
        }
        if let Some(children) = world.get::<Children>(entity) {
            stack.extend(children.iter().map(|&child| (child, excluded_here)));
        }
    }
}

/// Concatenates `source` onto `target` following Flutter's
/// `_concatAttributedString` (`semantics.dart:7235-7262`).
///
/// Non-empty sides are joined with a newline. An appended part whose
/// text direction differs from the accumulated direction is wrapped
/// in RLE/LRE + PDF (`\u{202B}`/`\u{202A}` … `\u{202C}`). Empty sides
/// count as absent.
pub(crate) fn concat_text(
    target: &mut Option<String>,
    source: Option<&str>,
    accumulated_direction: Option<AccessKitTextDirection>,
    appended_direction: Option<AccessKitTextDirection>,
) {
    let Some(source) = source.filter(|text| !text.is_empty()) else {
        return;
    };
    let embedding = direction_embedding_prefix(accumulated_direction, appended_direction);
    let mut appended = String::new();
    if let Some(prefix) = embedding {
        appended.push_str(prefix);
    }
    appended.push_str(source);
    if embedding.is_some() {
        appended.push_str(UNICODE_PDF);
    }
    match target.as_deref().filter(|text| !text.is_empty()) {
        None => *target = Some(appended),
        Some(existing) => {
            let mut merged = existing.to_owned();
            merged.push('\n');
            merged.push_str(&appended);
            *target = Some(merged);
        }
    }
}

/// First-wins for an `Option<T>` scalar (Flutter's `??=` merges).
#[allow(
    clippy::ref_option,
    reason = "both sides are SemanticsProperties fields; taking Option<&T> at every one of the ~15 call sites would obscure the first-wins data flow"
)]
fn first_wins<T: Clone>(target: &mut Option<T>, source: &Option<T>) {
    if target.is_none() {
        target.clone_from(source);
    }
}

/// First non-empty-wins for a textual scalar.
#[allow(
    clippy::ref_option,
    reason = "both sides are SemanticsProperties fields; see first_wins"
)]
fn first_wins_text(target: &mut Option<String>, source: &Option<String>) {
    if target.as_deref().is_none_or(str::is_empty) {
        target.clone_from(source);
    }
}

/// Merges `source` into `target` following Flutter's merge rules.
///
/// The rules come from `SemanticsNode.getSemanticsData`
/// (`semantics.dart:4002-4102`, annotation absorb at `:7064-7165`):
///
/// * Labels and hints concatenate. Textual and numeric scalars are
///   first-wins. `character_lengths` are taken from `source` only
///   when `target` has none.
/// * Heading level keeps the target's unless unset
///   (`_mergeHeadingLevels:7391` in `semantics.dart`). Invalid
///   validation wins over absent.
/// * `checked` prefers `Mixed`, then `True`. `selected` prefers
///   `true`. `expanded` is first-wins.
/// * `disabled`, read-only and `required` are OR-ed: `true` on
///   either side wins, otherwise an unset target takes the source.
/// * Ranged increment/decrement permission is AND-ed. A boundary on
///   either side withdraws that direction.
/// * `controls` and custom actions union, target first, without
///   duplicates.
/// * A placeholder target role (`Group`/`Unknown`/`GenericContainer`)
///   adopts the source role when the source role is not a placeholder.
/// * `block_user_actions` ORs in (WP-23-5/SEM-02). A blocked source's
///   user actions must not surface on the merged node. This is a
///   documented approximation of Flutter's per-action absorb masking
///   (`semantics.dart:7067-7076`). Its outer-actions-survive example
///   has no per-source provenance in this role-derived advertisement
///   model.
/// * `explicit_child_nodes` ORs in as data. `exclude_semantics` does
///   not propagate: an excluded source is pruned by the walks, and an
///   excluding annotation must not hide its boundary.
/// * `mutually_exclusive`, `slider`, `text_field` and
///   `sequential_focus_anchor` OR in.
pub(crate) fn merge_properties_into(
    target: &mut SemanticsProperties,
    source: &SemanticsProperties,
) {
    // Flutter's absorb/merge runs `textDirection ??= child.textDirection`
    // before concatenating the attributed label/hint.
    if target.text_direction.is_none() {
        target.text_direction = source.text_direction;
    }
    let accumulated_direction = target.text_direction;
    let appended_direction = source.text_direction;
    concat_text(
        &mut target.label,
        source.label.as_deref(),
        accumulated_direction,
        appended_direction,
    );
    concat_text(
        &mut target.hint,
        source.hint.as_deref(),
        accumulated_direction,
        appended_direction,
    );
    first_wins_text(&mut target.description, &source.description);
    first_wins_text(&mut target.value, &source.value);
    first_wins_text(&mut target.tooltip, &source.tooltip);
    first_wins_text(&mut target.link_url, &source.link_url);
    first_wins_text(&mut target.language, &source.language);
    first_wins_text(&mut target.placeholder_text, &source.placeholder_text);
    first_wins_text(&mut target.error_hint, &source.error_hint);
    first_wins_text(&mut target.counter_text, &source.counter_text);
    first_wins(&mut target.numeric_value, &source.numeric_value);
    first_wins(&mut target.numeric_min, &source.numeric_min);
    first_wins(&mut target.numeric_max, &source.numeric_max);
    first_wins(&mut target.numeric_value_step, &source.numeric_value_step);
    first_wins(&mut target.current_length, &source.current_length);
    first_wins(&mut target.max_length, &source.max_length);
    first_wins(&mut target.heading_level, &source.heading_level);
    first_wins(&mut target.live, &source.live);
    first_wins(&mut target.text_selection, &source.text_selection);
    if target.character_lengths.is_empty() {
        target
            .character_lengths
            .clone_from(&source.character_lengths);
    }
    // Validation: any concrete invalid state beats absent (Flutter
    // lets invalid win over valid when merging, `:4086-4094`).
    if target.invalid.is_none() {
        target.invalid = source.invalid;
    }
    target.checked = match (target.checked, source.checked) {
        (Some(Toggled::Mixed), _) | (_, Some(Toggled::Mixed)) => Some(Toggled::Mixed),
        (Some(Toggled::True), _) | (_, Some(Toggled::True)) => Some(Toggled::True),
        (current, incoming) => current.or(incoming),
    };
    if source.selected == Some(true) {
        target.selected = Some(true);
    } else if target.selected.is_none() {
        target.selected = source.selected;
    }
    first_wins(&mut target.expanded, &source.expanded);
    if source.disabled == Some(true) {
        target.disabled = Some(true);
    } else if target.disabled.is_none() {
        target.disabled = source.disabled;
    }
    if source.read_only == Some(true) {
        target.read_only = Some(true);
    } else if target.read_only.is_none() {
        target.read_only = source.read_only;
    }
    if source.required == Some(true) {
        target.required = Some(true);
    } else if target.required.is_none() {
        target.required = source.required;
    }
    target.can_increment = merge_can(target.can_increment, source.can_increment);
    target.can_decrement = merge_can(target.can_decrement, source.can_decrement);
    target.mutually_exclusive |= source.mutually_exclusive;
    target.explicit_child_nodes |= source.explicit_child_nodes;
    target.block_user_actions |= source.block_user_actions;
    target.slider |= source.slider;
    target.text_field |= source.text_field;
    target.sequential_focus_anchor |= source.sequential_focus_anchor;
    for id in &source.controls {
        if !target.controls.contains(id) {
            target.controls.push(*id);
        }
    }
    for action in &source.custom_actions {
        if !target.custom_actions.iter().any(|own| own.id == action.id) {
            target.custom_actions.push(action.clone());
        }
    }
    let placeholder =
        |role: Role| matches!(role, Role::Group | Role::Unknown | Role::GenericContainer);
    if placeholder(target.role) && !placeholder(source.role) {
        target.role = source.role;
    }
    merge_semantics_fields(target, source);
}

/// AND-ed ranged-direction permission (see [`merge_properties_into`]).
const fn merge_can(target: Option<bool>, source: Option<bool>) -> Option<bool> {
    match (target, source) {
        (None, source) => source,
        (current, None) => current,
        (Some(left), Some(right)) => Some(left && right),
    }
}

/// Synchronises [`SemanticsProperties`] into `AccessKit` nodes.
///
/// Every entity with [`SemanticsProperties`] receives an
/// [`AccessibilityNode`] on the first run and is refreshed in place
/// afterwards.
///
/// Building a node allocates its strings, so entities are only
/// visited when their properties changed, when a `Button` on the
/// entity changed, when their layout (`ComputedNode`/
/// `UiGlobalTransform`) changed, or when they have no node yet. An
/// existing node is only rewritten when the computed node actually
/// differs.
///
/// The system is registered by
/// [`UiFoundationPlugin`](crate::UiFoundationPlugin) in `PostUpdate`
/// after `UiSystems::PostLayout`, so it is the last writer of the frame
/// for properties-carrying entities (WP-15/WP-5 ordering contract): it
/// wins against Bevy's `button_changed` projection in the same frame.
///
/// WP-16 additions, all in this sync layer (the pure
/// [`SemanticsProperties::to_accesskit_node`] stays free of geometry
/// and identity):
///
/// * **Bounds/transform** from `ComputedNode` + `UiGlobalTransform`,
///   in Bevy's own scheme
///   (`bevy_ui::accessibility::sync_bounds_and_transforms`): a local
///   centred physical-pixel rect plus the transform relative to the
///   nearest accessible parent.
///
///   The tree-accumulated rect is then the window-space rect that
///   assistive technology hit-tests against, including in apps whose
///   `UiPlugin` accessibility pass never runs (headless/manual
///   layout). Entities without layout keep their previous bounds.
///
/// * **Text direction** from layout context: an unset
///   `text_direction` property publishes `RightToLeft` when the
///   nearest `Node.direction` up the ancestor chain is RTL. LTR stays
///   unset, matching the pre-WP-16 publication; an explicit property
///   always wins.
///
/// * **Text selection**: `(anchor, focus)` grapheme indices from the
///   properties are published as an `AccessKit` `TextSelection`
///   naming this entity's node, clamped to the published
///   `character_lengths`. The selection is only published together
///   with valid lengths.
///
/// Across a rewrite the existing node's hidden marker (from
/// `ExcludeSemantics`/`MergeSemantics`/`Offstage`) is preserved.
///
/// For `Button` entities whose properties carry no label, the label
/// `button_changed` derived from the button's text children survives.
/// An explicit properties label always wins.
///
/// Scroll state owned by the scroll sync (`scroll_x/y/min/max` plus
/// the scroll actions on `ScrollView`/sliver roots, WP-25-9/SEM-04)
/// likewise survives. Properties carry no scroll fields, so a
/// rewrite must never drop them from a properties-carrying scroll
/// root.
///
/// The scroll sync additionally runs after this chain in `PostUpdate`
/// to re-assert the live values before publication.
pub fn sync_semantics_properties_system(
    mut commands: Commands,
    requested: Option<Res<AccessibilityRequested>>,
    primary_windows: Query<(), With<PrimaryWindow>>,
    parents: Query<&ChildOf>,
    layout_nodes: Query<&UiNode>,
    accessible_transforms: Query<Ref<UiGlobalTransform>, With<AccessibilityNode>>,
    mut nodes: Query<
        (
            Entity,
            Ref<SemanticsProperties>,
            Option<&WidgetsButton>,
            Option<&ComputedNode>,
            Option<&UiGlobalTransform>,
            Option<&ChildOf>,
            Option<&mut AccessibilityNode>,
        ),
        Or<(
            Changed<SemanticsProperties>,
            Changed<WidgetsButton>,
            Changed<ComputedNode>,
            Changed<UiGlobalTransform>,
            Without<AccessibilityNode>,
        )>,
    >,
) {
    let has_primary_window = primary_windows.iter().next().is_some();
    if !accessibility_sync_enabled(requested.as_deref(), has_primary_window) {
        return;
    }
    for (entity, properties, widgets_button, computed, transform, child_of, node) in &mut nodes {
        let mut desired = properties.to_accesskit_node();
        if properties.text_direction.is_none()
            && layout_context_is_rtl(entity, &parents, &layout_nodes)
        {
            desired.set_text_direction(AccessKitTextDirection::RightToLeft);
        }
        if let Some((anchor, focus)) = properties.text_selection
            && !desired.character_lengths().is_empty()
        {
            let len = desired.character_lengths().len();
            desired.set_text_selection(TextSelection {
                anchor: TextPosition {
                    node: NodeId(entity.to_bits()),
                    character_index: anchor.min(len),
                },
                focus: TextPosition {
                    node: NodeId(entity.to_bits()),
                    character_index: focus.min(len),
                },
            });
        }
        if let Some(mut existing) = node {
            preserve_hidden_button_label_and_scroll(
                &existing.0,
                &mut desired,
                &properties,
                widgets_button.is_some(),
            );
            apply_geometry(
                &existing.0,
                &mut desired,
                computed,
                transform,
                child_of,
                &accessible_transforms,
            );
            if existing.0 != desired {
                existing.0 = desired;
            }
        } else {
            apply_geometry(
                &Node::new(Role::Unknown),
                &mut desired,
                computed,
                transform,
                child_of,
                &accessible_transforms,
            );
            commands.entity(entity).insert(AccessibilityNode(desired));
        }
    }
}

/// Whether the nearest `Node.direction` at or above `entity` is RTL
/// (the layout-context text direction, WP-16/SEM-05).
fn layout_context_is_rtl(
    entity: Entity,
    parents: &Query<&ChildOf>,
    layout_nodes: &Query<&UiNode>,
) -> bool {
    self_and_ancestors(entity, parents)
        .find_map(|current| {
            layout_nodes
                .get(current)
                .ok()
                .map(|node| node.direction == InlineDirection::Rtl)
        })
        .unwrap_or(false)
}

/// Carries the hidden marker and the upstream-derived button label
/// (properties cannot express either) across a rewrite, plus the
/// scroll state the scroll sync owns (WP-25-9/SEM-04).
fn preserve_hidden_button_label_and_scroll(
    existing: &Node,
    desired: &mut Node,
    properties: &SemanticsProperties,
    is_button: bool,
) {
    if existing.is_hidden() {
        desired.set_hidden();
    }
    let label_unset = properties.label.as_deref().is_none_or(str::is_empty);
    if label_unset
        && is_button
        && desired.label().is_none()
        && let Some(label) = existing.label()
    {
        desired.set_label(label);
    }
    preserve_scroll_state(existing, desired);
}

/// Scroll actions advertised by
/// [`sync_scroll_accessibility_system`](crate::scroll::sync_scroll_accessibility_system)
/// on scroll roots (both axes listed; the sync withholds the
/// cross-axis pair per view).
const SCROLL_ACTIONS: [Action; 6] = [
    Action::SetScrollOffset,
    Action::ScrollToPoint,
    Action::ScrollDown,
    Action::ScrollUp,
    Action::ScrollLeft,
    Action::ScrollRight,
];

/// Carries scroll properties and actions across a rewrite.
///
/// This covers the values the scroll sync owns (`scroll_x/y/min/max`,
/// `SetScrollOffset`/`ScrollToPoint` and the directional pair,
/// WP-25-9/SEM-04). A scroll root carrying [`SemanticsProperties`]
/// (a labelled `ScrollView` or sliver root) must not lose its scroll
/// semantics whenever its properties change, because properties have
/// no scroll fields to rebuild them from.
///
/// Only values the existing node actually carries are copied, so
/// non-scroll nodes rewrite unchanged.
fn preserve_scroll_state(existing: &Node, desired: &mut Node) {
    for action in SCROLL_ACTIONS {
        if existing.supports_action(action) && !desired.supports_action(action) {
            desired.add_action(action);
        }
    }
    if let Some(value) = existing.scroll_x() {
        desired.set_scroll_x(value);
    }
    if let Some(value) = existing.scroll_x_min() {
        desired.set_scroll_x_min(value);
    }
    if let Some(value) = existing.scroll_x_max() {
        desired.set_scroll_x_max(value);
    }
    if let Some(value) = existing.scroll_y() {
        desired.set_scroll_y(value);
    }
    if let Some(value) = existing.scroll_y_min() {
        desired.set_scroll_y_min(value);
    }
    if let Some(value) = existing.scroll_y_max() {
        desired.set_scroll_y_max(value);
    }
}

/// Writes bounds/transform for `desired` from the entity's layout
/// (Bevy's scheme: local centred physical rect + transform relative
/// to the immediate accessible parent). Without layout the existing
/// node's bounds/transform are preserved.
#[allow(
    clippy::cast_precision_loss,
    reason = "physical pixel sizes are small exact integers in f32; widening to AccessKit f64 coords is lossless for any real viewport"
)]
fn apply_geometry(
    existing: &Node,
    desired: &mut Node,
    computed: Option<&ComputedNode>,
    transform: Option<&UiGlobalTransform>,
    child_of: Option<&ChildOf>,
    accessible_transforms: &Query<Ref<UiGlobalTransform>, With<AccessibilityNode>>,
) {
    let (Some(computed), Some(transform)) = (computed, transform) else {
        if let Some(bounds) = existing.bounds() {
            desired.set_bounds(bounds);
        }
        if let Some(existing_transform) = existing.transform() {
            desired.set_transform(*existing_transform);
        }
        return;
    };
    desired.set_bounds(accesskit::Rect::new(
        -0.5 * f64::from(computed.size().x),
        -0.5 * f64::from(computed.size().y),
        0.5 * f64::from(computed.size().x),
        0.5 * f64::from(computed.size().y),
    ));
    let maybe_parent_transform = child_of.and_then(|child_of| {
        accessible_transforms
            .get(child_of.parent())
            .ok()
            .map(|parent| *parent)
    });
    let relative = maybe_parent_transform
        .and_then(|parent| parent.try_inverse())
        .unwrap_or_default()
        * transform.affine();
    if relative.is_finite() && relative != bevy::math::Affine2::IDENTITY {
        desired.set_transform(Affine::new(relative.to_cols_array().map(f64::from)));
    } else {
        desired.clear_transform();
    }
}

/// One merge root's (or upward-merge boundary's) computed state
/// between the read and write phases of
/// [`sync_merged_semantics_system`].
struct PendingMerge {
    /// Merge root, or upward-merge boundary, this state belongs to.
    root: Entity,
    /// Properties after descendants or annotations are merged in.
    effective: SemanticsProperties,
    /// Descendant entities whose nodes must be hidden after the merge.
    hide: Vec<Entity>,
}

/// Synchronises [`MergeSemantics`](super::semantics::MergeSemantics)
/// roots and `container: false` annotations (WP-16/SEM-04).
///
/// Merge roots are processed deepest-first from cached effective
/// properties (see [`super::semantics::MergeSemantics`]), so nested
/// merges are frame-synchronous.
///
/// Independently, every `container: false` properties holder that is
/// not already consumed by a merge root merges upward into its
/// nearest boundary ancestor (the closest ancestor with
/// `container: true` properties) and hides its own node. Without a
/// boundary ancestor it keeps its standalone node (documented
/// fallback — Flutter always has the root boundary).
///
/// Subtrees under an excluding [`ExcludeSemanticsNode`] are pruned
/// from both walks.
///
/// The system is intentionally not change-gated — descendant labels,
/// hierarchy changes, and toggles are not root changes — but it only
/// writes when a computed node or hidden flag actually differs, so
/// idle frames stay write-free.
pub fn sync_merged_semantics_system(
    mut commands: Commands,
    requested: Option<Res<AccessibilityRequested>>,
    primary_windows: Query<(), With<PrimaryWindow>>,
    // Reads and writes overlap on `AccessibilityNode`/`SemanticsProperties`,
    // so they are staged through a `ParamSet`: read roots/descendants and
    // parents first, then write labels/hidden flags/node bodies with the
    // mutable query (never borrowed at the same time).
    #[allow(
        clippy::type_complexity,
        reason = "the staged read queries mirror the five per-descendant reads the walk needs; aliasing them would obscure the ParamSet staging"
    )]
    mut queries: ParamSet<(
        Query<(Entity, Option<&SemanticsProperties>), With<MergeSemanticsNode>>,
        Query<(
            Entity,
            Option<&SemanticsProperties>,
            Option<&AccessibilityNode>,
            Option<&Text>,
            Option<&MergeSemanticsNode>,
            Option<&ExcludeSemanticsNode>,
            Option<&Children>,
        )>,
        Query<&mut AccessibilityNode>,
        Query<&ChildOf>,
    )>,
) {
    let has_primary_window = primary_windows.iter().next().is_some();
    if !accessibility_sync_enabled(requested.as_deref(), has_primary_window) {
        return;
    }
    let roots: Vec<(Entity, Option<SemanticsProperties>)> = queries
        .p0()
        .iter()
        .map(|(entity, properties)| (entity, properties.cloned()))
        .collect();
    let mut root_entities: Vec<(Entity, Option<SemanticsProperties>, usize)> = Vec::new();
    {
        let parents = queries.p3();
        for (entity, properties) in roots {
            let depth = hierarchy_depth(&parents, entity, MAX_ANCESTOR_WALK);
            root_entities.push((entity, properties, depth));
        }
    }
    root_entities.sort_by(|left, right| right.2.cmp(&left.2).then_with(|| left.0.cmp(&right.0)));

    let mut effective_cache: HashMap<Entity, SemanticsProperties> = HashMap::new();
    let mut pending: Vec<PendingMerge> = Vec::new();
    for (root, own_properties, _) in root_entities {
        let reads = queries.p1();
        let merge = compute_merge_root(root, own_properties, &reads, &effective_cache);
        effective_cache.insert(root, merge.effective.clone());
        pending.push(merge);
    }

    // `container: false` upward annotations outside merge roots are
    // collected in a second read phase and merged into their boundary
    // ancestors' pending writes below.
    pending.extend(collect_container_annotations(&mut queries));

    let mut writes = queries.p2();
    for merge in pending {
        for child in merge.hide {
            if let Ok(mut node) = writes.get_mut(child)
                && !node.0.is_hidden()
            {
                node.0.set_hidden();
            }
        }
        let mut desired = merge.effective.to_accesskit_node();
        match writes.get_mut(merge.root) {
            Ok(mut existing) => {
                preserve_merge_state(&existing.0, &mut desired);
                if existing.0 != desired {
                    existing.0 = desired;
                }
            }
            Err(_) => {
                commands
                    .entity(merge.root)
                    .insert(AccessibilityNode(desired));
            }
        }
    }
}

/// Computes one merge root's effective properties by walking its
/// descendants depth-first (see [`sync_merged_semantics_system`]):
/// excluded subtrees are pruned, nested merge roots contribute their
/// cached effective properties and are not descended into.
#[allow(
    clippy::type_complexity,
    reason = "mirrors the merge system's ParamSet read query; see sync_merged_semantics_system"
)]
fn compute_merge_root(
    root: Entity,
    own_properties: Option<SemanticsProperties>,
    reads: &Query<(
        Entity,
        Option<&SemanticsProperties>,
        Option<&AccessibilityNode>,
        Option<&Text>,
        Option<&MergeSemanticsNode>,
        Option<&ExcludeSemanticsNode>,
        Option<&Children>,
    )>,
    effective_cache: &HashMap<Entity, SemanticsProperties>,
) -> PendingMerge {
    let mut effective = own_properties.unwrap_or_else(|| SemanticsProperties::new(Role::Group));
    let mut hide: Vec<Entity> = Vec::new();
    let mut stack: Vec<(Entity, bool)> = Vec::new();
    if let Ok((_, _, _, _, _, _, Some(children))) = reads.get(root) {
        stack.extend(children.iter().rev().map(|&entity| (entity, false)));
    }
    while let Some((entity, covered)) = stack.pop() {
        let Ok((_, properties, node, text, merge_node, excluded, children)) = reads.get(entity)
        else {
            continue;
        };
        // Excluded subtrees are pruned (nothing merges out of them):
        // the runtime toggle and the `exclude_semantics` property
        // (WP-23-5/SEM-02) count alike.
        if excluded.is_some_and(|marker| marker.excluding)
            || properties.is_some_and(|properties| properties.exclude_semantics)
        {
            continue;
        }
        if node.is_some_and(|node| !node.0.is_hidden()) {
            hide.push(entity);
        }
        if merge_node.is_some() {
            if let Some(cached) = effective_cache.get(&entity) {
                merge_properties_into(&mut effective, cached);
            }
            continue;
        }
        let mut contributed_label = false;
        let node_direction = node.and_then(|node| node.0.text_direction());
        if let Some(properties) = properties {
            contributed_label = properties
                .label
                .as_deref()
                .is_some_and(|label| !label.is_empty());
            merge_properties_into(&mut effective, properties);
            if !contributed_label
                && let Some(node_label) = node
                    .and_then(|node| node.0.label())
                    .filter(|label| !label.is_empty())
            {
                if effective.text_direction.is_none() {
                    effective.text_direction = node_direction;
                }
                let direction = effective.text_direction;
                concat_text(
                    &mut effective.label,
                    Some(node_label),
                    direction,
                    node_direction,
                );
                contributed_label = true;
            }
        } else if let Some(node_label) = node
            .and_then(|node| node.0.label())
            .filter(|label| !label.is_empty())
        {
            if effective.text_direction.is_none() {
                effective.text_direction = node_direction;
            }
            let direction = effective.text_direction;
            concat_text(
                &mut effective.label,
                Some(node_label),
                direction,
                node_direction,
            );
            contributed_label = true;
        } else if !covered && let Some(text) = text.filter(|text| !text.0.is_empty()) {
            let direction = effective.text_direction;
            concat_text(&mut effective.label, Some(text.0.as_str()), direction, None);
            contributed_label = true;
        }
        // `explicitChildNodes` (WP-23-5/SEM-02): the walk stops at
        // this node — its own properties merged above, but its
        // children stay explicit nodes of their own instead of being
        // absorbed into this root.
        if properties.is_some_and(|properties| properties.explicit_child_nodes) {
            continue;
        }
        let child_covered = covered || contributed_label;
        if let Some(children) = children {
            stack.extend(children.iter().rev().map(|&entity| (entity, child_covered)));
        }
    }
    PendingMerge {
        root,
        effective,
        hide,
    }
}

/// Carries hidden/bounds/transform/text-selection across a merge
/// rewrite.
///
/// The properties sync already published this frame's geometry and
/// selection for the root; the merge must not drop them. This also
/// carries the scroll state the scroll sync owns (WP-25-9/SEM-04: a
/// `MergeSemantics` scroll root must keep its scroll properties and
/// actions across the merge rewrite, exactly as across the
/// properties rewrite).
fn preserve_merge_state(existing: &Node, desired: &mut Node) {
    if existing.is_hidden() {
        desired.set_hidden();
    }
    if let Some(bounds) = existing.bounds() {
        desired.set_bounds(bounds);
    }
    if let Some(transform) = existing.transform() {
        desired.set_transform(*transform);
    }
    if let Some(selection) = existing.text_selection() {
        desired.set_text_selection(*selection);
    }
    preserve_scroll_state(existing, desired);
}

/// Collects `container: false` upward merges.
///
/// This is the second read phase of
/// [`sync_merged_semantics_system`]. Candidates are visited in
/// entity-iteration order; each merges into its nearest boundary
/// ancestor with `container: true` properties, unless a merge root
/// already consumes it (the root walk merges every descendant) or no
/// boundary exists strictly above it.
#[allow(
    clippy::type_complexity,
    reason = "mirrors the merge system's ParamSet staging; see sync_merged_semantics_system"
)]
fn collect_container_annotations(
    queries: &mut ParamSet<(
        Query<(Entity, Option<&SemanticsProperties>), With<MergeSemanticsNode>>,
        Query<(
            Entity,
            Option<&SemanticsProperties>,
            Option<&AccessibilityNode>,
            Option<&Text>,
            Option<&MergeSemanticsNode>,
            Option<&ExcludeSemanticsNode>,
            Option<&Children>,
        )>,
        Query<&mut AccessibilityNode>,
        Query<&ChildOf>,
    )>,
) -> Vec<PendingMerge> {
    let candidates: Vec<(Entity, SemanticsProperties)> = {
        let reads = queries.p1();
        reads
            .iter()
            .filter_map(|(entity, properties, _, _, _, excluded, _)| {
                // An excluded annotation merges nowhere: its subtree is
                // already out of the tree.
                if excluded.is_some_and(|marker| marker.excluding) {
                    return None;
                }
                properties
                    .filter(|properties| !is_container_boundary(properties))
                    .map(|properties| (entity, properties.clone()))
            })
            .collect()
    };
    let mut groups: Vec<PendingMerge> = Vec::new();
    let mut by_boundary: HashMap<Entity, usize> = HashMap::new();
    for (candidate, candidate_properties) in candidates {
        let Some(boundary) = find_container_boundary(candidate, queries) else {
            continue;
        };
        if let Some(&index) = by_boundary.get(&boundary) {
            let group = &mut groups[index];
            merge_properties_into(&mut group.effective, &candidate_properties);
            if group.root != candidate && !group.hide.contains(&candidate) {
                group.hide.push(candidate);
            }
        } else {
            let boundary_properties = {
                let reads = queries.p1();
                reads
                    .get(boundary)
                    .ok()
                    .and_then(|(_, properties, _, _, _, _, _)| properties.cloned())
                    .unwrap_or_else(|| SemanticsProperties::new(Role::Group))
            };
            let mut effective = boundary_properties;
            merge_properties_into(&mut effective, &candidate_properties);
            by_boundary.insert(boundary, groups.len());
            groups.push(PendingMerge {
                root: boundary,
                effective,
                hide: vec![candidate],
            });
        }
    }
    groups
}

/// Finds the nearest strict boundary ancestor of `candidate`.
///
/// A boundary is an ancestor with `container: true` properties.
/// Returns `None` when a merge root consumes the candidate first
/// (merge roots merge every descendant, annotations included) or no
/// boundary exists above.
///
/// `ParamSet` guards cannot be held across the two read queries this
/// walk alternates between, so each step takes a short-lived guard
/// (`p3` for the parent hop, then `p1` for the ancestor's properties).
#[allow(
    clippy::type_complexity,
    reason = "mirrors the merge system's ParamSet staging; see collect_container_annotations"
)]
fn find_container_boundary(
    candidate: Entity,
    queries: &mut ParamSet<(
        Query<(Entity, Option<&SemanticsProperties>), With<MergeSemanticsNode>>,
        Query<(
            Entity,
            Option<&SemanticsProperties>,
            Option<&AccessibilityNode>,
            Option<&Text>,
            Option<&MergeSemanticsNode>,
            Option<&ExcludeSemanticsNode>,
            Option<&Children>,
        )>,
        Query<&mut AccessibilityNode>,
        Query<&ChildOf>,
    )>,
) -> Option<Entity> {
    let mut current = candidate;
    for _ in 0..MAX_ANCESTOR_WALK {
        let parent = {
            let parents = queries.p3();
            parents.get(current).ok()?.parent()
        };
        // Excluded ancestors prune the annotation with their subtree.
        let (properties, merge_node, excluded) = {
            let reads = queries.p1();
            let Ok((_, properties, _, _, merge_node, excluded, _)) = reads.get(parent) else {
                return None;
            };
            (
                properties.cloned(),
                merge_node.is_some(),
                excluded.is_some_and(|marker| marker.excluding),
            )
        };
        if excluded {
            return None;
        }
        if merge_node {
            return None;
        }
        // An `explicitChildNodes` ancestor cannot absorb annotations
        // (Flutter's `absorb` asserts `!explicitChildNodes`,
        // `semantics.dart:7062`; WP-23-5/SEM-02) and an
        // `exclude_semantics` ancestor's subtree is already pruned:
        // the walk stops at both, leaving the annotation's own node
        // standalone.
        if properties
            .as_ref()
            .is_some_and(|props| props.explicit_child_nodes || props.exclude_semantics)
        {
            return None;
        }
        if properties.as_ref().is_some_and(is_container_boundary) {
            return Some(parent);
        }
        current = parent;
    }
    None
}

/// Synchronises [`ExcludeSemanticsNode`] toggles.
///
/// WP-16/SEM-04: excluding entities (and, through the hidden-subtree
/// rule in `AccessKit`, their descendants) stay hidden across
/// properties rewrites. Clearing the toggle exposes them again in
/// the same frame.
///
/// The merge sync runs after this system and re-hides anything it
/// owns. This system runs before the merge sync in the plugin chain.
pub fn sync_excluded_semantics_system(
    mut commands: Commands,
    requested: Option<Res<AccessibilityRequested>>,
    primary_windows: Query<(), With<PrimaryWindow>>,
    mut excluded: Query<(
        Entity,
        &ExcludeSemanticsNode,
        Option<&mut AccessibilityNode>,
        Option<&SemanticsProperties>,
    )>,
) {
    let has_primary_window = primary_windows.iter().next().is_some();
    if !accessibility_sync_enabled(requested.as_deref(), has_primary_window) {
        return;
    }
    for (entity, marker, node, properties) in &mut excluded {
        if marker.excluding {
            if let Some(mut node) = node {
                if !node.0.is_hidden() {
                    node.0.set_hidden();
                }
            } else {
                let mut fresh = properties.map_or_else(
                    || Node::new(Role::Unknown),
                    SemanticsProperties::to_accesskit_node,
                );
                fresh.set_hidden();
                commands.entity(entity).insert(AccessibilityNode(fresh));
            }
        } else if let Some(mut node) = node
            && node.0.is_hidden()
        {
            node.0.clear_hidden();
        }
    }
}

/// Applies and expires [`AnnounceOverride`]s.
///
/// WP-16/SEM-06: while an override is alive it re-asserts the announced
/// message/politeness after the properties and merge syncs; on expiry
/// it restores the properties-derived
/// label/live — or, on properties-free entities, clears exactly the
/// announced values it set — and removes the override.
pub fn sync_announce_overrides_system(
    mut commands: Commands,
    time: Option<Res<Time>>,
    requested: Option<Res<AccessibilityRequested>>,
    primary_windows: Query<(), With<PrimaryWindow>>,
    mut overrides: Query<(
        Entity,
        &mut AnnounceOverride,
        Option<&mut AccessibilityNode>,
        Option<&SemanticsProperties>,
    )>,
) {
    let has_primary_window = primary_windows.iter().next().is_some();
    if !accessibility_sync_enabled(requested.as_deref(), has_primary_window) {
        return;
    }
    let delta = time.as_deref().map_or(0.0, Time::delta_secs);
    for (entity, mut announce, node, properties) in &mut overrides {
        announce.remaining_secs -= delta;
        if announce.remaining_secs <= 0.0 {
            if let Some(mut node) = node {
                if let Some(properties) = properties {
                    restore_label_live(&mut node.0, properties);
                } else {
                    if node.0.label() == Some(announce.message.as_str()) {
                        node.0.clear_label();
                    }
                    if node.0.live() == Some(announce.live) {
                        node.0.clear_live();
                    }
                }
            }
            commands.entity(entity).remove::<AnnounceOverride>();
        } else if let Some(mut node) = node {
            if node.0.label() != Some(announce.message.as_str()) {
                node.0.set_label(announce.message.as_str());
            }
            if node.0.live() != Some(announce.live) {
                node.0.set_live(announce.live);
            }
        } else {
            let mut fresh = Node::new(Role::Status);
            fresh.set_label(announce.message.as_str());
            fresh.set_live(announce.live);
            commands.entity(entity).insert(AccessibilityNode(fresh));
        }
    }
}

/// Restores the properties-derived label/live onto an expiring
/// announcement node.
fn restore_label_live(node: &mut Node, properties: &SemanticsProperties) {
    match properties
        .label
        .as_deref()
        .filter(|label| !label.is_empty())
    {
        Some(label) => node.set_label(label),
        None => node.clear_label(),
    }
    match properties.live {
        Some(live) => node.set_live(live),
        None => node.clear_live(),
    }
}

#[cfg(test)]
mod tests {
    use accesskit::{Invalid, Role, Toggled};

    use super::merge_properties_into;
    use crate::a11y::SemanticsProperties;

    #[test]
    fn merge_keeps_child_value_flags_and_actions_first_wins() {
        // SEM-04 (Flutter `getSemanticsData` merge, semantics.dart
        // :4002-4102): the child's value and ranged actions surface on
        // the merged root; root scalars win where set.
        let mut target = SemanticsProperties::new(Role::Group).label("Volume");
        let source = SemanticsProperties::slider("Level", 5.0, 0.0, 10.0)
            .checked(Toggled::True)
            .read_only(true);
        merge_properties_into(&mut target, &source);
        let node = target.to_accesskit_node();
        assert_eq!(node.label(), Some("Volume\nLevel"), "labels concatenate");
        assert_eq!(node.numeric_value(), Some(5.0));
        assert_eq!(node.toggled(), Some(Toggled::True), "child flag merges");
        assert!(node.is_read_only(), "read-only ORs into the root");
        assert!(node.supports_action(accesskit::Action::Increment));
        assert!(node.supports_action(accesskit::Action::SetValue));
    }

    #[test]
    fn merge_first_wins_and_invalid_precedence() {
        let mut target = SemanticsProperties::new(Role::Slider)
            .numeric_range(1.0, 0.0, 2.0)
            .value("own");
        let source = SemanticsProperties::slider("Other", 9.0, 0.0, 10.0)
            .value("child")
            .invalid(Invalid::Grammar)
            .heading_level(3);
        merge_properties_into(&mut target, &source);
        assert_eq!(target.value.as_deref(), Some("own"), "root value wins");
        assert_eq!(target.numeric_value, Some(1.0), "root numeric wins");
        assert_eq!(
            target.invalid,
            Some(Invalid::Grammar),
            "invalid beats absent"
        );
        assert_eq!(target.heading_level, Some(3), "heading adopted when unset");
    }

    #[test]
    fn merge_carries_wp28_semantics_fields_flags_or_scalars_first_wins() {
        use crate::a11y::{
            AttributedString, SemanticsInputType, SemanticsSortKey, SemanticsStringAttribute,
        };

        let mut target = SemanticsProperties::new(Role::Group)
            .identifier("root")
            .on_tap_hint("root tap")
            .ordinal_sort_key(1.0)
            .input_type(SemanticsInputType::Url)
            .toggled(false);
        let attributed =
            AttributedString::new("Count").with_attribute(SemanticsStringAttribute::Locale {
                start: 0,
                end: 5,
                locale: "de-DE".to_owned(),
            });
        let source = SemanticsProperties::new(Role::Unknown)
            .button(true)
            .toggled(true)
            .header(true)
            .keyboard_key(true)
            .image(true)
            .obscured(true)
            .multiline(true)
            .scopes_route(true)
            .names_route(true)
            .identifier("child")
            .traversal_parent_identifier("portal-parent")
            .traversal_child_identifier("portal-child")
            .sort_key(SemanticsSortKey::named(9.0, "late"))
            .on_tap_hint("child tap")
            .on_long_press_hint("child long")
            .input_type(SemanticsInputType::Email)
            .increased_value("3")
            .decreased_value("1")
            .attributed_label(attributed.clone())
            .attributed_value(AttributedString::new("2"))
            .attributed_hint(AttributedString::new("hint"));
        merge_properties_into(&mut target, &source);

        // Boolean flags OR (true wins), including a false target flag.
        assert_eq!(target.button, Some(true));
        assert_eq!(target.toggled, Some(true));
        assert_eq!(target.header, Some(true));
        assert_eq!(target.keyboard_key, Some(true));
        assert_eq!(target.image, Some(true));
        assert_eq!(target.obscured, Some(true));
        assert_eq!(target.multiline, Some(true));
        assert_eq!(target.scopes_route, Some(true));
        assert_eq!(target.names_route, Some(true));
        // First-wins scalars keep the target value and fill unset ones.
        assert_eq!(target.identifier.as_deref(), Some("root"));
        assert_eq!(
            target.traversal_parent_identifier.as_deref(),
            Some("portal-parent")
        );
        assert_eq!(
            target.traversal_child_identifier.as_deref(),
            Some("portal-child")
        );
        assert_eq!(target.sort_key, Some(SemanticsSortKey::new(1.0)));
        assert_eq!(target.on_tap_hint.as_deref(), Some("root tap"));
        assert_eq!(target.on_long_press_hint.as_deref(), Some("child long"));
        assert_eq!(target.input_type, Some(SemanticsInputType::Url));
        assert_eq!(target.increased_value.as_deref(), Some("3"));
        assert_eq!(target.decreased_value.as_deref(), Some("1"));
        assert_eq!(target.attributed_label, Some(attributed));
        assert_eq!(target.attributed_value, Some(AttributedString::new("2")));
        assert_eq!(target.attributed_hint, Some(AttributedString::new("hint")));
    }

    #[test]
    fn merge_does_not_mix_traversal_parent_into_a_traversal_child() {
        let mut target =
            SemanticsProperties::new(Role::Group).traversal_child_identifier("own-child");
        let source =
            SemanticsProperties::new(Role::Unknown).traversal_parent_identifier("foreign-parent");
        merge_properties_into(&mut target, &source);
        assert_eq!(target.traversal_parent_identifier, None);
        assert_eq!(
            target.traversal_child_identifier.as_deref(),
            Some("own-child")
        );
    }

    #[test]
    fn merge_joins_labels_and_attributed_with_newline_and_direction_embedding() {
        use accesskit::TextDirection as Direction;

        use crate::a11y::{AttributedString, SemanticsStringAttribute};

        let mut target = SemanticsProperties::new(Role::Group)
            .text_direction(Direction::LeftToRight)
            .label("Root")
            .attributed_label(
                AttributedString::new("Root")
                    .with_attribute(SemanticsStringAttribute::SpellOut { start: 0, end: 4 }),
            )
            .attributed_value(AttributedString::new(""));
        let source = SemanticsProperties::new(Role::Unknown)
            .text_direction(Direction::RightToLeft)
            .label("RTL")
            .attributed_label(AttributedString::new("RTL").with_attribute(
                SemanticsStringAttribute::Locale {
                    start: 0,
                    end: 3,
                    locale: "ar".to_owned(),
                },
            ))
            .attributed_value(AttributedString::new("value"));
        merge_properties_into(&mut target, &source);

        assert_eq!(target.label.as_deref(), Some("Root\n\u{202B}RTL\u{202C}"));
        let attributed = target.attributed_label.unwrap_or_default();
        assert_eq!(attributed.string, "Root\n\u{202B}RTL\u{202C}");
        assert_eq!(
            attributed.attributes,
            vec![
                SemanticsStringAttribute::SpellOut { start: 0, end: 4 },
                SemanticsStringAttribute::Locale {
                    start: 8,
                    end: 11,
                    locale: "ar".to_owned(),
                },
            ],
            "the appended span shifts past the newline and the 3-byte RLE prefix"
        );
        assert_eq!(
            target.attributed_value,
            Some(AttributedString::new("value")),
            "an empty target attributed value adopts a non-empty source"
        );

        // Target direction wins when set, and an LTR appended part under
        // an RTL target gets LRE ... PDF instead of RLE.
        let mut rtl_target = SemanticsProperties::new(Role::Group)
            .text_direction(Direction::RightToLeft)
            .label("RTL");
        let ltr_source = SemanticsProperties::new(Role::Unknown).label("LTR");
        merge_properties_into(&mut rtl_target, &ltr_source);
        assert_eq!(
            rtl_target.label.as_deref(),
            Some("RTL\nLTR"),
            "a direction-less source is not wrapped"
        );

        let mut rtl_target = SemanticsProperties::new(Role::Group)
            .text_direction(Direction::RightToLeft)
            .label("RTL");
        let ltr_source = SemanticsProperties::new(Role::Unknown)
            .text_direction(Direction::LeftToRight)
            .label("LTR");
        merge_properties_into(&mut rtl_target, &ltr_source);
        assert_eq!(
            rtl_target.label.as_deref(),
            Some("RTL\n\u{202A}LTR\u{202C}")
        );
    }
}
