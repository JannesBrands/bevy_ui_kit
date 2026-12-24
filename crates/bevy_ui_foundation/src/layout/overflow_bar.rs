//! `OverflowBar` and its overflow system.

use super::flex::{MainAxisAlignment, OverflowBarAlignment, TextDirection, VerticalDirection};
use super::runtime_common::{
    ProbeContext, RUNTIME_DELTA, RuntimeAxis, ancestor_interval, margin_axis_px,
};
use super::runtime_direction::OverflowBarDirectionNode;
use super::runtime_flex::FlexContainerNode;
use super::{non_negative_or, usize_to_f32};
use crate::core::{
    AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle, resolve_spawn_direction,
};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::{Commands, Local, ParamSet, Query};
use bevy::ui::{AlignItems, AlignSelf, ComputedNode, FlexDirection, JustifyContent, Node, Val};

/// Live layout state for an [`OverflowBar`].
///
/// The attached [`update_overflow_bars_system`] flips `horizontal` when the
/// children no longer fit on one line and resizes the node accordingly. The
/// fields are public so hosts can retune an existing bar at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct OverflowBarNode {
    /// Gap between children in the horizontal layout, in logical pixels.
    pub spacing: f32,
    /// Horizontal main-axis alignment; `None` shrink-wraps the bar.
    pub alignment: Option<MainAxisAlignment>,
    /// Gap between children in the vertical overflow layout, in logical pixels.
    pub overflow_spacing: f32,
    /// Horizontal alignment of children in the vertical overflow layout.
    pub overflow_alignment: OverflowBarAlignment,
    /// Ordering of children in the vertical overflow layout.
    pub overflow_direction: VerticalDirection,
    /// Text direction used to resolve start/end alignments.
    pub text_direction: TextDirection,
    /// Whether the bar currently lays its children out in a row.
    pub horizontal: bool,
    /// Whether the runtime system wrote the overflow column's full
    /// width (`Percent(100)`) on the bar's `Node` (WP-11/C19).
    ///
    /// Set when a flip into the vertical layout upgrades an `auto`
    /// width, and cleared (restoring `auto`) when the bar flips back. A
    /// spawn-time `100%` width (an aligned bar, see
    /// [`OverflowBar::alignment`]) never sets this flag and survives
    /// both flips untouched.
    ///
    /// Adding this field is a breaking change for external struct
    /// literals (WP-11/C19); hand-built markers set it to `false`.
    pub width_is_runtime_fill: bool,
}

impl Default for OverflowBarNode {
    fn default() -> Self {
        Self {
            spacing: 0.0,
            alignment: None,
            overflow_spacing: 0.0,
            overflow_alignment: OverflowBarAlignment::Start,
            overflow_direction: VerticalDirection::Down,
            text_direction: TextDirection::Ltr,
            horizontal: true,
            width_is_runtime_fill: false,
        }
    }
}

impl OverflowBarNode {
    /// Applies the horizontal layout to `node`.
    pub(super) fn apply_horizontal(&mut self, node: &mut Node) {
        // Undo the overflow column's runtime width fill (WP-11/C19):
        // only a width this system wrote may be released back to
        // `auto`; a spawn-time `100%` (aligned bar) or an explicit
        // host width stays untouched.
        if self.width_is_runtime_fill && node.width == Val::Percent(100.0) {
            node.width = Val::Auto;
        }
        self.width_is_runtime_fill = false;
        // Flutter lays the row out from the right under RTL, which is exactly
        // Taffy's `RowReverse` main axis.
        node.flex_direction = match self.text_direction {
            TextDirection::Ltr => FlexDirection::Row,
            TextDirection::Rtl => FlexDirection::RowReverse,
        };
        node.align_items = AlignItems::Center;
        node.align_self = AlignSelf::Auto;
        node.justify_content = self.alignment.map_or(
            JustifyContent::FlexStart,
            MainAxisAlignment::justify_content,
        );
        node.column_gap = Val::Px(non_negative_or(self.spacing, 0.0));
        node.row_gap = Val::Px(0.0);
    }

    /// Applies the vertical overflow layout to `node`.
    pub(super) fn apply_overflow(&mut self, node: &mut Node) {
        // Flutter sizes the overflow column to `constraints.maxWidth`
        // (`overflow_bar.dart:525-534`), so `Center`/`End` alignment
        // acts inside the full available width (WP-11/C19). An `auto`
        // width upgrades to `100%` under the runtime-fill flag above;
        // a definite host width (pixels/percent) or a spawn-time
        // `100%` already spans the available width and is left alone.
        if node.width == Val::Auto {
            node.width = Val::Percent(100.0);
            self.width_is_runtime_fill = true;
        }
        node.flex_direction = match self.overflow_direction {
            VerticalDirection::Down => FlexDirection::Column,
            VerticalDirection::Up => FlexDirection::ColumnReverse,
        };
        node.align_items = self
            .overflow_alignment
            .resolve(self.text_direction)
            .align_items();
        node.align_self = AlignSelf::Stretch;
        node.justify_content = JustifyContent::FlexStart;
        node.column_gap = Val::Px(0.0);
        node.row_gap = Val::Px(non_negative_or(self.overflow_spacing, 0.0));
    }
}

/// Lays out its children in a row, falling back to a column when they overflow,
/// equivalent to Flutter's `OverflowBar`.
///
/// Flutter never shrinks `OverflowBar` children to make them fit: `_RenderOverflowBar`
/// lays every child out once under loosened constraints and *sums* the resulting
/// widths to decide whether the row fits (`overflow_bar.dart:501,507-517`).
///
/// The Bevy equivalent is pinning each direct child's `flex_shrink` to `0`:
/// builder children are pinned at spawn, and [`update_overflow_bars_system`]
/// re-pins imperatively attached children (change-gated) before measuring
/// them. Without the pin Taffy would shrink the children into the row width
/// and the measured sum would always "fit", so the bar could never overflow.
pub struct OverflowBar {
    style: UiStyle,
    node: OverflowBarNode,
    /// Unresolved builder direction (`None` = unset): an explicit value
    /// wins over an ambient [`Directionality`](super::Directionality) at
    /// spawn, where it is resolved into `OverflowBarNode::text_direction`
    /// (the live component keeps the resolved value, retunable by hosts).
    text_direction: Option<TextDirection>,
    children: Vec<AnyUiElement>,
}

impl OverflowBar {
    /// Creates an empty overflow bar in the horizontal layout.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                ..UiStyle::default()
            },
            node: OverflowBarNode::default(),
            text_direction: None,
            children: Vec::new(),
        }
    }

    /// Sets the gap between children in the horizontal layout.
    #[must_use]
    pub const fn spacing(mut self, px: f32) -> Self {
        self.node.spacing = non_negative_or(px, 0.0);
        self.style.column_gap = Val::Px(self.node.spacing);
        self
    }

    /// Sets the horizontal main-axis alignment.
    ///
    /// As in Flutter, a non-`None` alignment makes the bar as wide as possible.
    #[must_use]
    pub const fn alignment(mut self, alignment: MainAxisAlignment) -> Self {
        self.node.alignment = Some(alignment);
        self.style.justify_content = alignment.justify_content();
        self.style.width = Val::Percent(100.0);
        self
    }

    /// Sets the gap between children in the vertical overflow layout.
    #[must_use]
    pub const fn overflow_spacing(mut self, px: f32) -> Self {
        self.node.overflow_spacing = non_negative_or(px, 0.0);
        self
    }

    /// Sets the horizontal alignment used by the vertical overflow layout.
    #[must_use]
    pub const fn overflow_alignment(mut self, alignment: OverflowBarAlignment) -> Self {
        self.node.overflow_alignment = alignment;
        self
    }

    /// Sets the order of children in the vertical overflow layout.
    #[must_use]
    pub const fn overflow_direction(mut self, direction: VerticalDirection) -> Self {
        self.node.overflow_direction = direction;
        self
    }

    /// Sets the text direction used to resolve start/end alignments.
    ///
    /// An explicit direction wins over an ambient
    /// [`Directionality`](super::Directionality) and over a live
    /// [`UiDirectionality`](crate::display::UiDirectionality) ancestor.
    /// Without either, the spawn resolves the ambient direction, then LTR,
    /// into the live [`OverflowBarNode::text_direction`] field. Live
    /// ancestor direction changes re-apply the active horizontal or
    /// overflow layout (WP-29-1/C-L23).
    #[must_use]
    pub const fn text_direction(mut self, direction: TextDirection) -> Self {
        self.text_direction = Some(direction);
        self
    }
}

impl Default for OverflowBar {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for OverflowBar {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for OverflowBar {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for OverflowBar {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            mut node,
            text_direction,
            children,
        } = self;
        let spawn_direction = resolve_spawn_direction(text_direction);
        node.text_direction = spawn_direction;
        if node.text_direction == TextDirection::Rtl {
            style.flex_direction = FlexDirection::RowReverse;
        }
        style.justify_content = node.alignment.map_or(
            JustifyContent::FlexStart,
            MainAxisAlignment::justify_content,
        );
        let root = style.spawn_node_entity(commands, parent);
        commands.entity(root).insert((
            node,
            OverflowBarDirectionNode::new(text_direction, spawn_direction),
        ));
        for child in children {
            let child_entity = child.spawn_into(commands, Some(root));
            // Flutter's probe layout never shrinks OverflowBar children (see
            // the type docs); pin builder children so the first Taffy layout
            // already measures their intrinsic widths.
            commands
                .entity(child_entity)
                .entry::<Node>()
                .and_modify(|mut child_node| {
                    child_node.flex_shrink = 0.0;
                });
        }
        root
    }
}

/// Flips every [`OverflowBarNode`] between row and column layout.
///
/// The available width is the bar's reconstructed incoming maximum
/// (WP-2: the definite ancestor interval, through shrink-wrapping
/// parents — Flutter's incoming `constraints.maxWidth`,
/// `overflow_bar.dart:517`).
///
/// Only where no maximum was reconstructed does the parent's
/// [`ComputedNode`] *content* box serve as the fallback, so the parent's
/// padding does not count as space. The measured content never wins over
/// a reconstructed maximum: through a shrink-wrapping parent it is the
/// bar-inflated size, which would always "fit".
///
/// The children's widths and the configured spacing decide whether the
/// row fits. When the children do not fit, the bar switches to a column
/// with [`OverflowBarNode::overflow_alignment`] and
/// [`OverflowBarNode::overflow_spacing`], matching Flutter's
/// `OverflowBar`. Nodes without a laid-out parent or without children
/// are left untouched.
///
/// Like the other runtime sizing systems, this runs in
/// `UiSystems::PostLayout` (WP-13/A-18), after the layout pass, so the
/// [`ComputedNode`] measurements are this frame's fresh layout: a flip
/// applies to the next layout pass, and a bar settles in the first
/// layout pass after a resize.
///
/// Three details make the measurement match Flutter's `_RenderOverflowBar`
/// (`widgets/overflow_bar.dart:494-534`):
///
/// - Direct children are pinned to `flex_shrink = 0` (write only on change).
///   Flutter lays every child out under loosened constraints and sums the
///   resulting widths without ever shrinking a child to fit the sum
///   (`overflow_bar.dart:501,507-515`); Taffy's default flex shrink would
///   squeeze the children into the row width, making the measured sum always
///   fit and the overflow unreachable.
/// - A definite bar width (`Val::Px`/`Val::Percent`) caps the available width:
///   a 200 px bar inside a wide parent still overflows at 200 px, because
///   Flutter compares against the constraints the bar itself received
///   (`overflow_bar.dart:517`). The comparison itself is exact up to
///   the shared runtime delta (WP-11/C19), child margins count toward
///   the summed width, and a definite host `min_width` raises the
///   effective available width instead of being deleted (the
///   automatic-minimum pin now applies only on the measured fallback
///   path, where no interval was reconstructed).
/// - In the vertical layout the bar spans the full available width
///   (`Size(constraints.maxWidth, …)`, `overflow_bar.dart:534`): a flip
///   upgrades an `auto` width to `100%` under
///   [`OverflowBarNode::width_is_runtime_fill`] and the return flip
///   restores `auto`, so `Center`/`End` overflow alignment acts inside
///   the available width rather than the widest child.
#[allow(
    clippy::type_complexity,
    clippy::too_many_lines,
    reason = "the ParamSet separates the bar query from the child-node query the second pass mutates through; the interval pre-pass, decision pass, and flip pass share the pending/scratch buffers"
)]
pub fn update_overflow_bars_system(
    hierarchy: Query<&ChildOf>,
    mut bars: ParamSet<(
        Query<(Entity, &mut OverflowBarNode, &mut Node, Option<&Children>)>,
        Query<&mut Node>,
    )>,
    computed: Query<&ComputedNode>,
    // The trailing flag records whether the bar's automatic minimum
    // width may be pinned to `0` this frame (only on the measured
    // fallback path; a reconstructed interval leaves a host
    // `min_width` untouched, WP-11/C19 + re-audit C07).
    mut pending: Local<Vec<(Entity, OverflowBarNode, Option<bool>, bool)>>,
    mut child_scratch: Local<Vec<Entity>>,
    mut bar_entities: Local<Vec<Entity>>,
    // Direct-child margins keyed by entity, collected in the pre-pass
    // (the decision pass borrows the bar query): a child's measured
    // border-box width excludes its Bevy margins, but Flutter's
    // summed child size includes the margin a `Container` carries
    // inside its render size.
    mut child_margins: Local<Vec<(Entity, bevy::ui::UiRect)>>,
    // Only the reconstructed width maximum is stored: the interval type
    // itself stays private to the layout module (it must not leak into
    // this public system's `Local` parameter type).
    mut bar_intervals: Local<Vec<(Entity, Option<f32>)>>,
    flex_containers: Query<&FlexContainerNode>,
    context: ProbeContext,
) {
    // Interval pre-pass: reconstruct each bar's incoming width interval
    // (WP-2) through the child-node query before the decision pass
    // borrows the bar query. The entity list is collected first because
    // the two ParamSet queries cannot be borrowed together.
    bar_entities.clear();
    for (entity, ..) in bars.p0().iter() {
        bar_entities.push(entity);
    }
    bar_intervals.clear();
    for entity in &*bar_entities {
        let interval_max = hierarchy.get(*entity).ok().and_then(|parent| {
            let parent_entity = parent.parent();
            let nodes_query = bars.p1();
            ancestor_interval(
                parent_entity,
                RuntimeAxis::Width,
                &nodes_query,
                &hierarchy,
                &flex_containers,
                &computed,
                context.viewport_for(*entity),
            )
            .max
        });
        bar_intervals.push((*entity, interval_max));
    }
    // Margin pre-pass: snapshot every bar child's `margin` so the fit
    // sum can include it (see the `child_margins` declaration). The
    // bar entities are re-read through `p0` (children only); the
    // margin reads go through `p1` afterwards.
    child_margins.clear();
    child_scratch.clear();
    for entity in &*bar_entities {
        if let Ok((_, _, _, Some(children))) = bars.p0().get(*entity) {
            child_scratch.extend(children.iter().copied());
        }
    }
    for child in &*child_scratch {
        if let Ok(child_node) = bars.p1().get(*child) {
            child_margins.push((*child, child_node.margin));
        }
    }

    // First pass (read-only): decide per bar. The pending list and the
    // per-bar child scratch are reused `Local` buffers (cleared, never
    // dropped) so steady-state frames allocate nothing; the second pass
    // re-reads each bar's children through the scratch buffer because the
    // bar query and the child-node query cannot be borrowed together.
    pending.clear();
    // Zip with the pre-pass intervals: `bar_intervals` was built in
    // this same `p0` iteration order above, so the pairing is by
    // position (the previous per-bar linear `find` was O(bars²)).
    for ((entity, bar, node, children), (_, interval_max)) in
        bars.p0().iter().zip(bar_intervals.iter())
    {
        let Some(children) = children else {
            continue;
        };
        if children.is_empty() {
            continue;
        }
        let fits = (|| {
            let parent = hierarchy.get(entity).ok()?;
            let parent_size = computed.get(parent.parent()).ok()?;
            // Flutter lays the bar out against the *available* width it
            // receives (`constraints.maxWidth`), which is the parent's
            // content box - not its border box (the parent's padding would
            // otherwise falsely count as free space). `ComputedNode` reports
            // physical pixels, so both the parent extent and the child
            // extents are converted back to logical pixels before comparing
            // them with the logical `spacing`.
            let fallback_available =
                parent_size.content_box().width() * parent_size.inverse_scale_factor();
            // WP-2: the reconstructed incoming maximum wins through a
            // shrink-wrapping parent (whose measured content is the
            // bar-inflated size; `overflow_bar.dart:517` compares
            // against the incoming maximum instead). The measured
            // content is only the fallback for an unreconstructed axis.
            let parent_available = (*interval_max).unwrap_or(fallback_available);
            if parent_available <= 0.0 {
                return None;
            }
            let mut available = parent_available;
            let padding_x = computed.get(entity).map_or(0.0, |bar_node| {
                (bar_node.padding.min_inset.x
                    + bar_node.padding.max_inset.x
                    + bar_node.border.min_inset.x
                    + bar_node.border.max_inset.x)
                    * bar_node.inverse_scale_factor()
            });
            let definite = match node.width {
                Val::Px(width) => Some(width),
                Val::Percent(percent) => Some(parent_available * percent / 100.0),
                _ => None,
            };
            if let Some(definite) = definite {
                available = available.min((definite - padding_x).max(0.0));
            }
            // A definite host `min_width` raises the effective maximum
            // (Flutter's `normalize`: the maximum rises to the minimum,
            // `rendering/box.dart`): a bar that cannot shrink below its
            // minimum is compared against that floor instead of the
            // pin deleting the host value (WP-11/C19, re-audit C07).
            let host_min = match node.min_width {
                Val::Px(px) if px.is_finite() => Some(px.max(0.0)),
                Val::Percent(percent) if percent.is_finite() && percent > 0.0 => {
                    Some(parent_available * percent / 100.0)
                }
                _ => None,
            };
            if let Some(host_min) = host_min {
                available = available.max((host_min - padding_x).max(0.0));
            }
            if available <= 0.0 {
                return None;
            }

            // Flutter sums the laid-out child sizes
            // (`overflow_bar.dart:507-515`); a Bevy child's measured
            // border box excludes its margins, so they are added back
            // (percentages against the available width, like Bevy).
            let child_width: f32 = children
                .iter()
                .map(|child| {
                    let border_box = computed.get(*child).map_or(0.0, |child_node| {
                        child_node.size().x * child_node.inverse_scale_factor()
                    });
                    let margin = child_margins
                        .iter()
                        .find(|(entity, _)| entity == child)
                        .map_or(0.0, |(_, margin)| {
                            margin_axis_px(margin, RuntimeAxis::Width, parent_available)
                        });
                    border_box + margin
                })
                .sum();
            let spacing = non_negative_or(bar.spacing, 0.0) * usize_to_f32(children.len() - 1);
            // Exact comparison like Flutter (`actualWidth >
            // constraints.maxWidth`, `overflow_bar.dart:517`), with
            // only the shared runtime delta absorbing float noise
            // (WP-11/C19; the former `+0.5` tolerance flipped
            // borderline bars late).
            Some(child_width + spacing <= available + RUNTIME_DELTA)
        })();
        pending.push((entity, *bar, fits, interval_max.is_none()));
    }

    // Second pass: pin every direct child's shrink to 0 (Flutter's nowrap
    // probe layout), pin the bar's own automatic minimum width to 0 on
    // the measured fallback path, and flip bars whose fit decision
    // changed. The bar pin matters when the bar itself is a flex item:
    // with `min-width: auto` in a column whose width is otherwise fixed
    // (a Flutter `SizedBox`-style card), Taffy inflates the parent to
    // the row's min-content width, so the measured available width
    // would always equal the overflowing row and the switch to
    // vertical could never trigger. With a reconstructed interval the
    // decision pass already knows the true maximum, so the host
    // `min_width` is left untouched there.
    for (entity, _spec, fits, pin_min_width) in &*pending {
        // Pin the automatic minimum width only on the measured
        // fallback path (`pin_min_width`, no reconstructed interval):
        // there the parent's measured content is inflated by the
        // bar's own min-content and could never report overflow. With
        // a reconstructed interval the host `min_width` is never
        // rewritten — a definite value clamps the available width in
        // the decision pass instead (re-audit C07).
        if *pin_min_width
            && let Ok(mut bar_node) = bars.p1().get_mut(*entity)
            && bar_node.min_width == Val::Auto
        {
            bar_node.min_width = Val::Px(0.0);
        }
        child_scratch.clear();
        if let Ok((_, _, _, children)) = bars.p0().get(*entity)
            && let Some(children) = children
        {
            child_scratch.extend(children.iter().copied());
        }
        for child in &*child_scratch {
            if let Ok(mut child_node) = bars.p1().get_mut(*child)
                && child_node.flex_shrink != 0.0
            {
                child_node.flex_shrink = 0.0;
            }
        }
        let Some(fits) = fits else {
            continue;
        };
        if let Ok((_, mut bar, mut node, _)) = bars.p0().get_mut(*entity) {
            if *fits && !bar.horizontal {
                bar.horizontal = true;
                bar.apply_horizontal(&mut node);
            } else if !*fits && bar.horizontal {
                bar.horizontal = false;
                bar.apply_overflow(&mut node);
            }
        }
    }
}
