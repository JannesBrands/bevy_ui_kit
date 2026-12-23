//! Side-sheet placement, builder, and surface spawning.
//!
//! The side sheet is a crate-specific Bevy extension with no Flutter
//! counterpart (WP-3, N-40): it borrows the drawer's 304 dp width and
//! 16 dp interior radius, and its collapsed detent halves the width.
//! Those values are defaults, not Flutter contracts — hosts can resize
//! them with `Md3SideSheet::width` and `Md3SideSheet::corner_radius_dp`.

use super::bottom_sheet::{
    BOTTOM_SHEET_DRAG_HANDLE_HEIGHT_DP, BOTTOM_SHEET_DRAG_HANDLE_WIDTH_DP,
    Md3BottomSheetClipBehavior, SheetSurfaceOptions, SheetWidthCap,
};
use super::sheet_interaction::{
    SheetHandleSpec, SheetSurfaceSpec, spawn_sheet_modal_scrim, spawn_sheet_surface,
};
use super::sheet_state::{
    Md3SheetDetent, Md3SheetDragAxis, Md3SheetKind, Md3SheetMode, Md3SheetSizing, Md3SheetState,
    Md3SwipeToDismiss,
};
use crate::components::containment::shape_to_border_radius;
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::layout::{Md3Direction, Md3EdgeInsets, Md3LayoutSpec, Md3SizeMode};
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::shape::ShapeSpec;
use crate::foundations::theme::{LayoutDirection, Md3Theme};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ui::{
    AlignItems, AlignSelf, Display, FlexDirection, JustifyContent, Node, PositionType, UiRect, Val,
};
use bevy_ui_foundation::numeric::fraction_or;

/// Corner radius of the interior edge of a Material Design 3 side sheet.
pub const SIDE_SHEET_MODAL_RADIUS_DP: f32 = 16.0;

/// Default width of a Material Design 3 side sheet (Flutter `Drawer` width).
const SIDE_SHEET_DEFAULT_WIDTH_DP: f32 = 304.0;

/// Direction a side sheet docks to before RTL mirroring.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3SideSheetPlacement {
    /// Docks to the leading edge of the reading direction.
    #[default]
    Leading,
    /// Docks to the trailing edge of the reading direction.
    Trailing,
}

impl Md3SideSheetPlacement {
    /// Every placement in stable order.
    pub const ALL: [Self; 2] = [Self::Leading, Self::Trailing];

    /// Resolves the physical side for the active layout direction.
    #[must_use]
    pub const fn resolve(self, direction: LayoutDirection) -> Md3ResolvedSide {
        match (self, direction.is_rtl()) {
            (Self::Leading, false) | (Self::Trailing, true) => Md3ResolvedSide::Left,
            (Self::Trailing, false) | (Self::Leading, true) => Md3ResolvedSide::Right,
        }
    }

    /// Returns `true` for [`Self::Leading`].
    #[must_use]
    pub const fn is_leading(self) -> bool {
        matches!(self, Self::Leading)
    }
}

/// Physical side a side sheet is docked to after RTL resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ResolvedSide {
    /// Left edge.
    Left,
    /// Right edge.
    Right,
}

impl Md3ResolvedSide {
    /// Every physical side in stable order.
    pub const ALL: [Self; 2] = [Self::Left, Self::Right];

    /// Returns `true` for [`Self::Left`].
    #[must_use]
    pub const fn is_left(self) -> bool {
        matches!(self, Self::Left)
    }
}

/// Builder for a Material Design 3 side sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct Md3SideSheet {
    state: Md3SheetState,
    placement: Md3SideSheetPlacement,
    /// Explicit direction override; `None` resolves from the theme at spawn.
    direction: Option<LayoutDirection>,
    width_dp: f32,
    corner_radius_dp: f32,
    title: Option<String>,
    drag_handle: bool,
    swipe_to_dismiss: Md3SwipeToDismiss,
    options: SheetSurfaceOptions,
}

impl Md3SideSheet {
    /// Creates a standard leading side sheet with a 304 dp width.
    ///
    /// Side sheets accept the same horizontal swipe-to-dismiss gesture as M3
    /// drawers. The gesture is enabled but no visible drag handle is added by
    /// default, so the static gallery captures stay identical; hosts that want
    /// the handle opt in with [`Self::drag_handle`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: Md3SheetState {
                kind: Md3SheetKind::Side,
                mode: Md3SheetMode::Standard,
                detent: Md3SheetDetent::Expanded,
                fraction: Md3SheetDetent::Expanded.height_fraction(),
                drag_offset: 0.0,
                sheet_height_dp: 0.0,
                sheet_width_dp: SIDE_SHEET_DEFAULT_WIDTH_DP,
                dismissible: true,
            },
            placement: Md3SideSheetPlacement::Leading,
            direction: None,
            width_dp: SIDE_SHEET_DEFAULT_WIDTH_DP,
            corner_radius_dp: SIDE_SHEET_MODAL_RADIUS_DP,
            title: None,
            drag_handle: false,
            swipe_to_dismiss: Md3SwipeToDismiss::new(),
            options: SheetSurfaceOptions {
                content: None,
                sizing: Md3SheetSizing::Fraction(1.0),
                detent_fractions: Vec::new(),
                max_width_dp: Some(SheetWidthCap::Dp(SIDE_SHEET_DEFAULT_WIDTH_DP)),
                max_fraction_height: None,
                // Side sheets keep their historical clipped default
                // (WP-27-3/F33 changes only the bottom sheet's);
                // resolved explicitly in the surface builder below.
                clip_behavior: None,
                clip_backdrop_color: None,
                min_width_dp: None,
                min_height_dp: None,
                max_height_dp: None,
                traversal_edge_behavior: None,
                elevation: None,
                barrier_alpha: crate::components::containment::surfaces::MODAL_SCRIM_ALPHA,
                scroll_controlled: false,
                background_color: None,
                shadow_color: None,
                surface_tint_color: None,
                shape: None,
                drag_handle_color: None,
                drag_handle_size: None,
                anchor_point: None,
                animation_style: None,
            },
        }
    }

    /// Switches to the modal presentation.
    #[must_use]
    pub const fn modal(mut self) -> Self {
        self.state.mode = Md3SheetMode::Modal;
        self
    }

    /// Switches to the standard presentation.
    #[must_use]
    pub const fn standard(mut self) -> Self {
        self.state.mode = Md3SheetMode::Standard;
        self
    }

    /// Sets the logical placement.
    #[must_use]
    pub const fn placement(mut self, placement: Md3SideSheetPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Docks the sheet to the leading edge.
    #[must_use]
    pub const fn leading(mut self) -> Self {
        self.placement = Md3SideSheetPlacement::Leading;
        self
    }

    /// Docks the sheet to the trailing edge.
    #[must_use]
    pub const fn trailing(mut self) -> Self {
        self.placement = Md3SideSheetPlacement::Trailing;
        self
    }

    /// Sets the layout direction used for RTL mirroring.
    ///
    /// Without an explicit call the direction resolves from
    /// [`Md3Theme::direction`] at spawn; an explicit builder value always
    /// wins over the theme.
    #[must_use]
    pub const fn direction(mut self, direction: LayoutDirection) -> Self {
        self.direction = Some(direction);
        self
    }

    /// Sets right-to-left layout direction explicitly.
    #[must_use]
    pub const fn rtl(mut self, rtl: bool) -> Self {
        self.direction = Some(if rtl {
            LayoutDirection::Rtl
        } else {
            LayoutDirection::Ltr
        });
        self
    }

    /// Sets the initial detent.
    ///
    /// Side-sheet detents are a crate extension (Flutter's `BottomSheet`
    /// never steps detents on drag): inward travel expands a collapsed
    /// sheet, outward travel from Expanded collapses it (the width
    /// resolves as the detent fraction of the configured width), and a
    /// qualifying outward swipe hides the sheet.
    #[must_use]
    pub const fn detent(mut self, detent: Md3SheetDetent) -> Self {
        self.state.set_detent(detent);
        if let Md3SheetSizing::Fraction(_) = self.options.sizing {
            self.options.sizing = Md3SheetSizing::Fraction(detent.height_fraction());
        }
        self
    }

    /// Attaches arbitrary content below the title area (WP-6 mirror).
    #[must_use]
    pub const fn content(mut self, content: Entity) -> Self {
        self.options.content = Some(content);
        self
    }

    /// Sets the sizing mode; the fraction scales the configured width.
    #[must_use]
    pub const fn sizing(mut self, sizing: Md3SheetSizing) -> Self {
        self.options.sizing = sizing;
        if let Md3SheetSizing::Fraction(fraction) = sizing
            && fraction.is_finite()
        {
            self.state.fraction = fraction.clamp(0.0, 1.0);
        }
        self
    }

    /// Configures snap fractions (WP-6 mirror of the bottom sheet).
    #[must_use]
    pub fn detent_fractions(mut self, fractions: &[f32]) -> Self {
        self.options.detent_fractions = fractions.to_vec();
        self
    }

    /// Sets the modal barrier alpha (default 0.32).
    #[must_use]
    pub const fn barrier_alpha(mut self, alpha: f32) -> Self {
        self.options.barrier_alpha = fraction_or(alpha, 0.32);
        self
    }

    /// Alias of [`Self::swipe_to_dismiss`] (`enableDrag` parity).
    #[must_use]
    pub const fn enable_drag(mut self, enabled: bool) -> Self {
        self.swipe_to_dismiss = self.swipe_to_dismiss.enabled(enabled);
        self
    }

    /// Sets the surface elevation (WP-6 mirror); non-Level0 only.
    #[must_use]
    pub const fn elevation(mut self, elevation: ElevationLevel) -> Self {
        self.options.elevation = Some(ThemeElevation::new(elevation));
        self
    }

    /// Sets the surface elevation with a continuous height in dp
    /// (WP-26-1/F30 mirror of the bottom-sheet setter).
    #[must_use]
    pub const fn elevation_dp(mut self, elevation_dp: f32) -> Self {
        self.options.elevation = Some(ThemeElevation::at_dp(elevation_dp));
        self
    }

    /// Clips content to the sheet bounds (default `true`).
    #[must_use]
    pub const fn clip(mut self, clip: bool) -> Self {
        self.options.clip_behavior = Some(if clip {
            Md3BottomSheetClipBehavior::HardEdge
        } else {
            Md3BottomSheetClipBehavior::Visible
        });
        self
    }

    /// Sets the sheet width in density-independent pixels.
    #[must_use]
    pub const fn width(mut self, width_dp: f32) -> Self {
        self.width_dp = width_dp;
        self
    }

    /// Sets the interior-edge corner radius in density-independent pixels
    /// (WP-3, N-40). Default 16 dp, unchanged from the drawer borrowing.
    #[must_use]
    pub const fn corner_radius_dp(mut self, radius_dp: f32) -> Self {
        self.corner_radius_dp = radius_dp;
        self
    }

    /// Sets whether the sheet may be dismissed by the user.
    #[must_use]
    pub const fn dismissible(mut self, dismissible: bool) -> Self {
        self.state.dismissible = dismissible;
        self
    }

    /// Enables or disables the horizontal swipe-to-dismiss gesture.
    #[must_use]
    pub const fn swipe_to_dismiss(mut self, enabled: bool) -> Self {
        self.swipe_to_dismiss = self.swipe_to_dismiss.enabled(enabled);
        self
    }

    /// Adds the optional side drag handle.
    ///
    /// The handle is hidden by default to keep the static gallery rendering
    /// unchanged; the surface itself is always the pointer-drag target.
    #[must_use]
    pub const fn drag_handle(mut self, drag_handle: bool) -> Self {
        self.drag_handle = drag_handle;
        self
    }

    /// Adds a title text child.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Resolves the physical side for the configured direction.
    ///
    /// With no explicit direction this reports the LTR resolution; the
    /// theme direction only applies at spawn (see [`Self::direction`]).
    #[must_use]
    pub const fn resolved_side(&self) -> Md3ResolvedSide {
        match self.direction {
            Some(direction) => self.placement.resolve(direction),
            None => self.placement.resolve(LayoutDirection::Ltr),
        }
    }

    /// Spawns the side sheet, wrapped in a scrim when modal.
    #[must_use]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        self.spawn_inner(parent, theme, |_content, _sheet| {})
    }

    /// Spawns the side sheet with builder-closure `content`, mirroring
    /// [`Md3BottomSheet::spawn_with_content`](super::Md3BottomSheet::spawn_with_content):
    /// the closure runs inside the sheet surface's content column after
    /// the title; a pre-spawned [`Self::content`] entity stays mounted
    /// after it when both are set.
    #[must_use]
    pub fn spawn_with_content<F>(
        self,
        parent: &mut ChildSpawnerCommands<'_>,
        theme: &Md3Theme,
        content: F,
    ) -> Entity
    where
        F: FnOnce(&mut ChildSpawnerCommands<'_>, Entity),
    {
        self.spawn_inner(parent, theme, content)
    }

    /// Shared spawn body for [`Self::spawn`] / [`Self::spawn_with_content`].
    fn spawn_inner<F>(
        self,
        parent: &mut ChildSpawnerCommands<'_>,
        theme: &Md3Theme,
        content: F,
    ) -> Entity
    where
        F: FnOnce(&mut ChildSpawnerCommands<'_>, Entity),
    {
        let Self {
            state,
            placement,
            direction,
            width_dp,
            corner_radius_dp,
            title,
            drag_handle,
            swipe_to_dismiss,
            options,
        } = self;

        let side = placement.resolve(direction.unwrap_or(theme.direction));
        if !state.mode.is_modal() {
            return spawn_side_sheet_surface(
                parent,
                theme,
                state,
                side,
                width_dp,
                corner_radius_dp,
                title,
                drag_handle,
                swipe_to_dismiss,
                &options,
                content,
            );
        }

        let route_anchor = options.anchor_point;
        let route_direction = theme.direction;
        spawn_sheet_modal_scrim(
            parent,
            theme,
            !state.detent.is_hidden(),
            options.barrier_alpha,
            "Side sheet scrim".to_owned(),
            route_anchor,
            route_direction,
            crate::components::containment::surfaces::Md3RouteLayout::side_sheet(side.is_left()),
            |child| {
                spawn_side_sheet_surface(
                    child,
                    theme,
                    state,
                    side,
                    width_dp,
                    corner_radius_dp,
                    title,
                    drag_handle,
                    swipe_to_dismiss,
                    &options,
                    content,
                )
            },
        )
    }
}

impl Default for Md3SideSheet {
    fn default() -> Self {
        Self::new()
    }
}

/// Spawns a side sheet surface docked at `side` and returns its entity.
///
/// The surface is a full-height `Row`: the content column plus, when
/// `drag_handle` is set, a 48 dp handle strip carrying the vertical pill.
/// In fraction sizing the width is `width_dp` scaled by the sizing fraction;
/// content sizing fits the content instead. The shape rounds only the
/// interior edge, and the clip behaviour defaults to `HardEdge` (the
/// historical side-sheet default). Modal sheets are in-flow children of the
/// route wrapper; standard sheets are absolutely positioned.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive side-sheet surface spawn: shape, dock insets, unit-size rounding, safe-area, handle and spec/node assembly in one step"
)]
fn spawn_side_sheet_surface<F>(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    state: Md3SheetState,
    side: Md3ResolvedSide,
    width_dp: f32,
    corner_radius_dp: f32,
    title: Option<String>,
    drag_handle: bool,
    swipe_to_dismiss: Md3SwipeToDismiss,
    options: &SheetSurfaceOptions,
    content: F,
) -> Entity
where
    F: FnOnce(&mut ChildSpawnerCommands<'_>, Entity),
{
    let shape = match side {
        Md3ResolvedSide::Left => ShapeSpec::corners([0.0, corner_radius_dp, corner_radius_dp, 0.0]),
        Md3ResolvedSide::Right => {
            ShapeSpec::corners([corner_radius_dp, 0.0, 0.0, corner_radius_dp])
        }
    };
    let (left, right) = match side {
        Md3ResolvedSide::Left => (Val::Px(0.0), Val::Auto),
        Md3ResolvedSide::Right => (Val::Auto, Val::Px(0.0)),
    };
    let mut state = state;
    state.set_sheet_width(width_dp);
    let sizing_fraction = options.sizing.resolved_fraction(state.detent);
    let (node_width, spec_width) = if options.sizing.is_content() {
        (Val::Auto, Md3SizeMode::Fit)
    } else {
        let width = width_dp.max(0.0) * sizing_fraction;
        (Val::Px(width), Md3SizeMode::Fixed(width))
    };
    // Side sheets keep their historical clipped default when the
    // builder never chose (WP-27-3/F33 scopes the Visible default to
    // the Flutter bottom sheet).
    let clip_behavior = options
        .clip_behavior
        .unwrap_or(Md3BottomSheetClipBehavior::HardEdge);
    let overflow = (clip_behavior.overflow(), clip_behavior.layout_overflow());

    // WP-6 mirror: a 48 dp button strip beside the content column
    // carries the vertical pill; activation dismisses the sheet. The
    // surface is a Row, so the strip stretches the cross (vertical)
    // axis instead of anchoring to an interior cross edge.
    let handle = drag_handle.then(|| {
        let align_self = AlignSelf::Stretch;
        SheetHandleSpec {
            wrapper_node: Node {
                width: Val::Px(48.0),
                height: Val::Percent(100.0),
                align_self,
                flex_shrink: 0.0,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..Node::default()
            },
            pill_width_dp: BOTTOM_SHEET_DRAG_HANDLE_HEIGHT_DP,
            pill_height_dp: BOTTOM_SHEET_DRAG_HANDLE_WIDTH_DP,
            pill_color: options.drag_handle_color,
            description: "Dismiss side sheet",
        }
    });

    let spec = SheetSurfaceSpec {
        axis: Md3SheetDragAxis::side(side),
        shape,
        background_token: SemanticToken::SurfaceContainerLow,
        background_color: options.background_color,
        shadow_color: options.shadow_color,
        surface_tint_color: options.surface_tint_color,
        anchor_point: options.anchor_point,
        clip_behavior,
        clip_backdrop_color: options.clip_backdrop_color,
        traversal_edge_behavior: options.traversal_edge_behavior,
        layout_spec: Md3LayoutSpec {
            width: spec_width,
            height: Md3SizeMode::Percent(100.0),
            // Row: the handle strip sits beside the internal content
            // column instead of consuming the whole column height.
            direction: Md3Direction::Row,
            padding: Md3EdgeInsets::all(16.0),
            overflow: overflow.1,
            ..Md3LayoutSpec::default()
        },
        node: Node {
            // Modal sheets are in-flow flex children of the route's
            // DisplayFeatureSubScreen wrapper (F40): the wrapper's
            // padding bounds the sheet to the selected sub-screen,
            // whereas an absolute child ignores that padding.
            position_type: if state.mode.is_modal() {
                PositionType::Relative
            } else {
                PositionType::Absolute
            },
            left,
            right,
            top: Val::ZERO,
            bottom: Val::ZERO,
            width: node_width,
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            padding: UiRect::all(Val::Px(16.0)),
            border_radius: shape_to_border_radius(shape),
            overflow: overflow.0,
            display: if state.detent.is_hidden() {
                Display::None
            } else {
                Display::Flex
            },
            ..Node::default()
        },
        a11y_label: md3_builtin_label(&theme.locale, Md3BuiltInLabel::SideSheet).to_owned(),
        sizing_fraction,
        safe_area_policy: None,
        handle,
        // Interior edge: a left-docked sheet carries its strip after the
        // content column (right edge), a right-docked sheet before it
        // (left edge) — the Flutter gallery side-sheet alignment.
        handle_at_end: side.is_left(),
    };
    spawn_sheet_surface(
        parent,
        theme,
        state,
        swipe_to_dismiss,
        spec,
        options,
        title,
        content,
    )
}
