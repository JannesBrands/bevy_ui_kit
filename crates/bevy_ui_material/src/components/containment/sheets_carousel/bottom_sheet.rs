//! Bottom-sheet builder and surface spawning.

use super::sheet_interaction::{
    SheetHandleSpec, SheetSurfaceSpec, spawn_sheet_modal_scrim, spawn_sheet_surface,
};
use super::sheet_state::{
    Md3SheetAnimationStyle, Md3SheetDetent, Md3SheetDragAxis, Md3SheetKind, Md3SheetMode,
    Md3SheetSizing, Md3SheetState, Md3SwipeToDismiss,
};
use crate::components::containment::shape_to_border_radius;
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::layout::{Md3Direction, Md3EdgeInsets, Md3LayoutSpec, Md3Overflow, Md3SizeMode};
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes_more::Md3BottomSheetThemeData;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::safe_area_sync::{Md3SafeAreaPolicy, sanitize_safe_area_inset};
use crate::foundations::shape::ShapeSpec;
use crate::foundations::theme::Md3Theme;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::math::Vec2;
use bevy::ui::{
    AlignItems, Display, FlexDirection, JustifyContent, Node, Overflow, PositionType, UiRect, Val,
};
use bevy_ui_foundation::numeric::{fraction_or, positive_or};

/// Top corner radius of a Material Design 3 bottom sheet.
pub const BOTTOM_SHEET_TOP_RADIUS_DP: f32 = 28.0;

/// Maximum width of a Material Design 3 bottom sheet.
const BOTTOM_SHEET_MAX_WIDTH_DP: f32 = 640.0;

/// Default modal height cap as a fraction of the parent height.
///
/// Flutter's `_kDefaultScrollControlDisabledMaxHeightRatio = 9.0 / 16.0`
/// (`material/bottom_sheet.dart:32`) caps a modal sheet unless
/// `isScrollControlled` is true. Standard/persistent sheets are not capped
/// by the modal route.
pub const BOTTOM_SHEET_MODAL_MAX_HEIGHT_RATIO: f32 = 9.0 / 16.0;

/// Default nominal opacity of a modal bottom sheet's barrier.
///
/// Flutter's `showModalBottomSheet` fallback resolves an unset
/// barrier colour to the M3 default `colorScheme.scrim` at 32 %
/// (`material/bottom_sheet.dart:1371-1376`,
/// `generated/bottom_sheet_defaults_m3.g.dart:34`) — the same nominal
/// as [`crate::components::containment::surfaces::MODAL_SCRIM_ALPHA`].
/// `Colors.black54` is only the Material 2 fallback and the route
/// getter's own default (`bottom_sheet.dart:1123`).
///
/// The painted alpha is re-solved against the scheme surface at
/// spawn, so Bevy's linear blend equals Flutter's sRGB blend.
///
/// Hosts override it per sheet via [`Md3BottomSheet::barrier_alpha`].
pub const BOTTOM_SHEET_BARRIER_ALPHA: f32 = 0.32;

/// Width of the bottom-sheet drag handle.
pub const BOTTOM_SHEET_DRAG_HANDLE_WIDTH_DP: f32 = 32.0;

/// Height of the bottom-sheet drag handle.
pub const BOTTOM_SHEET_DRAG_HANDLE_HEIGHT_DP: f32 = 4.0;

/// How a bottom sheet clips content that overflows its shape.
///
/// Mirrors Flutter's `BottomSheet.clipBehavior`
/// (`bottom_sheet.dart:96,217-220,363`): widget `??` theme `??`
/// `Clip.none`, so [`Self::Visible`] is the default here too (WP-27-3/
/// F33 — the pre-WP-27-3 builder clipped by default).
///
/// The clipping variants keep `bevy_ui`'s rectangular `Overflow::clip()`
/// bound on the surface node and additionally cut the corners along the
/// shape arc with foundation occluders, like
/// [`Md3DialogClipBehavior`](crate::components::containment::Md3DialogClipBehavior).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3BottomSheetClipBehavior {
    /// Clip content to the sheet shape with a hard edge (Flutter
    /// `Clip.hardEdge`).
    HardEdge,
    /// Clip content to the sheet shape with anti-aliased edges
    /// (Flutter `Clip.antiAlias`); the foundation occluder shader
    /// already blends its arc edge over one pixel, so this paints the
    /// same as [`Self::HardEdge`] today and is kept distinct for
    /// parity.
    AntiAlias,
    /// Let content paint outside the sheet bounds (Flutter
    /// `Clip.none`, the default).
    #[default]
    Visible,
}

impl Md3BottomSheetClipBehavior {
    /// Returns `true` when content is clipped to the sheet shape.
    #[must_use]
    pub const fn clips(self) -> bool {
        matches!(self, Self::HardEdge | Self::AntiAlias)
    }

    /// `bevy_ui` overflow value for this behaviour.
    #[must_use]
    pub const fn overflow(self) -> Overflow {
        match self {
            Self::HardEdge | Self::AntiAlias => Overflow::clip(),
            Self::Visible => Overflow::visible(),
        }
    }

    /// Backend-neutral overflow value for this behaviour.
    #[must_use]
    pub const fn layout_overflow(self) -> Md3Overflow {
        match self {
            Self::HardEdge | Self::AntiAlias => Md3Overflow::Clip,
            Self::Visible => Md3Overflow::Visible,
        }
    }
}

/// Tri-state width cap for a bottom sheet (WP-28-2/F34).
///
/// Flutter's `BottomSheet.constraints` takes a `BoxConstraints` whose
/// `maxWidth` may be `double.infinity`: an explicit infinite cap replaces
/// the M3 640 dp default rather than falling back to it
/// (`bottom_sheet.dart:353-354,414-418`).
///
/// `None` on the options slot means "unset" (resolve theme > 640 dp),
/// [`Self::Unbounded`] means explicitly unbounded, and [`Self::Dp`]
/// carries an explicit finite cap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum SheetWidthCap {
    /// No width cap (Flutter `BoxConstraints(maxWidth: infinity)`).
    Unbounded,
    /// Finite width cap in dp.
    Dp(f32),
}

/// Converts a dp cap slot (`None`/`Some(f32)`) into a tri-state cap:
/// positive infinity is explicitly unbounded, finite positive values are a
/// dp cap, and every other value leaves the slot unset.
const fn sheet_width_cap_from_dp(width_dp: f32) -> Option<SheetWidthCap> {
    if width_dp == f32::INFINITY {
        Some(SheetWidthCap::Unbounded)
    } else if width_dp.is_finite() && width_dp > 0.0 {
        Some(SheetWidthCap::Dp(width_dp))
    } else {
        None
    }
}

/// Spawn-time surface options shared by the bottom-sheet spawn paths.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct SheetSurfaceOptions {
    /// Pre-spawned content entity mounted below the handle/title area.
    pub(super) content: Option<Entity>,
    /// Height sizing mode (content-sized by default).
    pub(super) sizing: Md3SheetSizing,
    /// Snap fractions for fraction sizing; empty keeps detent stepping.
    pub(super) detent_fractions: Vec<f32>,
    /// Width cap tri-state: `None` resolves theme > M3 default (640),
    /// `Some(Unbounded)` removes the cap, `Some(Dp(dp))` caps at dp.
    pub(super) max_width_dp: Option<SheetWidthCap>,
    pub(super) max_fraction_height: Option<f32>,
    /// Content clipping (`BottomSheet.clipBehavior`, WP-27-3/F33);
    /// `None` resolves theme > `Visible` (bottom) resp. the side
    /// sheet's historical clipped default.
    pub(super) clip_behavior: Option<Md3BottomSheetClipBehavior>,
    /// Concrete backdrop for the shape-clip corner occluders
    /// (WP-27-3/F33); `None` resolves per presentation.
    pub(super) clip_backdrop_color: Option<Color>,
    /// Width floor in dp (`constraints.minWidth`, WP-27-3/F34).
    pub(super) min_width_dp: Option<f32>,
    /// Height floor in dp (`constraints.minHeight`, WP-27-3/F34).
    pub(super) min_height_dp: Option<f32>,
    /// Height cap in dp (`constraints.maxHeight`, WP-27-3/F34); wins
    /// over the internal fraction/9-16 caps when set.
    pub(super) max_height_dp: Option<f32>,
    /// Modal-route traversal edge behaviour (`None` resolves to Flutter's
    /// `parentScope` route default at spawn; standard sheets publish none;
    /// WP-27-3/F36, WP-29-1/F36).
    pub(super) traversal_edge_behavior: Option<bevy_ui_foundation::TraversalEdgeBehavior>,
    /// Resolved elevation; `None` resolves from theme data.
    pub(super) elevation: Option<ThemeElevation>,
    /// Modal scrim opacity (Flutter `Colors.black54` by default).
    pub(super) barrier_alpha: f32,
    /// Whether the 9/16 modal height cap is lifted (`isScrollControlled`).
    pub(super) scroll_controlled: bool,
    /// Concrete fill override (`BottomSheet.backgroundColor`); wins
    /// over the theme token slots (WP-26-1/F32).
    pub(super) background_color: Option<Color>,
    /// Shadow colour (`BottomSheet.shadowColor`).
    pub(super) shadow_color: Option<Color>,
    /// Surface tint colour (`BottomSheet`/`Material.surfaceTintColor`).
    pub(super) surface_tint_color: Option<Color>,
    /// Corner geometry override (`BottomSheet.shape`).
    pub(super) shape: Option<ShapeSpec>,
    /// Drag-handle pill colour (`BottomSheet.dragHandleColor`).
    pub(super) drag_handle_color: Option<Color>,
    /// Drag-handle pill size `(width, height)` in dp
    /// (`BottomSheet.dragHandleSize`).
    pub(super) drag_handle_size: Option<(f32, f32)>,
    /// Route anchor point (`showModalBottomSheet(anchorPoint:)`).
    pub(super) anchor_point: Option<Vec2>,
    /// Optional enter/exit animation overrides (Flutter
    /// `BottomSheet.animationStyle` / `showModalBottomSheet(
    /// sheetAnimationStyle:)`).
    pub(super) animation_style: Option<Md3SheetAnimationStyle>,
}

impl Default for SheetSurfaceOptions {
    fn default() -> Self {
        Self {
            content: None,
            sizing: Md3SheetSizing::Content,
            detent_fractions: Vec::new(),
            max_width_dp: None,
            max_fraction_height: None,
            clip_behavior: None,
            clip_backdrop_color: None,
            min_width_dp: None,
            min_height_dp: None,
            max_height_dp: None,
            traversal_edge_behavior: None,
            elevation: None,
            barrier_alpha: BOTTOM_SHEET_BARRIER_ALPHA,
            scroll_controlled: false,
            background_color: None,
            shadow_color: None,
            surface_tint_color: None,
            shape: None,
            drag_handle_color: None,
            drag_handle_size: None,
            anchor_point: None,
            animation_style: None,
        }
    }
}

/// Builder for a Material Design 3 bottom sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct Md3BottomSheet {
    state: Md3SheetState,
    // Tri-state so `Md3BottomSheetThemeData.show_drag_handle` can fill
    // the unset slot (Flutter: widget ?? theme ?? false).
    drag_handle: Option<bool>,
    swipe_to_dismiss: Md3SwipeToDismiss,
    title: Option<String>,
    use_safe_area: bool,
    bottom_inset_dp: Option<f32>,
    options: SheetSurfaceOptions,
    theme_data: Option<Md3BottomSheetThemeData>,
    barrier_label: Option<String>,
}

impl Md3BottomSheet {
    /// Creates a standard, content-sized bottom sheet.
    ///
    /// Flutter's `BottomSheet` wraps its builder content; use
    /// [`Self::sizing`] with [`Md3SheetSizing::Fraction`] for the crate's
    /// explicit percentage-detent extension. WP-6 (N-30): the drag handle
    /// defaults **off** (Flutter's behaviour) — opt in with
    /// [`Self::drag_handle`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: Md3SheetState::new(Md3SheetKind::Bottom, Md3SheetMode::Standard),
            drag_handle: None,
            swipe_to_dismiss: Md3SwipeToDismiss::new(),
            title: None,
            use_safe_area: false,
            bottom_inset_dp: None,
            theme_data: None,
            barrier_label: None,
            options: SheetSurfaceOptions {
                content: None,
                sizing: Md3SheetSizing::Content,
                detent_fractions: Vec::new(),
                max_width_dp: None,
                max_fraction_height: None,
                clip_behavior: None,
                clip_backdrop_color: None,
                min_width_dp: None,
                min_height_dp: None,
                max_height_dp: None,
                traversal_edge_behavior: None,
                elevation: None,
                barrier_alpha: BOTTOM_SHEET_BARRIER_ALPHA,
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

    /// Sets the initial detent.
    ///
    /// The detent records the logical open state and drives height only
    /// with the explicit [`Md3SheetSizing::Fraction`] extension; the
    /// default [`Md3SheetSizing::Content`] keeps Flutter's content-driven
    /// height (still capped to 9/16 on modal routes unless
    /// [`Self::scroll_controlled`]).
    #[must_use]
    pub const fn detent(mut self, detent: Md3SheetDetent) -> Self {
        self.state.set_detent(detent);
        if let Md3SheetSizing::Fraction(_) = self.options.sizing {
            self.options.sizing = Md3SheetSizing::Fraction(detent.height_fraction());
        }
        self
    }

    /// Attaches arbitrary content below the handle/title area (WP-6, N-29).
    #[must_use]
    pub const fn content(mut self, content: Entity) -> Self {
        self.options.content = Some(content);
        self
    }

    /// Sets the sizing mode (WP-6, N-29): content-sized (the default,
    /// matching Flutter's `BottomSheet`) or an explicit fraction-of-viewport
    /// detent extension.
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

    /// Configures snap fractions (WP-6, F-07), e.g. `&[0.25, 0.5, 1.0]`.
    /// Values are clamped/sorted at spawn; an empty usable list leaves
    /// the legacy detent stepping in place.
    ///
    /// This is a crate extension (analogous to Flutter's
    /// `DraggableScrollableSheet`) and only drives height with
    /// [`Md3SheetSizing::Fraction`]; the default content-sized sheet keeps
    /// Flutter `BottomSheet`'s dismiss-or-settle drag behavior.
    #[must_use]
    pub fn detent_fractions(mut self, fractions: &[f32]) -> Self {
        self.options.detent_fractions = fractions.to_vec();
        self
    }

    /// Caps the sheet width in dp (default 640, Flutter's constraint;
    /// an explicit call wins over
    /// [`Md3BottomSheetThemeData::max_width_dp`]).
    ///
    /// Positive infinity maps to an explicit unbounded width (Flutter
    /// `BoxConstraints(maxWidth: infinity)`), replacing the 640 dp default;
    /// non-finite non-infinite or non-positive values are ignored (the slot
    /// stays unset, so theme/default resolution applies). See also
    /// [`Self::unbounded_width`] and [`Self::constraints`].
    #[must_use]
    pub const fn max_width_dp(mut self, width_dp: f32) -> Self {
        if let Some(cap) = sheet_width_cap_from_dp(width_dp) {
            self.options.max_width_dp = Some(cap);
        }
        self
    }

    /// Removes the sheet width cap entirely (Flutter
    /// `BottomSheet.constraints: BoxConstraints(maxWidth: infinity)`,
    /// `bottom_sheet.dart:353-354,414-418`; WP-28-2/F34).
    ///
    /// Explicitly unbounded wins over finite theme caps and replaces the M3
    /// 640 dp default; a route `anchor_point` still confines the sheet
    /// to its display sub-screen through the route wrapper.
    #[must_use]
    pub const fn unbounded_width(mut self) -> Self {
        self.options.max_width_dp = Some(SheetWidthCap::Unbounded);
        self
    }

    /// Caps the sheet height at a viewport fraction.
    ///
    /// On modal sheets without [`Self::scroll_controlled`] this overrides
    /// Flutter's default 9/16 `scrollControlDisabledMaxHeightRatio` cap;
    /// on standard sheets and scroll-controlled modal sheets it remains an
    /// explicit crate constraint cap.
    #[must_use]
    pub const fn max_fraction_height(mut self, fraction: f32) -> Self {
        self.options.max_fraction_height = if fraction.is_finite() {
            Some(fraction.clamp(0.0, 1.0))
        } else {
            None
        };
        self
    }

    /// Sets the sheet width floor in dp (Flutter
    /// `BottomSheet.constraints.minWidth`, `bottom_sheet.dart:97,222-235`;
    /// WP-27-3/F34).
    ///
    /// Written to both the surface `Node.min_width` and its
    /// [`Md3LayoutSpec::min_width`](crate::core::layout::Md3LayoutSpec);
    /// unset, the width floor stays the node's automatic minimum.
    /// Wins over [`Md3BottomSheetThemeData::min_width_dp`]; a
    /// non-finite value is ignored at spawn, a negative one clamps to
    /// 0 (the dialog sanitize rule), and a floor above the width cap
    /// clamps down to the cap (Flutter's normalized
    /// `BoxConstraints`).
    #[must_use]
    pub const fn min_width_dp(mut self, min_width_dp: f32) -> Self {
        self.options.min_width_dp = Some(min_width_dp);
        self
    }

    /// Sets the sheet height floor in dp (`constraints.minHeight`;
    /// WP-27-3/F34). Written to the surface `Node.min_height` and its
    /// layout spec; wins over
    /// [`Md3BottomSheetThemeData::min_height_dp`]; a floor above a
    /// height cap clamps down to the cap at spawn (non-finite values
    /// are ignored, negative ones clamp to 0).
    #[must_use]
    pub const fn min_height_dp(mut self, min_height_dp: f32) -> Self {
        self.options.min_height_dp = Some(min_height_dp);
        self
    }

    /// Sets the sheet height cap in dp (`constraints.maxHeight`;
    /// WP-27-3/F34). Written to the surface `Node.max_height` and its
    /// layout spec; wins over
    /// [`Md3BottomSheetThemeData::max_height_dp`] and over the internal
    /// fraction / 9-16 caps ([`Self::max_fraction_height`] then only
    /// mirrors the spec height mode). Non-finite values are ignored
    /// at spawn.
    #[must_use]
    pub const fn max_height_dp(mut self, max_height_dp: f32) -> Self {
        self.options.max_height_dp = Some(max_height_dp);
        self
    }

    /// Sets the sheet constraints from a Flutter `BoxConstraints`
    /// (`BottomSheet.constraints`, WP-27-3/F34 + WP-28-2/F34).
    ///
    /// Finite min/max width and height edges decompose into the per-edge
    /// setters above (the width cap replaces the 640 dp M3 default), and an
    /// infinite `max_width` (`BoxConstraints(maxWidth: infinity)`) maps to
    /// an explicit unbounded width rather than a slot fallback.
    #[must_use]
    pub fn constraints(mut self, constraints: bevy_ui_foundation::BoxConstraints) -> Self {
        if constraints.max_width == f32::INFINITY {
            self.options.max_width_dp = Some(SheetWidthCap::Unbounded);
        } else if constraints.max_width.is_finite()
            && let Some(cap) = sheet_width_cap_from_dp(constraints.max_width)
        {
            self.options.max_width_dp = Some(cap);
        }
        if constraints.min_width.is_finite() && constraints.min_width > 0.0 {
            self.options.min_width_dp = Some(constraints.min_width);
        }
        if constraints.max_height.is_finite() {
            self.options.max_height_dp = Some(constraints.max_height);
        }
        if constraints.min_height.is_finite() && constraints.min_height > 0.0 {
            self.options.min_height_dp = Some(constraints.min_height);
        }
        self
    }

    /// Sets how content that overflows the sheet shape is clipped
    /// (Flutter `BottomSheet.clipBehavior`, `bottom_sheet.dart:96,363`;
    /// WP-27-3/F33).
    ///
    /// The default is [`Md3BottomSheetClipBehavior::Visible`]
    /// (`Clip.none`, Flutter's `widget ?? theme ?? Clip.none`); the
    /// clipping variants bound the surface with `Overflow::clip()` and
    /// paint foundation corner-cutout occluders along the shape arc.
    /// Wins over [`Md3BottomSheetThemeData::clip_behavior`].
    #[must_use]
    pub const fn clip_behavior(mut self, behavior: Md3BottomSheetClipBehavior) -> Self {
        self.options.clip_behavior = Some(behavior);
        self
    }

    /// Sets the backdrop colour the shape-clip corner occluders paint
    /// (WP-27-3/F33). Unset, a modal sheet cuts against its scrim
    /// colour and a standard sheet against the scheme `surface` fill
    /// (the card/dialog precedent).
    #[must_use]
    pub const fn clip_backdrop_color(mut self, color: Color) -> Self {
        self.options.clip_backdrop_color = Some(color);
        self
    }

    /// Clips content to the sheet bounds (legacy boolean form of
    /// [`Self::clip_behavior`]): `true` selects
    /// [`Md3BottomSheetClipBehavior::HardEdge`], `false` selects
    /// [`Md3BottomSheetClipBehavior::Visible`] (Flutter's `Clip.none`,
    /// the default since WP-27-3/F33).
    #[must_use]
    pub const fn clip(mut self, clip: bool) -> Self {
        self.options.clip_behavior = Some(if clip {
            Md3BottomSheetClipBehavior::HardEdge
        } else {
            Md3BottomSheetClipBehavior::Visible
        });
        self
    }

    /// Overrides the modal route's traversal edge behaviour (Bevy
    /// extension; WP-27-3/F36, WP-29-1/F36).
    ///
    /// Flutter's `showModalBottomSheet` has no `traversalEdgeBehavior`
    /// parameter (`bottom_sheet.dart:1286-1333`): its
    /// `ModalBottomSheetRoute` inherits
    /// `Navigator.routeTraversalEdgeBehavior` (`routes.dart:1120-1134`),
    /// whose default is `parentScope` (`navigator.dart:1278,1606`).
    ///
    /// This builder mirrors that route default for an unset policy and lets
    /// a Bevy host override it. Only the modal presentation is a route (a
    /// standard sheet publishes no traversal policy).
    ///
    /// Carried on the modal sheet surface next to its `TabGroup`
    /// ([`Md3TraversalEdgeBehavior`](super::super::Md3TraversalEdgeBehavior))
    /// and published into the foundation focus scope while the modal
    /// route is open; the carrier ends on dismissal and is restored by
    /// reopening.
    #[must_use]
    pub const fn traversal_edge_behavior(
        mut self,
        behavior: bevy_ui_foundation::TraversalEdgeBehavior,
    ) -> Self {
        self.options.traversal_edge_behavior = Some(behavior);
        self
    }

    /// Sets the surface elevation; only non-zero values attach a
    /// `ThemeElevation` (shadow), the default stays tonal.
    #[must_use]
    pub const fn elevation(mut self, elevation: ElevationLevel) -> Self {
        self.options.elevation = Some(ThemeElevation::new(elevation));
        self
    }

    /// Sets the surface elevation with a continuous height in dp
    /// (Flutter `BottomSheet.elevation`, `bottom_sheet.dart:199` — a
    /// free `double`).
    ///
    /// Wins over [`Self::elevation`] / theme data when called last;
    /// non-finite or negative values collapse to 0 dp (no shadow).
    #[must_use]
    pub const fn elevation_dp(mut self, elevation_dp: f32) -> Self {
        self.options.elevation = Some(ThemeElevation::at_dp(elevation_dp));
        self
    }

    /// Sets the concrete surface fill (`BottomSheet.backgroundColor`,
    /// `bottom_sheet.dart:180-183`).
    ///
    /// Wins over the theme token slots in both modes (the modal token
    /// applies only when no concrete colour is set); paints as a
    /// spawn-time snapshot like every explicit surface colour in this
    /// crate, so no `ThemeBackgroundColor` binding is attached.
    #[must_use]
    pub const fn background_color(mut self, color: Color) -> Self {
        self.options.background_color = Some(color);
        self
    }

    /// Sets the shadow colour under the sheet
    /// (`BottomSheet.shadowColor`, `bottom_sheet.dart:185-197`),
    /// painted through the `ThemeShadowColor` elevation channel.
    /// Flutter's M3 default is transparent; unset keeps the theme
    /// shadow role at the sheet's elevation.
    #[must_use]
    pub const fn shadow_color(mut self, color: Color) -> Self {
        self.options.shadow_color = Some(color);
        self
    }

    /// Sets the surface tint colour
    /// (`BottomSheetThemeData.surfaceTintColor`), composited over the
    /// fill at the sheet elevation's M3 opacity
    /// (`apply_surface_tint`). With a tint set the fill paints as a
    /// spawn-time snapshot (no token binding), matching the button
    /// surface precedent.
    #[must_use]
    pub const fn surface_tint_color(mut self, color: Color) -> Self {
        self.options.surface_tint_color = Some(color);
        self
    }

    /// Sets the corner geometry (`BottomSheet.shape`,
    /// `bottom_sheet.dart:201-206`); wins over
    /// [`Md3BottomSheetThemeData::shape`].
    #[must_use]
    pub const fn shape(mut self, shape: ShapeSpec) -> Self {
        self.options.shape = Some(shape);
        self
    }

    /// Sets the drag-handle pill colour
    /// (`BottomSheet.dragHandleColor`, `bottom_sheet.dart:150-158`;
    /// default `onSurfaceVariant`).
    #[must_use]
    pub const fn drag_handle_color(mut self, color: Color) -> Self {
        self.options.drag_handle_color = Some(color);
        self
    }

    /// Sets the drag-handle pill size in dp
    /// (`BottomSheet.dragHandleSize`; Flutter default `Size(32, 4)`).
    ///
    /// Each edge sanitises independently at spawn: non-finite or
    /// non-positive values fall back to that edge's default.
    #[must_use]
    pub const fn drag_handle_size(mut self, width_dp: f32, height_dp: f32) -> Self {
        self.options.drag_handle_size = Some((width_dp, height_dp));
        self
    }

    /// Sets the modal barrier accessibility label
    /// (`showModalBottomSheet(barrierLabel:)`, `bottom_sheet.dart:1293`).
    ///
    /// Replaces the scrim node's label; unset keeps the stock
    /// "Bottom sheet scrim" label.
    #[must_use]
    pub fn barrier_label(mut self, label: impl Into<String>) -> Self {
        self.barrier_label = Some(label.into());
        self
    }

    /// Sets the route anchor point
    /// (`showModalBottomSheet(anchorPoint:)`, `bottom_sheet.dart:1305`).
    ///
    /// Carried on the sheet surface as
    /// [`Md3SheetAnchorPoint`](super::Md3SheetAnchorPoint) and applied
    /// by the route's Foundation `DisplayFeatureSubScreen` wrapper
    /// (ADAPT-29).
    ///
    /// Flutter wraps the modal route in a `DisplayFeatureSubScreen`
    /// (`bottom_sheet.dart:1131`), so the wrapper pads to the sub-screen
    /// closest to the anchor and publishes the reduced child media query;
    /// without obstructing display features it is a zero-padding
    /// passthrough.
    ///
    /// Without an anchor the wrapper follows the theme direction (LTR
    /// top-left, RTL top-right).
    #[must_use]
    pub const fn anchor_point(mut self, anchor_point: Vec2) -> Self {
        self.options.anchor_point = Some(anchor_point);
        self
    }

    /// Overrides the sheet's enter/exit animation (`BottomSheet.animationStyle`
    /// / `showModalBottomSheet(sheetAnimationStyle:)`,
    /// `material/bottom_sheet.dart:676,890,1040-1049`).
    ///
    /// Unset style fields keep the stock Flutter defaults: 250 ms
    /// `legacyDecelerate` enter and 200 ms flipped exit. The resolved style
    /// is attached to the surface as [`Md3SheetAnimationStyle`] and drives
    /// open, dismiss, and drag-settle/height transitions.
    #[must_use]
    pub const fn animation_style(mut self, style: Md3SheetAnimationStyle) -> Self {
        self.options.animation_style = Some(style);
        self
    }

    /// Disables the sheet's enter and exit animations
    /// (`AnimationStyle.noAnimation`): transitions settle immediately while
    /// state/opacity/translation snap to their endpoints.
    #[must_use]
    pub const fn no_animation(mut self) -> Self {
        self.options.animation_style = Some(Md3SheetAnimationStyle::NO_ANIMATION);
        self
    }

    /// Sets the component-theme overrides (`BottomSheetThemeData`,
    /// WP-24-5) resolved under the builder parameters and over
    /// `Md3Theme::bottom_sheet_theme` (modal fields apply only to
    /// modal sheets).
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3BottomSheetThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets the modal barrier alpha (default 0.54 = Flutter's
    /// `Colors.black54`, `bottom_sheet.dart:1106`; md-nav WP-21-1,
    /// NAV-02). Non-finite values fall back to that default.
    #[must_use]
    pub const fn barrier_alpha(mut self, alpha: f32) -> Self {
        self.options.barrier_alpha = fraction_or(alpha, BOTTOM_SHEET_BARRIER_ALPHA);
        self
    }

    /// Marks the sheet scroll-controlled (Flutter's `isScrollControlled`):
    /// lifts the default 9/16 modal height cap so content or explicit
    /// fraction detents can fill the parent (WP-6, N-31).
    #[must_use]
    pub const fn scroll_controlled(mut self, scroll_controlled: bool) -> Self {
        self.options.scroll_controlled = scroll_controlled;
        self
    }

    /// Alias of [`Self::swipe_to_dismiss`] for route-API parity
    /// (`enableDrag`, WP-6 F-08).
    #[must_use]
    pub const fn enable_drag(mut self, enabled: bool) -> Self {
        self.swipe_to_dismiss = self.swipe_to_dismiss.enabled(enabled);
        self
    }

    /// Enables or disables the drag handle.
    ///
    /// Wins over `Md3BottomSheetThemeData.show_drag_handle`; unset
    /// keeps the Flutter default (`false` unless the theme sets it).
    #[must_use]
    pub const fn drag_handle(mut self, drag_handle: bool) -> Self {
        self.drag_handle = Some(drag_handle);
        self
    }

    /// Enables or disables swipe-to-dismiss.
    #[must_use]
    pub const fn swipe_to_dismiss(mut self, enabled: bool) -> Self {
        self.swipe_to_dismiss = self.swipe_to_dismiss.enabled(enabled);
        self
    }

    /// Sets whether the sheet may be dismissed by the user.
    #[must_use]
    pub const fn dismissible(mut self, dismissible: bool) -> Self {
        self.state.dismissible = dismissible;
        self
    }

    /// Adds a title text child.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets whether the sheet keeps its content clear of the
    /// bottom system inset (`showModalBottomSheet(useSafeArea: …)`,
    /// `material/bottom_sheet.dart:1164-1166`; default `false`).
    ///
    /// With safe area on, the maintained bottom inset becomes
    /// bottom padding inside the sheet: the detent height (a
    /// viewport fraction) is unchanged, the content area shrinks
    /// by the inset.
    ///
    /// In this crate's percent-detent model the bottom edge is the
    /// maintained one. Flutter's `SafeArea(bottom: false)` instead pads
    /// the top/sides of a content-sized sheet, which has no equivalent
    /// for a bottom-anchored fraction height.
    ///
    /// Calling [`Self::bottom_inset_dp`] afterwards re-enables it with the
    /// pinned value.
    #[must_use]
    pub const fn use_safe_area(mut self, use_safe_area: bool) -> Self {
        self.use_safe_area = use_safe_area;
        self
    }

    /// Pins a hard bottom inset in `dp` instead of reading the
    /// viewport, and enables [`Self::use_safe_area`].
    ///
    /// The value wins over `Md3ViewportContext.safe_area.bottom`
    /// and also applies when no viewport context exists; negative
    /// or non-finite values sanitise to `0.0`.
    #[must_use]
    pub const fn bottom_inset_dp(mut self, inset_dp: f32) -> Self {
        self.use_safe_area = true;
        self.bottom_inset_dp = Some(sanitize_safe_area_inset(inset_dp));
        self
    }

    /// Returns the configured sheet state.
    #[must_use]
    pub fn state(self) -> Md3SheetState {
        self.state
    }

    /// Spawns the bottom sheet, wrapped in a scrim when modal.
    #[must_use]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        self.spawn_inner(parent, theme, |_, _| {})
    }

    /// Spawns the bottom sheet like [`Self::spawn`] and additionally
    /// runs `content` inside the surface, after the drag-handle/title
    /// sections (WP-27-3/F31).
    ///
    /// This is the builder-closure path behind Flutter's
    /// `BottomSheet(builder:)` (`bottom_sheet.dart:99,120`): the
    /// closure receives the surface's child spawner plus the surface
    /// entity itself, so hosts spawn custom content (and wire
    /// observers that need the sheet entity) exactly like
    /// [`Md3Dialog::spawn_with_content`][dialog-content].
    ///
    /// Like a Flutter `builder` child it lands inside the sheet
    /// `Material` surface; the pre-spawned [`Self::content`] entity
    /// convenience stays mounted after it when both are set. With
    /// [`Self::drag_handle`] the handle overlays above the content
    /// strip, mirroring Flutter's handle `Stack` + top padding.
    ///
    /// [dialog-content]: crate::components::containment::Md3Dialog::spawn_with_content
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
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive bottom-sheet spawn assembling the theme merge, options, modal scrim and surface closure; splitting would only duplicate the builder fields"
    )]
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
            drag_handle,
            swipe_to_dismiss,
            title,
            use_safe_area,
            bottom_inset_dp,
            options,
            theme_data,
            barrier_label,
        } = self;
        // WP-24-5 + WP-26-1/F32: effective theme = builder clone filled
        // from `Md3Theme.bottom_sheet_theme`; builder parameters win,
        // modal fields apply only in modal mode, and the continuous
        // `*_dp` theme doubles win over their level aliases.
        let theme_data = theme_data
            .unwrap_or_default()
            .filled_from_opt(theme.bottom_sheet_theme.as_ref());
        let mut options = options;
        if options.elevation.is_none() {
            options.elevation = if state.mode.is_modal() {
                theme_data
                    .modal_elevation_dp
                    .map(ThemeElevation::at_dp)
                    .or_else(|| theme_data.modal_elevation.map(ThemeElevation::new))
                    .or_else(|| theme_data.elevation_dp.map(ThemeElevation::at_dp))
                    .or_else(|| theme_data.elevation.map(ThemeElevation::new))
            } else {
                theme_data
                    .elevation_dp
                    .map(ThemeElevation::at_dp)
                    .or_else(|| theme_data.elevation.map(ThemeElevation::new))
            };
        }
        if options.shadow_color.is_none() {
            options.shadow_color = theme_data.shadow_color;
        }
        if options.surface_tint_color.is_none() {
            options.surface_tint_color = theme_data.surface_tint_color;
        }
        if options.shape.is_none() {
            options.shape = theme_data.shape;
        }
        if options.drag_handle_color.is_none() {
            options.drag_handle_color = theme_data.drag_handle_color;
        }
        if options.drag_handle_size.is_none() {
            options.drag_handle_size = theme_data.drag_handle_size;
        }
        // WP-27-3/F33+F34: clip behaviour + constraint edges resolve
        // widget > theme > Flutter default (`bottom_sheet.dart:353-354,363`).
        // Both slots are `Option` on the builder (the dialog/card
        // pattern), so an explicit widget `Visible`/640 dp cap still
        // wins over the theme; the M3 defaults (Visible, 640 dp) apply
        // only when neither slot is set (resolved in
        // `spawn_bottom_sheet_surface`).
        if options.max_width_dp.is_none() {
            options.max_width_dp = theme_data.max_width_dp.and_then(sheet_width_cap_from_dp);
        }
        if options.min_width_dp.is_none() {
            options.min_width_dp = theme_data.min_width_dp;
        }
        if options.min_height_dp.is_none() {
            options.min_height_dp = theme_data.min_height_dp;
        }
        if options.max_height_dp.is_none() {
            options.max_height_dp = theme_data.max_height_dp;
        }
        if options.clip_behavior.is_none() {
            options.clip_behavior = theme_data.clip_behavior;
        }
        let drag_handle =
            drag_handle.unwrap_or_else(|| theme_data.show_drag_handle.unwrap_or(false));

        if !state.mode.is_modal() {
            return spawn_bottom_sheet_surface(
                parent,
                theme,
                state,
                drag_handle,
                swipe_to_dismiss,
                title,
                use_safe_area,
                bottom_inset_dp,
                &options,
                &theme_data,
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
            barrier_label.unwrap_or_else(|| "Bottom sheet scrim".to_owned()),
            route_anchor,
            route_direction,
            crate::components::containment::surfaces::Md3RouteLayout::bottom_sheet(),
            |child| {
                spawn_bottom_sheet_surface(
                    child,
                    theme,
                    state,
                    drag_handle,
                    swipe_to_dismiss,
                    title,
                    use_safe_area,
                    bottom_inset_dp,
                    &options,
                    &theme_data,
                    content,
                )
            },
        )
    }
}

impl Default for Md3BottomSheet {
    fn default() -> Self {
        Self::new()
    }
}

/// Sanitises one constraint edge (WP-27-3/F34): finite values clamp
/// at zero, everything else (non-finite) drops to `None`.
const fn sanitize_constraint_edge(edge_dp: Option<f32>) -> Option<f32> {
    match edge_dp {
        Some(edge) if edge.is_finite() => Some(if edge > 0.0 { edge } else { 0.0 }),
        _ => None,
    }
}

/// Resolved bottom-sheet constraint edges (WP-27-3/F34 + WP-28-2/F34).
struct ResolvedSheetConstraints {
    /// Width cap in dp; `None` means explicitly unbounded (Flutter
    /// `BoxConstraints(maxWidth: infinity)`).
    width_cap: Option<f32>,
    /// Width floor in dp, clamped to a finite cap.
    width_floor: Option<f32>,
    /// Height floor in dp (explicit cap only), clamped to it.
    height_floor: Option<f32>,
    /// Explicit height cap in dp, when the host set one.
    height_cap: Option<f32>,
}

/// Sanitises and normalizes the builder/theme constraint edges:
/// mins clamp to their caps like Flutter's normalized
/// `BoxConstraints`; an explicit unbounded width cap stays uncapped, and
/// the unset width cap resolves to the M3 640 dp default
/// (`bottom_sheet.dart:1486`).
fn resolve_sheet_constraints(options: &SheetSurfaceOptions) -> ResolvedSheetConstraints {
    let width_cap = match options.max_width_dp {
        Some(SheetWidthCap::Unbounded) => None,
        Some(SheetWidthCap::Dp(cap)) if cap.is_finite() && cap > 0.0 => Some(cap),
        _ => Some(BOTTOM_SHEET_MAX_WIDTH_DP),
    };
    let height_cap = sanitize_constraint_edge(options.max_height_dp);
    ResolvedSheetConstraints {
        width_cap,
        width_floor: sanitize_constraint_edge(options.min_width_dp)
            .map(|floor| width_cap.map_or(floor, |cap| floor.min(cap))),
        height_floor: sanitize_constraint_edge(options.min_height_dp)
            .map(|floor| height_cap.map_or(floor, |cap| floor.min(cap))),
        height_cap,
    }
}

/// Builds the safe-area policy for [`spawn_bottom_sheet_surface`].
///
/// `useSafeArea` (default `false`, `material/bottom_sheet.dart:889`):
/// bottom padding only — the percent detent height is owned by the
/// sheet interaction and stays untouched.
const fn bottom_sheet_safe_area_policy(
    use_safe_area: bool,
    bottom_inset_dp: Option<f32>,
) -> Option<Md3SafeAreaPolicy> {
    if !use_safe_area && bottom_inset_dp.is_none() {
        return None;
    }
    let mut policy = Md3SafeAreaPolicy::new().maintain_bottom(use_safe_area);
    if let Some(inset) = bottom_inset_dp {
        policy = policy.bottom_inset_dp(inset);
    }
    Some(policy)
}

/// Spawns a bottom sheet surface.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive bottom-sheet surface spawn: shape/token resolution, sizing + constraint caps, safe-area policy, handle spec, and the surface spec/node assembly in one step"
)]
fn spawn_bottom_sheet_surface<F>(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    state: Md3SheetState,
    drag_handle: bool,
    swipe_to_dismiss: Md3SwipeToDismiss,
    title: Option<String>,
    use_safe_area: bool,
    bottom_inset_dp: Option<f32>,
    options: &SheetSurfaceOptions,
    theme_data: &Md3BottomSheetThemeData,
    content: F,
) -> Entity
where
    F: FnOnce(&mut ChildSpawnerCommands<'_>, Entity),
{
    let shape = options.shape.or(theme_data.shape).unwrap_or_else(|| {
        ShapeSpec::corners([
            BOTTOM_SHEET_TOP_RADIUS_DP,
            BOTTOM_SHEET_TOP_RADIUS_DP,
            0.0,
            0.0,
        ])
    });
    let background_token = if state.mode.is_modal() {
        theme_data
            .modal_background_color
            .or(theme_data.background_color)
    } else {
        theme_data.background_color
    }
    .unwrap_or(SemanticToken::SurfaceContainerLow);
    // Flutter parity: content sizing is auto height; modal sheets carry the
    // 9/16 route cap unless scroll-controlled (or an explicit fraction cap
    // overrides the ratio), and standard sheets are uncapped. The explicit
    // fraction sizing extension applies the same modal cap while keeping
    // its percentage detent height.
    let sizing_fraction = options.sizing.resolved_fraction(state.detent);
    // WP-27-3/F34: full constraint edges (see
    // `resolve_sheet_constraints`); an explicit dp height cap wins
    // over the internal fraction caps.
    let resolved_constraints = resolve_sheet_constraints(options);
    let fraction_cap = options.max_fraction_height.or_else(|| {
        (state.mode.is_modal() && !options.scroll_controlled)
            .then_some(BOTTOM_SHEET_MODAL_MAX_HEIGHT_RATIO)
    });
    let height_cap = resolved_constraints.height_cap.map_or_else(
        || fraction_cap.map(|fraction| Val::Percent(fraction * 100.0)),
        |cap_dp| Some(Val::Px(cap_dp)),
    );
    let (height, spec_height, max_height) = if options.sizing.is_content() {
        (Val::Auto, Md3SizeMode::Fit, height_cap)
    } else {
        (
            Val::Percent(sizing_fraction * 100.0),
            Md3SizeMode::Percent(sizing_fraction * 100.0),
            height_cap,
        )
    };
    let clip_behavior = options
        .clip_behavior
        .unwrap_or(Md3BottomSheetClipBehavior::Visible);

    let safe_area_policy = bottom_sheet_safe_area_policy(use_safe_area, bottom_inset_dp);

    let handle = bottom_sheet_handle_spec(drag_handle, options);

    // WP-29-1/F36: Flutter's `showModalBottomSheet` has no
    // `traversalEdgeBehavior` parameter (`bottom_sheet.dart:1286-1333`);
    // its modal route inherits `Navigator.routeTraversalEdgeBehavior`
    // (`routes.dart:1120-1134`), whose default is `parentScope`
    // (`navigator.dart:1278,1606`). Resolve that route default for modal
    // sheets; a standard sheet is not a route and publishes no policy.
    let traversal_edge_behavior = if state.mode.is_modal() {
        Some(
            options
                .traversal_edge_behavior
                .unwrap_or(bevy_ui_foundation::TraversalEdgeBehavior::ParentScope),
        )
    } else {
        None
    };

    let spec = SheetSurfaceSpec {
        axis: Md3SheetDragAxis::bottom(),
        shape,
        background_token,
        background_color: options.background_color,
        shadow_color: options.shadow_color,
        surface_tint_color: options.surface_tint_color,
        anchor_point: options.anchor_point,
        clip_behavior,
        clip_backdrop_color: options.clip_backdrop_color,
        traversal_edge_behavior,
        layout_spec: Md3LayoutSpec {
            width: Md3SizeMode::Percent(100.0),
            height: spec_height,
            min_width: resolved_constraints.width_floor,
            min_height: resolved_constraints.height_floor,
            max_width: resolved_constraints.width_cap,
            max_height: resolved_constraints.height_cap,
            direction: Md3Direction::Column,
            // Flutter's sheet `Material` carries no padding of its own:
            // the builder content defines the interior (the drag handle
            // stack adds its own 48dp strip, `bottom_sheet.dart:399-411`).
            // The crate's title section pads itself instead (see
            // `spawn_sheet_surface`).
            padding: Md3EdgeInsets::ZERO,
            overflow: clip_behavior.layout_overflow(),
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
            left: Val::ZERO,
            right: Val::ZERO,
            bottom: Val::ZERO,
            width: Val::Percent(100.0),
            // Flutter docks a bottom sheet centred horizontally
            // (`Align(alignment: Alignment.bottomCenter)`): when the width
            // cap leaves free space, auto margins split it evenly instead of
            // pinning the sheet to the leading edge.
            margin: UiRect::horizontal(Val::Auto),
            min_width: resolved_constraints.width_floor.map_or(Val::Auto, Val::Px),
            max_width: resolved_constraints.width_cap.map_or(Val::Auto, Val::Px),
            min_height: resolved_constraints.height_floor.map_or(Val::Auto, Val::Px),
            height,
            max_height: max_height.unwrap_or(Val::Auto),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            border_radius: shape_to_border_radius(shape),
            overflow: clip_behavior.overflow(),
            display: if state.detent.is_hidden() {
                Display::None
            } else {
                Display::Flex
            },
            ..Node::default()
        },
        a11y_label: md3_builtin_label(&theme.locale, Md3BuiltInLabel::BottomSheet).to_owned(),
        sizing_fraction,
        safe_area_policy,
        handle,
        handle_at_end: false,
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

/// Builds the drag-handle spec for [`spawn_bottom_sheet_surface`].
///
/// WP-6 (N-30): a 48 dp full-width button wrapper carries the pill;
/// activating it dismisses via `Md3Dismissed`. The pill size/colour
/// resolve builder > theme > Flutter default (`Size(32, 4)`,
/// `onSurfaceVariant`; WP-26-1/F32).
fn bottom_sheet_handle_spec(
    drag_handle: bool,
    options: &SheetSurfaceOptions,
) -> Option<SheetHandleSpec> {
    let (pill_width_dp, pill_height_dp) = match options.drag_handle_size {
        Some((width_dp, height_dp)) => (
            positive_or(width_dp, BOTTOM_SHEET_DRAG_HANDLE_WIDTH_DP),
            positive_or(height_dp, BOTTOM_SHEET_DRAG_HANDLE_HEIGHT_DP),
        ),
        None => (
            BOTTOM_SHEET_DRAG_HANDLE_WIDTH_DP,
            BOTTOM_SHEET_DRAG_HANDLE_HEIGHT_DP,
        ),
    };
    drag_handle.then(|| SheetHandleSpec {
        wrapper_node: Node {
            width: Val::Percent(100.0),
            height: Val::Px(48.0),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..Node::default()
        },
        pill_width_dp,
        pill_height_dp,
        pill_color: options.drag_handle_color,
        description: "Dismiss bottom sheet",
    })
}
