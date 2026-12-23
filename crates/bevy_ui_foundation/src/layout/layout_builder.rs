//! Post-layout `LayoutBuilder`, equivalent to Flutter's `LayoutBuilder`
//! (`widgets/layout_builder.dart`) under Bevy's layout model.
//!
//! Flutter runs the builder synchronously during layout with the real
//! incoming constraints. Bevy/Taffy exposes no incoming-constraint value
//! and no synchronous layout hook, so this is the ECS-native
//! generalisation of the existing post-layout patterns
//! ([`super::OverflowBar`], the gallery preview-width sync): the system
//! consumes the reconstructed ancestor *interval* (WP-2,
//! [`super::runtime_interval`]) via
//! [`parent_probe`](super::runtime_common::parent_probe), tightens it by
//! the builder root's own [`Node`] (WP-8: a pixel/percentage extent or
//! equal resolved `min_*`/`max_*` bounds are tight for the builder, an
//! `auto`/flex-grow root stays loose), and re-runs the builder only when
//! the [`RebuildFilter`] accepts the new constraints. The plugin
//! registers it in `UiSystems::PostLayout` (WP-13/A-18).
//!
//! Consequences, all deliberate and documented here:
//!
//! * One layout-pass lag for the rebuilt subtree: a resize is
//!   observed in the same frame's `PostLayout` pass, the rebuilt
//!   children (spawned through the deferred command queue) lay out
//!   in the following pass — the same accepted lag as `OverflowBar`
//!   and the runtime sizing systems. Taffy never hands a builder the
//!   true incoming minima synchronously, so the minima are the
//!   reconstructed ones (real where the ancestor chain determines
//!   them, `0` where it breaks); no intrinsics.
//! * Measured-fallback honesty (ADAPT-06): when the interval cannot
//!   name a maximum, the measured parent content box is used only on
//!   a definite (tight/fixed) ancestor chain
//!   ([`ParentProbe::effective_max`](super::runtime_common::ParentProbe::effective_max));
//!   otherwise the maximum stays unbounded (`∞`) instead of echoing
//!   the shrink-wrapped parent size — which, under an auto parent,
//!   would be the builder child's own previous size feeding back as
//!   its "incoming" maximum.
//! * Empty builders fill `constraints.biggest` (ADAPT-08, Flutter
//!   `performLayout`: `size = constraints.biggest` when there is no
//!   child, `layout_builder.dart:444-454`): once a build has run and
//!   produced no children, the system pulls an `auto` root's [`Node`]
//!   extent up to the biggest size the resolved constraints allow on
//!   each bounded axis (outer extent = the content-box `biggest` plus
//!   the root's own padding/border), so an empty builder takes the
//!   finite incoming maximum instead of collapsing to zero.
//!   Definite chains only: a bound exists exactly where the
//!   reconstructed ancestor interval, a definite measured ancestor
//!   chain, or the measured flex/grid allocation overlay produced a
//!   finite effective maximum ([`ParentProbe::effective_max`]);
//!   through a broken chain (flex/scroll/grid under an auto ancestor
//!   with no allocation) the axis stays unbounded and no fill
//!   happens — the auto parent's measured content, which may itself
//!   be shrink-wrapped around this builder's previous size, is never
//!   echoed back as the maximum (the ADAPT-06 rule above). A
//!   definite, percentage, or flex-grow root is already sized by
//!   `bevy_ui`/Taffy and is never rewritten; the fill is withdrawn
//!   (extent back to `Auto`) when a later build produces children
//!   again. The fill lands one pass after the empty build (spawned
//!   children only become visible after the command flush). The
//!   constraints derivation reads a filled extent as the `Auto` it
//!   replaced, so the builder keeps receiving the incoming loose
//!   constraints and the fill does not re-trigger rebuilds — only
//!   the laid-out size is `biggest`, exactly as in Flutter.
//! * The root's own size comes from its children: with the default
//!   auto [`Node`] style, `bevy_ui` sizes the builder root to the
//!   built subtree exactly like Flutter's `performLayout`
//!   (`size = constrain(child)`, `layout_builder.dart:444-454`); a root
//!   with a fixed extent instead reports that extent tight (above).
//! * Legacy builders own their subtree: every rebuild first despawns
//!   the root's current children, then runs the closure with
//!   `(constraints, root, commands)`. [`LayoutBuilder::reusing`]
//!   builders instead receive the previous children and decide
//!   themselves what to keep (WP-8/A4): a child they leave untouched
//!   keeps its entity — and with it focus, scroll, and text state —
//!   across extent changes. The reusing path is the canonical one for
//!   adaptive/stateful subtrees (ADAPT-11): Flutter's builder element
//!   retains the child element on every rebuild (`updateChild`,
//!   `layout_builder.dart:247`), and the previous-generation entities
//!   handed to the reusing closure are the ECS spelling of that
//!   retention — a kept child survives rebuilds whose built widgets
//!   are "the same", with its marker, focus, scroll offset, and text
//!   state intact, while the legacy path remains for stateless
//!   subtrees that are cheap to respawn wholesale.
//! * Rebuild at unchanged constraints (ADAPT-07, Flutter's
//!   `updateShouldRebuild`/`_needsBuild`, `layout_builder.dart:52-72,
//!   176-198,267-270`): replacing the callback (a new `Arc` instance)
//!   or calling [`LayoutBuilderNode::force_rebuild`] re-runs the
//!   builder even when the constraints are bit-identical, bypassing
//!   the [`RebuildFilter`].
//! * Ambient direction, resolved per pass (WP-3/C01, ADAPT-11):
//!   every pass resolves the direction for this build through a
//!   nearest-ancestor walk — the nearest
//!   [`UiDirectionality`](crate::display::UiDirectionality) component
//!   at or above the builder root wins (the runtime track, like
//!   `nearest_media_query`), and the direction captured at spawn
//!   under a [`Directionality`](super::Directionality) scope
//!   ([`LayoutBuilderNode::direction`]) is the fallback beneath it.
//!   The resolved direction is re-pushed around the closure call and
//!   reported on [`LayoutBuilderContext::direction`]; a change of the
//!   resolved direction counts as a rebuild trigger even at unchanged
//!   constraints, mirroring Flutter's inherited-widget dependency
//!   (`Directionality.of`, `widgets/basic.dart:202-204`, read at build
//!   time by `layout_builder.dart:121-126`). On the reusing path the
//!   kept children therefore receive the new direction without a
//!   despawn; the legacy path respawns them under it, as it does for
//!   every rebuild.

use crate::numeric::non_negative_or;
use std::sync::Arc;

use super::box_constraints::BoxConstraints;
use super::flex::TextDirection;
use super::runtime_common::{
    AXES, PassThroughNode, ProbeContext, RuntimeAxis, axis_index, parent_probe, set_extent,
};
use super::runtime_flex::{FlexChildKind, FlexContainerNode};
use crate::core::{IntoUiElement, Styled, UiStyle, current_spawn_direction, with_spawn_direction};
use crate::display::{UiDirectionality, nearest_ui_directionality};
use crate::media_query::MediaQueryOrientation;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::{Commands, Query};
use bevy::math::Vec2;
use bevy::ui::{ComputedNode, Display, Node, Val};

/// The legacy builder closure invoked with the incoming constraints, the
/// builder root entity, and the command buffer to spawn children into.
///
/// Every accepted rebuild despawns the previous generation first.
pub type LayoutBuilderFn =
    Arc<dyn Fn(&BoxConstraints, Entity, &mut Commands) + Send + Sync + 'static>;

/// The replacement predicate of [`RebuildFilter::Custom`]: receives the
/// constraints of the last build and the current ones, and returns
/// whether the builder must re-run.
pub type RebuildFilterFn =
    Arc<dyn Fn(&BoxConstraints, &BoxConstraints) -> bool + Send + Sync + 'static>;

/// The reusing builder closure (WP-8/A4).
///
/// Receives the [`LayoutBuilderContext`] (current constraints, root,
/// and the previous generation's child entities) plus the command
/// buffer. The previous children are *not* despawned before the call —
/// the closure decides which of them to keep, rebuild, or despawn
/// itself, so state on a kept child (focus, scroll offset, text input)
/// survives the extent change.
pub type LayoutBuilderReuseFn =
    Arc<dyn Fn(&LayoutBuilderContext, &mut Commands) + Send + Sync + 'static>;

/// Decides whether new constraints re-run a [`LayoutBuilder`].
///
/// Flutter's `updateShouldRebuild` gate (`layout_builder.dart:52-72`):
/// the default `true` compares the new layout info with the previous
/// one (`_needsBuild || layoutInfo != _previousLayoutInfo`).
/// [`Self::EveryChange`] is the legacy bit-exact comparison on the
/// whole [`BoxConstraints`] (extrema and minima, both axes).
#[derive(Clone, Default)]
pub enum RebuildFilter {
    /// Rebuild on every bit-exact constraint change (the legacy
    /// behaviour of [`LayoutBuilder::new`]).
    #[default]
    EveryChange,
    /// Rebuild only when the orientation derived from the constraints
    /// flips (landscape iff `max_width > max_height`, unbounded axes
    /// counting as the smaller side — Flutter's
    /// `orientation_builder.dart:48-50`). Powers
    /// [`OrientationBuilder`](super::OrientationBuilder).
    OrientationOnly,
    /// Rebuild only when a constraint bound crosses a multiple of the
    /// given step (logical pixels, "dp"): a resize *within* one step
    /// reuses the previously built subtree, so a drag-resize does not
    /// respawn children per pixel. A non-finite or non-positive step
    /// behaves like [`Self::EveryChange`].
    Quantized(f32),
    /// Rebuild when the predicate accepts `(previous, current)`.
    Custom(RebuildFilterFn),
}

impl std::fmt::Debug for RebuildFilter {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EveryChange => formatter.write_str("EveryChange"),
            Self::OrientationOnly => formatter.write_str("OrientationOnly"),
            Self::Quantized(step) => formatter.debug_tuple("Quantized").field(step).finish(),
            Self::Custom(_) => formatter.write_str("Custom(<closure>)"),
        }
    }
}

/// Whether two constraints are bit-identical on every bound (the
/// legacy equality gate; `NaN` never reaches it because
/// [`BoxConstraints::new`] sanitises).
const fn constraints_bit_eq(previous: &BoxConstraints, current: &BoxConstraints) -> bool {
    previous.min_width.to_bits() == current.min_width.to_bits()
        && previous.max_width.to_bits() == current.max_width.to_bits()
        && previous.min_height.to_bits() == current.min_height.to_bits()
        && previous.max_height.to_bits() == current.max_height.to_bits()
}

/// The quantization bucket of one bound under `step` (infinite bounds
/// stay in their own bucket; `step` is pre-sanitised by the caller).
fn quantized_bucket(value: f32, step: f32) -> f32 {
    if value.is_infinite() {
        value
    } else {
        (value / step).floor()
    }
}

impl RebuildFilter {
    /// Returns whether moving from `previous` to `current` constraints
    /// should re-run the builder under this filter.
    ///
    /// Forced rebuilds ([`LayoutBuilderNode::force_rebuild`], callback
    /// replacement) bypass the filter in the system and never reach this
    /// method.
    #[must_use]
    pub fn should_rebuild(&self, previous: &BoxConstraints, current: &BoxConstraints) -> bool {
        match self {
            Self::EveryChange => !constraints_bit_eq(previous, current),
            Self::OrientationOnly => {
                orientation_from_constraints(previous) != orientation_from_constraints(current)
            }
            Self::Quantized(step) => {
                if !step.is_finite() || *step <= 0.0 {
                    return !constraints_bit_eq(previous, current);
                }
                quantized_bucket(previous.min_width, *step).to_bits()
                    != quantized_bucket(current.min_width, *step).to_bits()
                    || quantized_bucket(previous.max_width, *step).to_bits()
                        != quantized_bucket(current.max_width, *step).to_bits()
                    || quantized_bucket(previous.min_height, *step).to_bits()
                        != quantized_bucket(current.min_height, *step).to_bits()
                    || quantized_bucket(previous.max_height, *step).to_bits()
                        != quantized_bucket(current.max_height, *step).to_bits()
            }
            Self::Custom(predicate) => predicate(previous, current),
        }
    }
}

/// Derives the orientation from constraint maxima.
///
/// Mirrors Flutter's `OrientationBuilder` (`orientation_builder.dart:44-51`):
/// landscape iff `max_width > max_height`; a fully unbounded axis pair
/// is portrait (vertical scrolling is the common unbounded case), and
/// a square maximum is portrait (`media_query.dart:913-915`).
#[must_use]
pub const fn orientation_from_constraints(constraints: &BoxConstraints) -> MediaQueryOrientation {
    MediaQueryOrientation::from_size(Vec2::new(constraints.max_width, constraints.max_height))
}

/// The context a [`LayoutBuilderReuseFn`] receives on every accepted
/// rebuild.
#[derive(Debug, Clone, Copy)]
pub struct LayoutBuilderContext<'a> {
    /// The constraints the builder builds for this pass.
    pub constraints: BoxConstraints,
    /// The builder root entity to parent children under.
    pub root: Entity,
    /// The previous generation's child entities (empty on the first
    /// build). These entities still exist: the closure may keep,
    /// modify, or despawn them through `Commands`.
    pub previous_children: &'a [Entity],
    /// The text direction this pass builds under: the nearest
    /// [`UiDirectionality`](crate::display::UiDirectionality)
    /// ancestor resolved for this build, falling back to the
    /// spawn-captured direction (ADAPT-11). The same value is pushed
    /// as the ambient spawn direction around the closure call.
    pub direction: Option<TextDirection>,
}

/// The closure a [`LayoutBuilder`] runs on rebuilds.
///
/// It is either the legacy despawn-then-build callback, or the reusing
/// callback that receives the previous generation (see
/// [`LayoutBuilderContext`]).
#[derive(Clone)]
pub enum LayoutBuilderCallback {
    /// Legacy: despawn the previous children, then run the closure.
    Legacy(LayoutBuilderFn),
    /// Reusing: keep the previous children alive and let the closure
    /// decide over them.
    Reusing(LayoutBuilderReuseFn),
}

impl LayoutBuilderCallback {
    /// Whether this is the reusing (entity-preserving) callback.
    #[must_use]
    pub const fn is_reusing(&self) -> bool {
        matches!(self, Self::Reusing(_))
    }

    /// Whether both callbacks are the same `Arc` instance.
    ///
    /// This is the callback *replacement* detection for the forced-rebuild
    /// gate: a fresh closure — even one capturing new host values — is a
    /// different instance and must re-run the builder at unchanged
    /// constraints (Flutter's `updateShouldRebuild`,
    /// `layout_builder.dart:184-187`).
    fn same_instance(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Legacy(a), Self::Legacy(b)) => Arc::ptr_eq(a, b),
            (Self::Reusing(a), Self::Reusing(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl std::fmt::Debug for LayoutBuilderCallback {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Legacy(_) => formatter.write_str("Legacy(<closure>)"),
            Self::Reusing(_) => formatter.write_str("Reusing(<closure>)"),
        }
    }
}

/// Live state of a [`LayoutBuilder`]: its callback plus the constraints
/// it last built for.
///
/// `built_children` holds the children snapshot the last *legacy*
/// rebuild despawned (the system re-snapshots before every rebuild, so
/// the field is bookkeeping for hosts inspecting the previous
/// generation).
///
/// A reusing rebuild despawns nothing and leaves it empty.
#[derive(bevy::ecs::component::Component, Clone)]
pub struct LayoutBuilderNode {
    /// The rebuild callback (legacy despawn or reusing).
    pub callback: LayoutBuilderCallback,
    /// Constraints the builder last ran with; `None` until the first
    /// build. The [`RebuildFilter`] compares each pass against it.
    pub last_constraints: Option<BoxConstraints>,
    /// Children the previous legacy rebuild replaced.
    pub built_children: Vec<Entity>,
    /// Outer pixel extents `[width, height]` the system wrote to this
    /// root's [`Node`] to fill `constraints.biggest` while the builder
    /// was empty (ADAPT-08; see the module docs).
    ///
    /// `None` per axis means no fill is active on that axis; a host edit
    /// of the extent away from the stored pixel value ends the fill
    /// without the system restoring `Auto` over it. External struct
    /// literals must set the field (or use [`Self::new`]).
    pub empty_fill_extent: [Option<f32>; 2],
    /// Ambient text direction captured at spawn.
    ///
    /// [`LayoutBuilder::spawn_into`](super::LayoutBuilder) reads the spawn
    /// stack; this is `None` when the builder was spawned outside any
    /// [`Directionality`](super::Directionality) (WP-3/C01).
    ///
    /// It is the per-pass fallback (ADAPT-11): the build system resolves
    /// the effective direction as the nearest
    /// [`UiDirectionality`](crate::display::UiDirectionality) ancestor at
    /// or above the builder root, then this field. Hosts may retune it
    /// live; with no runtime ancestor directive the next pass then resolves
    /// under the new value, and a resolved-direction change re-runs the
    /// builder even at unchanged constraints.
    ///
    /// Added by WP-3: external struct literals for this component must
    /// set the field (or use [`Self::new`]).
    pub direction: Option<TextDirection>,
    /// The resolved direction the last build ran under (ADAPT-11);
    /// the system compares each pass's resolution against it and
    /// treats a difference as a rebuild trigger.
    ///
    /// Added by WP-20-1: external struct literals for this component
    /// must set the field (or use [`Self::new`]).
    pub last_direction: Option<TextDirection>,
    /// When the builder re-runs for new constraints (see
    /// [`RebuildFilter`]); [`RebuildFilter::EveryChange`] by default.
    pub rebuild_filter: RebuildFilter,
    /// Host bump counter for [`Self::force_rebuild`]: the system
    /// rebuilds (bypassing the filter) whenever it differs from
    /// [`Self::last_rebuild_generation`].
    pub rebuild_generation: u64,
    /// The [`Self::rebuild_generation`] value the last build consumed.
    pub last_rebuild_generation: u64,
    /// The callback instance the last build ran with.
    ///
    /// It is kept alive so identity comparison stays sound. Replacing
    /// [`Self::callback`] with a new `Arc` forces a rebuild at unchanged
    /// constraints (ADAPT-07).
    pub last_built_callback: Option<LayoutBuilderCallback>,
}

impl LayoutBuilderNode {
    /// Creates live state from a legacy builder closure (despawn +
    /// rebuild on every constraint change).
    #[must_use]
    pub fn new(builder: LayoutBuilderFn) -> Self {
        Self {
            callback: LayoutBuilderCallback::Legacy(builder),
            last_constraints: None,
            built_children: Vec::new(),
            empty_fill_extent: [None, None],
            direction: None,
            last_direction: None,
            rebuild_filter: RebuildFilter::EveryChange,
            rebuild_generation: 0,
            last_rebuild_generation: 0,
            last_built_callback: None,
        }
    }

    /// Creates live state from a reusing builder closure: previous
    /// children survive a rebuild unless the closure removes them.
    #[must_use]
    pub fn reusing(builder: LayoutBuilderReuseFn) -> Self {
        Self {
            callback: LayoutBuilderCallback::Reusing(builder),
            last_constraints: None,
            built_children: Vec::new(),
            empty_fill_extent: [None, None],
            direction: None,
            last_direction: None,
            rebuild_filter: RebuildFilter::EveryChange,
            rebuild_generation: 0,
            last_rebuild_generation: 0,
            last_built_callback: None,
        }
    }

    /// Sets the [`RebuildFilter`] deciding which constraint changes
    /// re-run the builder.
    #[must_use]
    pub fn with_rebuild_filter(mut self, filter: RebuildFilter) -> Self {
        self.rebuild_filter = filter;
        self
    }

    /// Requests a rebuild on the next system pass even if the
    /// constraints are unchanged and the filter would reject them.
    ///
    /// This mirrors Flutter's `_needsBuild` after a widget update with
    /// `updateShouldRebuild() == true` (`layout_builder.dart:190-211`).
    /// Use it after changing state the closure captures by shared
    /// reference: the `Arc` identity is unchanged in that case, so the
    /// automatic replacement detection cannot see the change.
    pub const fn force_rebuild(&mut self) {
        self.rebuild_generation = self.rebuild_generation.wrapping_add(1);
    }
}

impl std::fmt::Debug for LayoutBuilderNode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LayoutBuilderNode")
            .field("callback", &self.callback)
            .field("last_constraints", &self.last_constraints)
            .field("built_children", &self.built_children)
            .field("empty_fill_extent", &self.empty_fill_extent)
            .field("direction", &self.direction)
            .field("last_direction", &self.last_direction)
            .field("rebuild_filter", &self.rebuild_filter)
            .field("rebuild_generation", &self.rebuild_generation)
            .field("last_rebuild_generation", &self.last_rebuild_generation)
            .field("last_built_callback", &self.last_built_callback)
            .finish()
    }
}

/// Builds its children from the incoming constraints, equivalent to
/// Flutter's `LayoutBuilder` (see the module docs for the post-layout
/// semantics and the one-pass lag).
pub struct LayoutBuilder {
    style: UiStyle,
    callback: LayoutBuilderCallback,
    rebuild_filter: RebuildFilter,
}

impl LayoutBuilder {
    /// Creates a layout builder root running `builder` whenever the
    /// incoming constraints change (bit-exact, the legacy behaviour).
    ///
    /// The closure receives the incoming constraints (reconstructed
    /// ancestor interval tightened by this root's own [`Node`]; see the
    /// module docs), the root entity to parent children under, and the
    /// command buffer. It runs once on the first frame and again on
    /// every accepted change; the previous children are despawned
    /// first. A build that produces no children fills
    /// `constraints.biggest` on each bounded axis (ADAPT-08; see the
    /// module docs for the definite-chain rule). This is the legacy
    /// path, kept for stateless subtrees:
    /// prefer [`Self::reusing`] — the canonical path for
    /// adaptive/stateful subtrees (ADAPT-11) — to keep child entities
    /// (and their state) across rebuilds, and use
    /// [`Self::rebuild_filter`] to coarsen the change gate.
    #[must_use]
    pub fn new(
        builder: impl Fn(&BoxConstraints, Entity, &mut Commands) + Send + Sync + 'static,
    ) -> Self {
        Self {
            style: UiStyle::default(),
            callback: LayoutBuilderCallback::Legacy(Arc::new(builder)),
            rebuild_filter: RebuildFilter::EveryChange,
        }
    }

    /// Creates a layout builder from a shared legacy closure.
    #[must_use]
    pub fn from_arc(builder: LayoutBuilderFn) -> Self {
        Self {
            style: UiStyle::default(),
            callback: LayoutBuilderCallback::Legacy(builder),
            rebuild_filter: RebuildFilter::EveryChange,
        }
    }

    /// Creates a layout builder whose closure keeps previous children.
    ///
    /// On a rebuild the closure receives a [`LayoutBuilderContext`] with
    /// the previous generation's entities and decides itself what
    /// survives (WP-8/A4). A child left untouched keeps its entity —
    /// focus, scroll, and selection state included — across extent
    /// changes such as a window drag-resize. This is the canonical
    /// constructor for adaptive and stateful subtrees (ADAPT-11):
    /// Flutter retains the child element across builder rebuilds
    /// (`layout_builder.dart:247`); here the closure spells "the same
    /// widgets" by keeping the previous entities. A resolved-direction
    /// change also re-runs this closure (with the new direction on the
    /// context and pushed as the ambient spawn direction) while the
    /// kept children stay alive unless the closure removes them.
    #[must_use]
    pub fn reusing(
        builder: impl Fn(&LayoutBuilderContext, &mut Commands) + Send + Sync + 'static,
    ) -> Self {
        Self {
            style: UiStyle::default(),
            callback: LayoutBuilderCallback::Reusing(Arc::new(builder)),
            rebuild_filter: RebuildFilter::EveryChange,
        }
    }

    /// Creates a reusing layout builder from a shared closure.
    #[must_use]
    pub fn reusing_from_arc(builder: LayoutBuilderReuseFn) -> Self {
        Self {
            style: UiStyle::default(),
            callback: LayoutBuilderCallback::Reusing(builder),
            rebuild_filter: RebuildFilter::EveryChange,
        }
    }

    /// Sets the [`RebuildFilter`] deciding which constraint changes
    /// re-run the builder.
    ///
    /// For example, [`RebuildFilter::Quantized`] keeps a drag-resize
    /// inside one step from respawning the subtree per pixel (Flutter's
    /// `updateShouldRebuild` slot).
    #[must_use]
    pub fn rebuild_filter(mut self, filter: RebuildFilter) -> Self {
        self.rebuild_filter = filter;
        self
    }

    /// Alias of [`Self::rebuild_filter`].
    #[must_use]
    pub fn with_rebuild_filter(self, filter: RebuildFilter) -> Self {
        self.rebuild_filter(filter)
    }
}

impl std::fmt::Debug for LayoutBuilder {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LayoutBuilder")
            .field("style", &self.style)
            .field("callback", &self.callback)
            .field("rebuild_filter", &self.rebuild_filter)
            .finish_non_exhaustive()
    }
}

impl Styled for LayoutBuilder {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl IntoUiElement for LayoutBuilder {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            callback,
            rebuild_filter,
        } = self;
        let root = style.spawn_node_entity(commands, parent);
        // WP-3/C01 capture point: this `spawn_into` runs inside the
        // synchronous spawn recursion, so the ambient stack already holds
        // the enclosing `Directionality` (if any). The deferred rebuild
        // re-pushes this value around the closure call.
        let mut node = match callback {
            LayoutBuilderCallback::Legacy(builder) => LayoutBuilderNode::new(builder),
            LayoutBuilderCallback::Reusing(builder) => LayoutBuilderNode::reusing(builder),
        };
        node.direction = current_spawn_direction();
        node.rebuild_filter = rebuild_filter;
        commands.entity(root).insert(node);
        root
    }
}

/// Resolves one style extent/bound to logical pixels against a
/// percentage base.
///
/// Pixel values resolve directly (negatives clamp to `0`, the crate's
/// sanitiser rule) and percentages resolve against the base when one is
/// known. `Auto`, viewport/font units, and percentages against an unknown
/// base stay unresolved (`None`).
fn resolve_val(value: Val, percent_base: Option<f32>) -> Option<f32> {
    match value {
        Val::Px(px) if px.is_finite() => Some(px.max(0.0)),
        Val::Percent(percent) if percent.is_finite() && percent >= 0.0 => {
            percent_base.map(|base| percent / 100.0 * base)
        }
        _ => None,
    }
}

/// Whether an extent `Val` is definite by kind (pixel or non-negative
/// percentage).
///
/// A definite kind may still be unresolvable to pixels (a percentage
/// against an unknown base); the measured own size then supplies the
/// point.
fn is_definite_kind(value: Val) -> bool {
    match value {
        Val::Px(px) => px.is_finite(),
        Val::Percent(percent) => percent.is_finite() && percent >= 0.0,
        _ => false,
    }
}

/// One axis of a [`Node`] whose constraints are being derived.
struct OwnAxisStyle {
    extent: Val,
    min_bound: Val,
    max_bound: Val,
}

/// Snapshots one axis of `node` (its extent and `min_*`/`max_*` bounds).
const fn own_axis_style(node: &Node, axis: RuntimeAxis) -> OwnAxisStyle {
    let min_bound = match axis {
        RuntimeAxis::Width => node.min_width,
        RuntimeAxis::Height => node.min_height,
    };
    OwnAxisStyle {
        extent: axis.extent(node),
        min_bound,
        max_bound: axis.max_extent(node),
    }
}

/// Total pixel padding plus border of `node` on `axis`.
///
/// Percentage edges resolve against `percent_base`; `Auto` edges are `0`
/// in Taffy. An unresolvable edge (viewport unit, percentage against an
/// unknown base) makes the total `0.0` — the deflation is skipped on that
/// axis rather than guessed.
fn padding_border_total(node: &Node, axis: RuntimeAxis, percent_base: Option<f32>) -> f32 {
    let edges = match axis {
        RuntimeAxis::Width => [
            node.padding.left,
            node.padding.right,
            node.border.left,
            node.border.right,
        ],
        RuntimeAxis::Height => [
            node.padding.top,
            node.padding.bottom,
            node.border.top,
            node.border.bottom,
        ],
    };
    let mut total = 0.0_f32;
    for edge in edges {
        let resolved = match edge {
            Val::Auto => Some(0.0),
            Val::Px(px) if px.is_finite() => Some(px.max(0.0)),
            Val::Percent(percent) if percent.is_finite() && percent >= 0.0 => {
                percent_base.map(|base| percent / 100.0 * base)
            }
            _ => None,
        };
        let Some(resolved) = resolved else {
            return 0.0;
        };
        total += resolved;
    }
    total
}

/// One axis of the derived builder constraints, before deflation by
/// the root's own padding/border.
struct AxisResult {
    min: f32,
    max: f32,
    /// Whether this axis still needs the own padding/border deflation
    /// (a measured own content-box point is already deflated).
    deflate: bool,
}

/// Derives one axis of the constraints a builder receives from its own
/// root style.
///
/// A definite extent (pixel/percentage) or equal resolved `min_*`/`max_*`
/// bounds are tight at that point (capped by the incoming maximum only,
/// as in `runtime_interval`); an `auto` or flex-grow root stays loose
/// between the incoming bounds cut by its own `min_*`/`max_*`.
///
/// `own` is the root's measured content-box extent (this frame's layout,
/// logical pixels) and supplies the tight point when a percentage extent
/// cannot resolve against the incoming maximum, or when layout allocated
/// the root less than its style extent (flex shrink): the measured content
/// box is what the built children actually live in.
fn apply_own_axis(
    node: &Node,
    axis: RuntimeAxis,
    own: Option<f32>,
    base_min: f32,
    base_max: f32,
    fill_extent: Option<f32>,
) -> AxisResult {
    let style = own_axis_style(node, axis);
    // ADAPT-08: an extent the empty fill itself wrote (still matching
    // `fill_extent`) reads as the `Auto` it replaced — the fill sizes
    // the empty root to `biggest` for layout, but the constraints the
    // builder receives must stay the incoming loose ones (Flutter's
    // builder sees its incoming constraints; only the resulting
    // *size* is `biggest`).
    let extent = match (style.extent, fill_extent) {
        (Val::Px(px), Some(fill)) if px.to_bits() == fill.to_bits() => Val::Auto,
        (extent, _) => extent,
    };
    let percent_base = base_max.is_finite().then_some(base_max);
    let resolved_extent = resolve_val(extent, percent_base);
    let min_bound = resolve_val(style.min_bound, percent_base);
    let max_bound = resolve_val(style.max_bound, percent_base);
    let extent_definite = is_definite_kind(extent);
    let tight_bounds =
        matches!((min_bound, max_bound), (Some(lo), Some(hi)) if lo.to_bits() == hi.to_bits());
    // An auto, flex-growing root is sized by its parent's allocation,
    // which this reconstruction must not guess into a tight point.
    let grow_loose =
        node.flex_grow.is_finite() && node.flex_grow > 0.0 && matches!(extent, Val::Auto);
    let definite_point = if grow_loose {
        None
    } else if extent_definite {
        resolved_extent
    } else if tight_bounds {
        min_bound
    } else {
        None
    };
    let tight_relevant = (extent_definite || tight_bounds) && !grow_loose;
    if tight_relevant {
        // The tight point is capped by the incoming maximum only: the
        // received *minimum* never raises an explicit extent, because
        // a definite ancestor box reconstructed as "tight" is loose
        // for its children in Taffy (the same rule
        // `runtime_interval::own_interval` applies to ancestors) — a
        // `Px(200)` root inside a definite 800px parent is 200 wide,
        // not enforced up to 800.
        if let Some(own_value) = own {
            let point = own_value.min(base_max);
            return AxisResult {
                min: point,
                max: point,
                deflate: false,
            };
        }
        if let Some(point) = definite_point {
            let point = point.min(base_max);
            return AxisResult {
                min: point,
                max: point,
                deflate: true,
            };
        }
    }
    let min = base_min.max(min_bound.unwrap_or(0.0));
    let max = base_max.min(max_bound.unwrap_or(f32::INFINITY));
    AxisResult {
        min,
        max,
        deflate: true,
    }
}

/// Tightens the incoming `base` constraints by the builder root's own
/// [`Node`] style (see [`apply_own_axis`]) and deflates the result by
/// the root's pixel padding/border.
///
/// The built children live in the root's content box. `own` is the
/// root's measured content extent (logical pixels; infinite components
/// count as unknown).
fn apply_own_node(
    node: &Node,
    own: Option<Vec2>,
    base: BoxConstraints,
    empty_fill: [Option<f32>; 2],
) -> BoxConstraints {
    // A zero measured component counts as unknown: Bevy inserts a
    // default (zero-size) `ComputedNode` with every `Node` spawn, so
    // `0.0` is the pre-layout placeholder rather than a measurement
    // (a style-tight `Px(0)` still resolves through `definite_point`).
    let own_axis = |axis: RuntimeAxis| -> Option<f32> {
        let value = match axis {
            RuntimeAxis::Width => own?.x,
            RuntimeAxis::Height => own?.y,
        };
        (value.is_finite() && value > 0.0).then_some(value)
    };
    let width = apply_own_axis(
        node,
        RuntimeAxis::Width,
        own_axis(RuntimeAxis::Width),
        base.min_width,
        base.max_width,
        empty_fill[axis_index(RuntimeAxis::Width)],
    );
    let height = apply_own_axis(
        node,
        RuntimeAxis::Height,
        own_axis(RuntimeAxis::Height),
        base.min_height,
        base.max_height,
        empty_fill[axis_index(RuntimeAxis::Height)],
    );
    let mut result = BoxConstraints::new(width.min, width.max, height.min, height.max);
    let deflate_width = if width.deflate {
        padding_border_total(
            node,
            RuntimeAxis::Width,
            base.max_width.is_finite().then_some(base.max_width),
        )
    } else {
        0.0
    };
    let deflate_height = if height.deflate {
        padding_border_total(
            node,
            RuntimeAxis::Height,
            base.max_height.is_finite().then_some(base.max_height),
        )
    } else {
        0.0
    };
    result = result.deflate(deflate_width, deflate_height);
    result
}

/// Pure helper deriving builder constraints from a root [`Node`].
///
/// The parent content extent (`parent`, logical pixels;
/// `None`/infinite components are unbounded) is the incoming maximum,
/// the root's own measured content extent (`own`) supplies tight
/// points layout already decided, and the root style
/// tightens/cuts/deflates as in `apply_own_node`. A pixel-width
/// root is tight on width; an `auto`/flex-grow root stays loose.
#[must_use]
pub fn constraints_from_node(
    node: &Node,
    own: Option<Vec2>,
    parent: Option<Vec2>,
) -> BoxConstraints {
    let parent_axis = |axis: RuntimeAxis| -> f32 {
        let value = match axis {
            RuntimeAxis::Width => parent.map_or(f32::INFINITY, |size| size.x),
            RuntimeAxis::Height => parent.map_or(f32::INFINITY, |size| size.y),
        };
        non_negative_or(value, f32::INFINITY)
    };
    let base = BoxConstraints::new(
        0.0,
        parent_axis(RuntimeAxis::Width),
        0.0,
        parent_axis(RuntimeAxis::Height),
    );
    apply_own_node(node, own, base, [None, None])
}

/// The outer pixel extent an empty builder root fills on `axis` so its
/// content box reaches `biggest`, or `None` when the axis must not be
/// filled.
///
/// This is ADAPT-08 (`constraints.biggest` on that axis). No fill happens
/// when the biggest size is unbounded or zero (a broken ancestor chain —
/// the measured auto parent is never echoed, see the module docs), the
/// root is `Display::None`, or `bevy_ui`/Taffy already sizes the axis (a
/// definite or percentage extent, or an `auto` flex-grow root the parent
/// space-fills). An extent this system itself filled (`fill_applied`
/// still matches the style) stays eligible so a changed maximum re-fills
/// instead of stranding the old pixel size. Percentage padding/border
/// resolves against `biggest` itself — the documented approximation for
/// that edge kind.
fn empty_fill_axis_extent(
    node: &Node,
    axis: RuntimeAxis,
    fill_applied: Option<f32>,
    biggest: f32,
) -> Option<f32> {
    if matches!(node.display, Display::None) || !biggest.is_finite() || biggest <= 0.0 {
        return None;
    }
    let extent = axis.extent(node);
    let ours = fill_applied
        .filter(|px| matches!(extent, Val::Px(current) if current.to_bits() == px.to_bits()));
    if ours.is_none() {
        if !matches!(extent, Val::Auto) {
            return None;
        }
        if node.flex_grow.is_finite() && node.flex_grow > 0.0 {
            return None;
        }
    }
    let outer = biggest + padding_border_total(node, axis, Some(biggest));
    outer.is_finite().then_some(outer.max(0.0))
}

/// Resolves the constraints one `LayoutBuilder` (or orientation
/// builder) root receives this pass.
///
/// It is the reconstructed ancestor interval ([`parent_probe`], with the
/// ADAPT-06 definite-chain fallback for the maximum) tightened by the
/// root's own [`Node`] style against its measured content box. A root
/// without a parent receives the loose unbounded interval (its own style
/// still applies).
pub(super) fn resolve_builder_constraints(
    entity: Entity,
    parents: &Query<&ChildOf>,
    children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    viewport: Vec2,
) -> BoxConstraints {
    resolve_builder_constraints_with_fill(
        entity,
        parents,
        children,
        computed,
        nodes,
        flex_containers,
        flex_children,
        pass_throughs,
        [None, None],
        viewport,
    )
}

/// [`resolve_builder_constraints`] with the ADAPT-08 empty-fill
/// extents of a [`LayoutBuilderNode`].
///
/// An extent the fill itself wrote reads as the `Auto` it replaced, so
/// the filled root's builder keeps receiving the incoming loose
/// constraints (only its laid-out size is `biggest`).
#[allow(
    clippy::too_many_arguments,
    reason = "ECS query set threaded explicitly, like `resolve_builder_constraints`"
)]
pub(super) fn resolve_builder_constraints_with_fill(
    entity: Entity,
    parents: &Query<&ChildOf>,
    children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    empty_fill: [Option<f32>; 2],
    viewport: Vec2,
) -> BoxConstraints {
    let base = parent_probe(
        entity,
        parents,
        children,
        computed,
        nodes,
        flex_containers,
        flex_children,
        pass_throughs,
        viewport,
    )
    .map_or_else(BoxConstraints::default, |probe| {
        let interval_width = probe.interval(RuntimeAxis::Width);
        let interval_height = probe.interval(RuntimeAxis::Height);
        BoxConstraints::new(
            interval_width.min.unwrap_or(0.0),
            probe
                .effective_max(RuntimeAxis::Width)
                .unwrap_or(f32::INFINITY),
            interval_height.min.unwrap_or(0.0),
            probe
                .effective_max(RuntimeAxis::Height)
                .unwrap_or(f32::INFINITY),
        )
    });
    let own_content = computed.get(entity).ok().map(|computed_node| {
        let content = computed_node.content_box();
        let inverse = computed_node.inverse_scale_factor();
        Vec2::new(
            non_negative_or(content.width() * inverse, f32::INFINITY),
            non_negative_or(content.height() * inverse, f32::INFINITY),
        )
    });
    nodes.get(entity).map_or(base, |node| {
        apply_own_node(node, own_content, base, empty_fill)
    })
}

/// Resolves the text direction one builder pass builds under
/// (ADAPT-11).
///
/// It is the nearest
/// [`UiDirectionality`](crate::display::UiDirectionality) at or above
/// `entity` (runtime track, the `nearest_media_query` walk), falling
/// back to the spawn-captured direction. Shared by the layout- and
/// orientation-builder systems.
pub(super) fn resolve_builder_direction(
    entity: Entity,
    directions: &Query<&UiDirectionality>,
    parents: &Query<&ChildOf>,
    captured: Option<TextDirection>,
) -> Option<TextDirection> {
    nearest_ui_directionality(entity, directions, parents).or(captured)
}

/// Rebuilds [`LayoutBuilder`] subtrees whose incoming constraints
/// changed (or whose rebuild was forced).
///
/// Registered by `UiFoundationPlugin` in `UiSystems::PostLayout`
/// (WP-13/A-18), like `update_overflow_bars_system`: the parent
/// [`ComputedNode`] read is this frame's fresh layout, so a resize
/// rebuilds in the same frame's `PostLayout` pass and the new
/// children lay out in the pass after that.
///
/// The gate is the node's [`RebuildFilter`] over the full resolved
/// [`BoxConstraints`] (the legacy default compares bit-exactly, minima
/// included — a minimum-only change rebuilds too), plus the
/// forced-rebuild inputs: a bumped
/// [`LayoutBuilderNode::rebuild_generation`], a replaced callback
/// instance (ADAPT-07), and a change of the per-pass resolved text
/// direction (ADAPT-11, the runtime
/// [`UiDirectionality`](crate::display::UiDirectionality) track).
///
/// Legacy callbacks despawn the previous generation first; reusing
/// callbacks receive it in the [`LayoutBuilderContext`] and keep it
/// alive unless they remove it. On every pass (rebuild or not) the
/// system also maintains the ADAPT-08 empty fill described in the module
/// docs: an `auto` root whose last build produced no children is pulled
/// up to `constraints.biggest` on each bounded axis.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system parameters are injected by position; grouping them would invent a throwaway config type"
)]
#[allow(
    clippy::too_many_lines,
    reason = "the rebuild gate, direction re-run, empty-fill maintenance, and callback dispatch share the one builder sweep"
)]
pub fn update_layout_builders_system(
    parents: Query<&ChildOf>,
    computed: Query<&ComputedNode>,
    children: Query<&Children>,
    directions: Query<&UiDirectionality>,
    mut builders: Query<(Entity, &mut LayoutBuilderNode)>,
    mut nodes: Query<&mut Node>,
    flex_containers: Query<&FlexContainerNode>,
    flex_children: Query<&FlexChildKind>,
    pass_throughs: Query<&PassThroughNode>,
    mut commands: Commands,
    context: ProbeContext,
) {
    for (entity, mut node) in &mut builders {
        let constraints = resolve_builder_constraints_with_fill(
            entity,
            &parents,
            &children,
            &computed,
            &nodes,
            &flex_containers,
            &flex_children,
            &pass_throughs,
            node.empty_fill_extent,
            context.viewport_for(entity),
        );
        // ADAPT-11: resolve the direction for this pass (nearest
        // runtime ancestor over the spawn capture); a change from the
        // last build's direction re-runs the builder at unchanged
        // constraints, like Flutter's `Directionality` dependency.
        let direction = resolve_builder_direction(entity, &directions, &parents, node.direction);
        let direction_changed = node.last_constraints.is_some() && node.last_direction != direction;
        let forced = direction_changed
            || node.rebuild_generation != node.last_rebuild_generation
            || node
                .last_built_callback
                .as_ref()
                .is_none_or(|last| !last.same_instance(&node.callback));
        let should_rebuild = forced
            || node
                .last_constraints
                .is_none_or(|last| node.rebuild_filter.should_rebuild(&last, &constraints));

        // Snapshot the previous generation (builder-owned subtree)
        // before the gate: the empty-fill maintenance below reads it
        // even on passes that do not rebuild (ADAPT-08). Legacy
        // rebuilds despawn it further down; reusing rebuilds hand it
        // to the closure untouched.
        let previous: Vec<Entity> = children.get(entity).map_or_else(
            |_| Vec::new(),
            |children| children.iter().copied().collect(),
        );

        // ADAPT-08 empty fill (see the module docs): only after a
        // build has run (`last_constraints` set) can an empty subtree
        // mean "the builder built nothing" rather than "not built
        // yet" — children spawned by the previous build are visible
        // only now, after the command flush. Runs on every pass,
        // rebuild or not; a fill written here tightens the extent
        // the *next* pass resolves, which settles the fill instead
        // of oscillating (the stored pixel value stays eligible).
        if node.last_constraints.is_some() {
            let biggest = constraints.biggest();
            for axis in AXES {
                let slot = axis_index(axis);
                let applied = node.empty_fill_extent[slot];
                let axis_biggest = match axis {
                    RuntimeAxis::Width => biggest.x,
                    RuntimeAxis::Height => biggest.y,
                };
                let desired = if previous.is_empty() {
                    nodes.get(entity).ok().and_then(|style| {
                        empty_fill_axis_extent(style, axis, applied, axis_biggest)
                    })
                } else {
                    None
                };
                if let Ok(mut style) = nodes.get_mut(entity) {
                    match desired {
                        Some(px) => {
                            let current = axis.extent(&style);
                            if !matches!(current, Val::Px(value) if value.to_bits() == px.to_bits())
                            {
                                set_extent(&mut style, axis, Val::Px(px));
                            }
                            node.empty_fill_extent[slot] = Some(px);
                        }
                        None => {
                            if let Some(px) = applied {
                                let current = axis.extent(&style);
                                if matches!(current, Val::Px(value) if value.to_bits() == px.to_bits())
                                {
                                    set_extent(&mut style, axis, Val::Auto);
                                }
                                node.empty_fill_extent[slot] = None;
                            }
                        }
                    }
                }
            }
        }

        if !should_rebuild {
            continue;
        }
        let callback = node.callback.clone();
        node.last_constraints = Some(constraints);
        node.last_direction = direction;
        node.last_rebuild_generation = node.rebuild_generation;
        node.last_built_callback = Some(node.callback.clone());

        // Push the direction resolved for this pass (ADAPT-11; the
        // spawn capture of WP-3/C01 is its fallback) so the rebuilt
        // subtree resolves start/end under the current ancestor
        // direction, even though this system runs outside any spawn
        // recursion.
        match callback {
            LayoutBuilderCallback::Legacy(builder) => {
                for child in &previous {
                    commands.entity(*child).despawn();
                }
                node.built_children = previous;
                with_spawn_direction(direction, || {
                    builder(&constraints, entity, &mut commands);
                });
            }
            LayoutBuilderCallback::Reusing(builder) => {
                node.built_children = Vec::new();
                let context = LayoutBuilderContext {
                    constraints,
                    root: entity,
                    previous_children: &previous,
                    direction,
                };
                with_spawn_direction(direction, || {
                    builder(&context, &mut commands);
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        LayoutBuilder, LayoutBuilderCallback, LayoutBuilderNode, RebuildFilter,
        constraints_from_node, orientation_from_constraints, update_layout_builders_system,
    };
    use crate::core::IntoUiElement;
    use crate::layout::BoxConstraints;
    use crate::media_query::MediaQueryOrientation;
    use bevy::app::{App, Update};
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ecs::system::Commands;
    use bevy::math::Vec2;
    use bevy::prelude::Entity;
    use bevy::ui::{ComputedNode, Node, UiRect, Val};
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    fn set_parent_size(app: &mut App, parent: Entity, size: Vec2) {
        app.world_mut().entity_mut(parent).insert(ComputedNode {
            size,
            ..Default::default()
        });
    }

    #[test]
    fn constraints_from_node_pixel_extent_is_tight_and_grow_is_loose() {
        // WP-8/A3: a pixel-width root hands the builder a tight width
        // (Flutter `hasTightWidth`); the auto height stays loose up to
        // the parent content maximum.
        let node = Node {
            width: Val::Px(200.0),
            height: Val::Auto,
            ..Default::default()
        };
        let constraints = constraints_from_node(&node, None, Some(Vec2::new(800.0, 600.0)));
        assert_eq!(constraints.min_width, 200.0);
        assert_eq!(constraints.max_width, 200.0);
        assert!(constraints.has_tight_width());
        assert_eq!(constraints.min_height, 0.0);
        assert_eq!(constraints.max_height, 600.0);

        // Percent extent resolves against the parent content.
        let node = Node {
            width: Val::Percent(25.0),
            ..Default::default()
        };
        let constraints = constraints_from_node(&node, None, Some(Vec2::new(800.0, 600.0)));
        assert!(constraints.has_tight_width());
        assert_eq!(constraints.max_width, 200.0);

        // A flex-grow child is allocated by its parent — never tight,
        // even with a measured own size from layout.
        let node = Node {
            width: Val::Auto,
            flex_grow: 1.0,
            ..Default::default()
        };
        let constraints = constraints_from_node(
            &node,
            Some(Vec2::new(100.0, 50.0)),
            Some(Vec2::new(800.0, 600.0)),
        );
        assert!(!constraints.has_tight_width());
        assert_eq!(constraints.min_width, 0.0);
        assert_eq!(constraints.max_width, 800.0);
    }

    #[test]
    fn constraints_from_node_tight_bounds_own_fallback_and_padding_deflate() {
        // Equal resolved min/max bounds are tight without an extent.
        let node = Node {
            width: Val::Auto,
            min_width: Val::Px(150.0),
            max_width: Val::Px(150.0),
            ..Default::default()
        };
        let constraints = constraints_from_node(&node, None, Some(Vec2::new(800.0, 600.0)));
        assert!(constraints.has_tight_width());
        assert_eq!(constraints.max_width, 150.0);

        // A percentage extent against an unknown parent falls back to
        // the measured own content box (this frame's layout result).
        let node = Node {
            width: Val::Percent(50.0),
            ..Default::default()
        };
        let constraints = constraints_from_node(&node, Some(Vec2::new(333.0, 10.0)), None);
        assert!(constraints.has_tight_width());
        assert_eq!(constraints.max_width, 333.0);

        // Pixel padding deflates the tight point: children live in the
        // content box (200 - 10 - 10).
        let node = Node {
            width: Val::Px(200.0),
            padding: UiRect::px(10.0, 10.0, 0.0, 0.0),
            ..Default::default()
        };
        let constraints = constraints_from_node(&node, None, Some(Vec2::new(800.0, 600.0)));
        assert!(constraints.has_tight_width());
        assert_eq!(constraints.max_width, 180.0);
    }

    #[test]
    fn rebuild_filters_quantized_orientation_and_custom() {
        // Quantized(8dp): 200 -> 203 stays in bucket 25, 208 crosses
        // into bucket 26 (WP-8 acceptance: sub-step resize, no rebuild).
        let previous = BoxConstraints::tight(200.0, 100.0);
        let same_bucket = BoxConstraints::tight(203.0, 100.0);
        let next_bucket = BoxConstraints::tight(208.0, 100.0);
        let quantized = RebuildFilter::Quantized(8.0);
        assert!(!quantized.should_rebuild(&previous, &same_bucket));
        assert!(quantized.should_rebuild(&previous, &next_bucket));
        // A degenerate step falls back to the bit-exact comparison.
        assert!(RebuildFilter::Quantized(0.0).should_rebuild(&previous, &same_bucket));

        // OrientationOnly: aspect-preserving resize is silent, a flip
        // of the maxima relation rebuilds exactly once per crossing.
        let landscape = BoxConstraints::new(0.0, 400.0, 0.0, 300.0);
        let still_landscape = BoxConstraints::new(0.0, 420.0, 0.0, 300.0);
        let portrait = BoxConstraints::new(0.0, 400.0, 0.0, 500.0);
        assert!(!RebuildFilter::OrientationOnly.should_rebuild(&landscape, &still_landscape));
        assert!(RebuildFilter::OrientationOnly.should_rebuild(&landscape, &portrait));

        // Custom predicates receive (previous, current) verbatim.
        let custom = RebuildFilter::Custom(Arc::new(|previous, current| {
            previous.min_width.to_bits() != current.min_width.to_bits()
        }));
        let min_changed = BoxConstraints::new(10.0, 400.0, 0.0, 300.0);
        assert!(custom.should_rebuild(&landscape, &min_changed));
        assert!(!custom.should_rebuild(&landscape, &still_landscape));

        // EveryChange is bit-exact: identical constraints never rebuild.
        assert!(!RebuildFilter::EveryChange.should_rebuild(&landscape, &landscape));
    }

    #[test]
    fn orientation_from_constraints_matches_flutter() {
        // `orientation_builder.dart:48-50`: landscape iff
        // maxWidth > maxHeight; unbounded pairs and squares are portrait.
        let unbounded = BoxConstraints::default();
        assert_eq!(
            orientation_from_constraints(&unbounded),
            MediaQueryOrientation::Portrait
        );
        assert_eq!(
            orientation_from_constraints(&BoxConstraints::new(0.0, f32::INFINITY, 0.0, 600.0)),
            MediaQueryOrientation::Landscape
        );
        assert_eq!(
            orientation_from_constraints(&BoxConstraints::new(0.0, 600.0, 0.0, f32::INFINITY)),
            MediaQueryOrientation::Portrait
        );
        assert_eq!(
            orientation_from_constraints(&BoxConstraints::tight(600.0, 600.0)),
            MediaQueryOrientation::Portrait
        );
        assert_eq!(
            orientation_from_constraints(&BoxConstraints::tight(800.0, 600.0)),
            MediaQueryOrientation::Landscape
        );
    }

    #[test]
    fn layout_builder_rebuilds_only_on_extent_change() {
        let builds = Arc::new(AtomicUsize::new(0));
        let builds_in_builder = Arc::clone(&builds);
        let mut app = App::new();
        app.add_systems(Update, update_layout_builders_system);

        let parent = app
            .world_mut()
            .spawn(Node {
                width: Val::Px(200.0),
                height: Val::Px(100.0),
                ..Default::default()
            })
            .id();
        set_parent_size(&mut app, parent, Vec2::new(200.0, 100.0));

        let root = app
            .world_mut()
            .spawn((
                ChildOf(parent),
                LayoutBuilderNode::new(Arc::new(
                    move |constraints, root, commands: &mut Commands| {
                        builds_in_builder.fetch_add(1, Ordering::SeqCst);
                        // WP-2: the pixel-sized parent is a tight box, so
                        // the builder receives the real minimum (equal
                        // to the maximum) instead of the old always-loose
                        // `0`.
                        assert_eq!(constraints.min_width, constraints.max_width);
                        assert!(constraints.min_width >= 200.0);
                        commands.spawn((ChildOf(root), Node::default()));
                    },
                )),
            ))
            .id();
        let _ = root;

        app.update();
        assert_eq!(builds.load(Ordering::SeqCst), 1);

        // Same extent: the equality gate keeps the builder idle.
        app.update();
        assert_eq!(builds.load(Ordering::SeqCst), 1);

        // Resize: exactly one rebuild. A pixel-sized parent resizes by
        // style (the interval source), with the measured size following.
        if let Some(mut node) = app.world_mut().entity_mut(parent).get_mut::<Node>() {
            node.width = Val::Px(320.0);
        }
        set_parent_size(&mut app, parent, Vec2::new(320.0, 100.0));
        app.update();
        assert_eq!(builds.load(Ordering::SeqCst), 2);
        app.update();
        assert_eq!(builds.load(Ordering::SeqCst), 2);
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "test mutex poison is a hard test failure"
    )]
    fn layout_builder_rebuilds_on_minimum_change_with_same_maximum() {
        // Regression: the rebuild gate compared only the effective
        // maxima, so a parent `min_*` change that left the maximum
        // (and the measured content) untouched never re-ran the
        // builder even though it receives the minima as constraints.
        let builds = Arc::new(AtomicUsize::new(0));
        let seen_min = Arc::new(Mutex::new(Vec::<f32>::new()));
        let builds_in_builder = Arc::clone(&builds);
        let seen_min_in_builder = Arc::clone(&seen_min);
        let mut app = App::new();
        app.add_systems(Update, update_layout_builders_system);

        // Auto width between pixel min/max bounds: the interval is
        // `min_width..max_width`, the measured content sits at the
        // maximum the whole time.
        let parent = app
            .world_mut()
            .spawn(Node {
                width: Val::Auto,
                min_width: Val::Px(100.0),
                max_width: Val::Px(400.0),
                height: Val::Px(100.0),
                ..Default::default()
            })
            .id();
        set_parent_size(&mut app, parent, Vec2::new(400.0, 100.0));

        app.world_mut().spawn((
            ChildOf(parent),
            LayoutBuilderNode::new(Arc::new(
                move |constraints, root, commands: &mut Commands| {
                    builds_in_builder.fetch_add(1, Ordering::SeqCst);
                    seen_min_in_builder
                        .lock()
                        .expect("test mutex")
                        .push(constraints.min_width);
                    commands.spawn((ChildOf(root), Node::default()));
                },
            )),
        ));
        app.update();
        assert_eq!(builds.load(Ordering::SeqCst), 1);
        assert_eq!(
            seen_min.lock().expect("test mutex").as_slice(),
            [100.0],
            "first build receives the authored minimum"
        );

        // Raise only the minimum; maximum and measured content stay.
        if let Some(mut node) = app.world_mut().entity_mut(parent).get_mut::<Node>() {
            node.min_width = Val::Px(250.0);
        }
        app.update();
        assert_eq!(
            builds.load(Ordering::SeqCst),
            2,
            "a minimum-only change rebuilds"
        );
        assert_eq!(
            seen_min.lock().expect("test mutex").as_slice(),
            [100.0, 250.0],
            "the rebuild receives the new minimum"
        );

        // Steady state again: no further rebuilds.
        app.update();
        assert_eq!(builds.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn layout_builder_without_measured_parent_builds_unbounded() {
        let saw_infinite = Arc::new(AtomicBool::new(false));
        let saw_infinite_in_builder = Arc::clone(&saw_infinite);
        let mut app = App::new();
        app.add_systems(Update, update_layout_builders_system);
        {
            let mut commands = app.world_mut().commands();
            LayoutBuilder::new(move |constraints: &BoxConstraints, _root, _commands| {
                saw_infinite_in_builder.store(
                    constraints.max_width.is_infinite() && constraints.max_height.is_infinite(),
                    Ordering::SeqCst,
                );
            })
            .spawn_into(&mut commands, None);
        }
        app.world_mut().flush();
        app.update();
        assert!(saw_infinite.load(Ordering::SeqCst));
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "ADAPT-06 fallback regression: capture lock poison is a hard test failure"
    )]
    fn layout_builder_max_fallback_not_used_through_auto_parent() {
        // ADAPT-06: through an auto (shrink-wrap-capable) parent with
        // no reconstructed maximum, the measured parent content is
        // NOT the incoming maximum — it would be the child's own
        // previous size. The builder receives an unbounded maximum.
        let captured = Arc::new(Mutex::new(None::<BoxConstraints>));
        let captured_in_builder = Arc::clone(&captured);
        let mut app = App::new();
        app.add_systems(Update, update_layout_builders_system);

        let parent = app.world_mut().spawn(Node::default()).id();
        set_parent_size(&mut app, parent, Vec2::new(300.0, 200.0));
        app.world_mut().spawn((
            ChildOf(parent),
            LayoutBuilderNode::new(Arc::new(move |constraints, _root, _commands| {
                *captured_in_builder.lock().expect("test mutex") = Some(*constraints);
            })),
        ));
        app.update();
        let constraints = captured.lock().expect("test mutex").expect("builder ran");
        assert!(
            constraints.max_width.is_infinite(),
            "auto parent measured 300 must not become the incoming maximum, got {}..={}",
            constraints.min_width,
            constraints.max_width
        );
        assert!(constraints.max_height.is_infinite());
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "WP-8 own-tight regression: capture lock poison is a hard test failure"
    )]
    fn layout_builder_own_pixel_width_tightens_constraints() {
        // WP-8/A3: the builder root's own pixel width is tight for the
        // builder even inside a larger definite parent.
        let captured = Arc::new(Mutex::new(None::<BoxConstraints>));
        let captured_in_builder = Arc::clone(&captured);
        let mut app = App::new();
        app.add_systems(Update, update_layout_builders_system);

        let parent = app
            .world_mut()
            .spawn(Node {
                width: Val::Px(800.0),
                height: Val::Px(600.0),
                ..Default::default()
            })
            .id();
        set_parent_size(&mut app, parent, Vec2::new(800.0, 600.0));
        app.world_mut().spawn((
            ChildOf(parent),
            Node {
                width: Val::Px(200.0),
                ..Default::default()
            },
            LayoutBuilderNode::new(Arc::new(move |constraints, _root, _commands| {
                *captured_in_builder.lock().expect("test mutex") = Some(*constraints);
            })),
        ));
        app.update();
        let constraints = captured.lock().expect("test mutex").expect("builder ran");
        assert!(constraints.has_tight_width());
        assert_eq!(constraints.max_width, 200.0);
    }

    #[test]
    fn layout_builder_force_rebuild_and_callback_replacement_rerun_at_same_extent() {
        // ADAPT-07 (`layout_builder.dart:52-72,184-187`): unchanged
        // constraints must not suppress a rebuild when the host forces
        // one or replaces the builder closure.
        let builds_a = Arc::new(AtomicUsize::new(0));
        let builds_replacement = Arc::new(AtomicUsize::new(0));
        let builds_a_in_builder = Arc::clone(&builds_a);
        let builds_replacement_in_builder = Arc::clone(&builds_replacement);
        let mut app = App::new();
        app.add_systems(Update, update_layout_builders_system);

        let parent = app
            .world_mut()
            .spawn(Node {
                width: Val::Px(200.0),
                height: Val::Px(100.0),
                ..Default::default()
            })
            .id();
        set_parent_size(&mut app, parent, Vec2::new(200.0, 100.0));
        let root = app
            .world_mut()
            .spawn((
                ChildOf(parent),
                LayoutBuilderNode::new(Arc::new(move |_constraints, _root, _commands| {
                    builds_a_in_builder.fetch_add(1, Ordering::SeqCst);
                })),
            ))
            .id();
        app.update();
        assert_eq!(builds_a.load(Ordering::SeqCst), 1);
        app.update();
        assert_eq!(builds_a.load(Ordering::SeqCst), 1, "steady state is idle");

        // force_rebuild() bypasses the equality gate.
        if let Some(mut node) = app
            .world_mut()
            .entity_mut(root)
            .get_mut::<LayoutBuilderNode>()
        {
            node.force_rebuild();
        }
        app.update();
        assert_eq!(builds_a.load(Ordering::SeqCst), 2, "forced rebuild ran");

        // Replacing the callback instance also forces a rebuild.
        if let Some(mut node) = app
            .world_mut()
            .entity_mut(root)
            .get_mut::<LayoutBuilderNode>()
        {
            node.callback =
                LayoutBuilderCallback::Legacy(Arc::new(move |_constraints, _root, _commands| {
                    builds_replacement_in_builder.fetch_add(1, Ordering::SeqCst);
                }));
        }
        app.update();
        assert_eq!(
            builds_replacement.load(Ordering::SeqCst),
            1,
            "new callback ran"
        );
        assert_eq!(
            builds_a.load(Ordering::SeqCst),
            2,
            "old callback did not rerun"
        );
        app.update();
        assert_eq!(
            builds_replacement.load(Ordering::SeqCst),
            1,
            "settled again"
        );
    }

    #[derive(bevy::ecs::component::Component)]
    struct DirectionKeepMarker;

    /// App with a reusing builder under an LTR runtime ancestor; the
    /// builder records the direction of every pass and spawns one
    /// marked, scrolled child on the first pass only.
    #[allow(
        clippy::expect_used,
        reason = "ADAPT-11 regression: direction log lock poison is a hard test failure"
    )]
    fn spawn_reusing_direction_builder() -> (
        App,
        Arc<Mutex<Vec<Option<crate::layout::TextDirection>>>>,
        Entity,
        Entity,
    ) {
        use crate::display::UiDirectionality;
        use crate::layout::TextDirection;
        use bevy::ui::ScrollPosition;

        let seen = Arc::new(Mutex::new(Vec::<Option<TextDirection>>::new()));
        let seen_in_builder = Arc::clone(&seen);
        let mut app = App::new();
        app.add_systems(Update, update_layout_builders_system);
        let parent = app
            .world_mut()
            .spawn((
                Node {
                    width: Val::Px(200.0),
                    height: Val::Px(100.0),
                    ..Default::default()
                },
                UiDirectionality::ltr(),
            ))
            .id();
        set_parent_size(&mut app, parent, Vec2::new(200.0, 100.0));
        let root = app
            .world_mut()
            .spawn((
                ChildOf(parent),
                LayoutBuilderNode::reusing(Arc::new(move |ctx, commands| {
                    seen_in_builder
                        .lock()
                        .expect("test mutex")
                        .push(ctx.direction);
                    if ctx.previous_children.is_empty() {
                        commands.spawn((
                            ChildOf(ctx.root),
                            Node::default(),
                            DirectionKeepMarker,
                            ScrollPosition(Vec2::new(3.0, 42.0)),
                        ));
                    }
                    // Otherwise keep the previous generation untouched.
                })),
            ))
            .id();
        (app, seen, parent, root)
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "ADAPT-11 regression: direction log lock poison is a hard test failure"
    )]
    fn reusing_builder_runtime_direction_toggle_rebuilds_without_despawn() {
        // ADAPT-11 (`layout_builder.dart:247` element retention +
        // `:121-126` direction read at build): toggling the runtime
        // `UiDirectionality` ancestor re-runs the reusing builder with
        // the new direction at unchanged constraints, and the kept
        // child — marker and scroll offset included — is not despawned.
        // Removing the ancestor directive falls back to the
        // spawn-captured direction (`None` here) and re-runs again.
        use crate::display::UiDirectionality;
        use crate::layout::TextDirection;
        use bevy::ecs::hierarchy::Children;
        use bevy::ui::ScrollPosition;

        let (mut app, seen, parent, root) = spawn_reusing_direction_builder();
        app.update();
        assert_eq!(
            seen.lock().expect("test mutex").as_slice(),
            [Some(TextDirection::Ltr)],
            "first build resolves the LTR ancestor"
        );
        let child = app
            .world()
            .get::<Children>(root)
            .expect("builder root has children")
            .iter()
            .next()
            .copied()
            .expect("one built child");

        if let Some(mut direction) = app
            .world_mut()
            .entity_mut(parent)
            .get_mut::<UiDirectionality>()
        {
            *direction = UiDirectionality::rtl();
        }
        app.update();
        assert_eq!(
            seen.lock().expect("test mutex").as_slice(),
            [Some(TextDirection::Ltr), Some(TextDirection::Rtl)],
            "the RTL toggle re-runs the builder at unchanged constraints"
        );
        let kept: Vec<Entity> = app
            .world()
            .get::<Children>(root)
            .expect("builder root has children")
            .iter()
            .copied()
            .collect();
        assert_eq!(kept, [child], "kept child entity survived (no despawn)");
        assert!(
            app.world().get::<DirectionKeepMarker>(child).is_some(),
            "marker component survived the direction rebuild"
        );
        assert_eq!(
            app.world()
                .get::<ScrollPosition>(child)
                .map(|position| position.0),
            Some(Vec2::new(3.0, 42.0)),
            "scroll offset survived the direction rebuild"
        );
        app.update();
        assert_eq!(
            seen.lock().expect("test mutex").len(),
            2,
            "settled again after the toggle"
        );

        // Removing the runtime directive falls back to the
        // spawn-captured direction (`None` for this programmatic spawn).
        app.world_mut()
            .entity_mut(parent)
            .remove::<UiDirectionality>();
        app.update();
        assert_eq!(
            seen.lock().expect("test mutex").as_slice(),
            [Some(TextDirection::Ltr), Some(TextDirection::Rtl), None],
            "removal re-runs under the spawn-captured fallback"
        );
        let kept: Vec<Entity> = app
            .world()
            .get::<Children>(root)
            .expect("builder root has children")
            .iter()
            .copied()
            .collect();
        assert_eq!(kept, [child], "child still kept after fallback rebuild");
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "ADAPT-11 regression: direction log lock poison is a hard test failure"
    )]
    fn legacy_builder_runtime_direction_toggle_rebuilds_under_new_direction() {
        // ADAPT-11 legacy counter-probe: a direction-only change also
        // re-runs legacy builders (the new direction is pushed around
        // the closure), at unchanged constraints — the legacy path
        // respawns its children under it, as documented.
        use crate::core::current_spawn_direction;
        use crate::display::UiDirectionality;
        use crate::layout::TextDirection;
        use bevy::ecs::hierarchy::Children;

        let seen = Arc::new(Mutex::new(Vec::<Option<TextDirection>>::new()));
        let seen_in_builder = Arc::clone(&seen);
        let mut app = App::new();
        app.add_systems(Update, update_layout_builders_system);

        let parent = app
            .world_mut()
            .spawn((
                Node {
                    width: Val::Px(200.0),
                    height: Val::Px(100.0),
                    ..Default::default()
                },
                UiDirectionality::ltr(),
            ))
            .id();
        set_parent_size(&mut app, parent, Vec2::new(200.0, 100.0));
        let root = app
            .world_mut()
            .spawn((
                ChildOf(parent),
                LayoutBuilderNode::new(Arc::new(
                    move |_constraints, root, commands: &mut Commands| {
                        seen_in_builder
                            .lock()
                            .expect("test mutex")
                            .push(current_spawn_direction());
                        commands.spawn((ChildOf(root), Node::default()));
                    },
                )),
            ))
            .id();
        app.update();
        assert_eq!(
            seen.lock().expect("test mutex").as_slice(),
            [Some(TextDirection::Ltr)]
        );
        let first_child = app
            .world()
            .get::<Children>(root)
            .expect("builder root has children")
            .iter()
            .next()
            .copied()
            .expect("one built child");

        if let Some(mut direction) = app
            .world_mut()
            .entity_mut(parent)
            .get_mut::<UiDirectionality>()
        {
            *direction = UiDirectionality::rtl();
        }
        app.update();
        assert_eq!(
            seen.lock().expect("test mutex").as_slice(),
            [Some(TextDirection::Ltr), Some(TextDirection::Rtl)],
            "legacy rebuild ran under the toggled direction"
        );
        let rebuilt_child = app
            .world()
            .get::<Children>(root)
            .expect("builder root has children")
            .iter()
            .next()
            .copied()
            .expect("one rebuilt child");
        assert_ne!(
            rebuilt_child, first_child,
            "legacy path respawns its children (documented)"
        );
        app.update();
        assert_eq!(seen.lock().expect("test mutex").len(), 2, "settled again");
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "ADAPT-08 empty-fill regression: capture lock poison is a hard test failure"
    )]
    fn empty_layout_builder_fills_biggest_on_bounded_axes() {
        // ADAPT-08 (`layout_builder.dart:444-454`): with no child the
        // builder's size is `constraints.biggest`. Under a definite
        // 800x600 parent an empty builder's auto root is pulled to
        // that finite maximum instead of collapsing to zero, and the
        // fill settles (no rebuild oscillation once tight).
        let captured = Arc::new(Mutex::new(Vec::<Vec2>::new()));
        let captured_in_builder = Arc::clone(&captured);
        let mut app = App::new();
        app.add_systems(Update, update_layout_builders_system);
        let parent = app
            .world_mut()
            .spawn(Node {
                width: Val::Px(800.0),
                height: Val::Px(600.0),
                ..Default::default()
            })
            .id();
        set_parent_size(&mut app, parent, Vec2::new(800.0, 600.0));
        let root = app
            .world_mut()
            .spawn((
                ChildOf(parent),
                Node::default(),
                LayoutBuilderNode::new(Arc::new(move |constraints, _root, _commands| {
                    captured_in_builder
                        .lock()
                        .expect("test mutex")
                        .push(constraints.biggest());
                })),
            ))
            .id();
        app.update();
        app.update();
        app.update();
        app.update();
        let style = app
            .world()
            .get::<Node>(root)
            .expect("builder root keeps its Node");
        assert_eq!(
            style.width,
            Val::Px(800.0),
            "empty root fills biggest width"
        );
        assert_eq!(
            style.height,
            Val::Px(600.0),
            "empty root fills biggest height"
        );
        let log = captured.lock().expect("test mutex");
        assert!(
            log.iter()
                .all(|biggest| *biggest == Vec2::new(800.0, 600.0)),
            "every build sees the finite biggest, got {log:?}"
        );
        let builds = log.len();
        drop(log);
        app.update();
        assert_eq!(
            captured.lock().expect("test mutex").len(),
            builds,
            "the fill settles without oscillation"
        );
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "ADAPT-08 definite-chain regression: capture lock poison is a hard test failure"
    )]
    fn empty_layout_builder_no_fill_through_auto_parent() {
        // ADAPT-08 definite-chain rule + ADAPT-06: through an auto
        // parent with no reconstructed maximum there is no finite
        // biggest to fill — the measured 300x200 shrink-wrapped
        // content must not be echoed back, so the empty root stays
        // `Auto` and the builder keeps seeing unbounded maxima.
        let captured = Arc::new(Mutex::new(Vec::<Vec2>::new()));
        let captured_in_builder = Arc::clone(&captured);
        let mut app = App::new();
        app.add_systems(Update, update_layout_builders_system);
        let parent = app.world_mut().spawn(Node::default()).id();
        set_parent_size(&mut app, parent, Vec2::new(300.0, 200.0));
        let root = app
            .world_mut()
            .spawn((
                ChildOf(parent),
                Node::default(),
                LayoutBuilderNode::new(Arc::new(move |constraints, _root, _commands| {
                    captured_in_builder
                        .lock()
                        .expect("test mutex")
                        .push(constraints.biggest());
                })),
            ))
            .id();
        app.update();
        app.update();
        app.update();
        let style = app
            .world()
            .get::<Node>(root)
            .expect("builder root keeps its Node");
        assert_eq!(style.width, Val::Auto, "no fill without a finite maximum");
        assert_eq!(style.height, Val::Auto, "no fill without a finite maximum");
        assert_eq!(
            app.world()
                .get::<LayoutBuilderNode>(root)
                .map(|node| node.empty_fill_extent),
            Some([None, None]),
            "no fill was recorded"
        );
        let log = captured.lock().expect("test mutex");
        assert!(
            log.iter()
                .all(|biggest| biggest.x.is_infinite() && biggest.y.is_infinite()),
            "the builder stays unbounded through the broken chain, got {log:?}"
        );
        drop(log);
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "ADAPT-08 fill-withdrawal regression: builder node access is a hard test failure"
    )]
    fn empty_fill_withdrawn_when_builder_produces_children() {
        // ADAPT-08: once a later build produces children again the
        // fill is withdrawn (extent back to `Auto`) and the built
        // child lives under the root as usual.
        use bevy::ecs::hierarchy::Children;

        let spawn_child = Arc::new(AtomicBool::new(false));
        let spawn_child_in_builder = Arc::clone(&spawn_child);
        let mut app = App::new();
        app.add_systems(Update, update_layout_builders_system);
        let parent = app
            .world_mut()
            .spawn(Node {
                width: Val::Px(800.0),
                height: Val::Px(600.0),
                ..Default::default()
            })
            .id();
        set_parent_size(&mut app, parent, Vec2::new(800.0, 600.0));
        let root = app
            .world_mut()
            .spawn((
                ChildOf(parent),
                Node::default(),
                LayoutBuilderNode::new(Arc::new(move |_constraints, root, commands| {
                    if spawn_child_in_builder.load(Ordering::SeqCst) {
                        commands.spawn((ChildOf(root), Node::default()));
                    }
                })),
            ))
            .id();
        app.update();
        app.update();
        assert_eq!(
            app.world().get::<Node>(root).map(|style| style.width),
            Some(Val::Px(800.0)),
            "empty fill applied first"
        );

        spawn_child.store(true, Ordering::SeqCst);
        if let Some(mut node) = app
            .world_mut()
            .entity_mut(root)
            .get_mut::<LayoutBuilderNode>()
        {
            node.force_rebuild();
        }
        app.update();
        app.update();
        app.update();
        app.update();
        let style = app
            .world()
            .get::<Node>(root)
            .expect("builder root keeps its Node");
        assert_eq!(style.width, Val::Auto, "fill withdrawn once children exist");
        assert_eq!(
            style.height,
            Val::Auto,
            "fill withdrawn once children exist"
        );
        assert_eq!(
            app.world()
                .get::<Children>(root)
                .map(|children| children.iter().count()),
            Some(1),
            "the built child lives under the root"
        );
    }
}
