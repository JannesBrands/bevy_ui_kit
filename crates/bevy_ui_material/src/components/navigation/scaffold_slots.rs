//! Scaffold slot hosts added by WP-9: the end drawer, the persistent
//! bottom sheet, the material banner, and the persistent-footer
//! decoration/alignment attributes.
//!
//! Flutter's `Scaffold` (`material/scaffold.dart:1683-1713`) composes
//! more slots than the original [`super::scaffold::Md3Scaffold`] spawn
//! exposed: an `endDrawer` mirrored against `drawer`, a persistent
//! `bottomSheet`, the messenger `materialBanner`, plus the
//! `persistentFooterAlignment` / `persistentFooterDecoration` pair and
//! the `drawerEdgeDragWidth` override.
//!
//! This module carries the pure geometry for the new slots
//! ([`resolve_scaffold_geometry_with_slots`]), the footer attribute
//! enums, the edge-drag width resolution, the `_BodyBuilder` body
//! media-query surgery the scaffold sync publishes on the body slot
//! (WP-24-3/ADAPT-02), and the host-`Node` spawn helpers the scaffold
//! spawn delegates to, so `scaffold.rs` stays a wiring module.
//!
//! Layout remains plain `bevy_ui` flex/absolute positioning — no second
//! engine.
//!
//! Flutter geometry notes (the values below follow them exactly):
//!
//! * The banner is laid out full-width at `Offset(0, appBarHeight)` and
//!   pushes `contentTop` down by its height unless
//!   `extendBodyBehindMaterialBanner` (`scaffold.dart:1071-1079`,
//!   `:3107-3113` in current Flutter, where the flag is derived from a
//!   non-zero banner elevation). It does **not** change `contentBottom`.
//! * The persistent bottom sheet is anchored on `contentBottom`
//!   (centred horizontally, bottom edge on the content-bottom line), so
//!   it stacks on top of the bottom widgets without moving them
//!   (`scaffold.dart:1143-1153`); a float FAB straddles its top edge
//!   (`floating_action_button_location.dart`, `FabFloatOffsetY`).
//! * The minimum bottom inset is a *replacement*, not a maximum:
//!   `MediaQuery.padding.copyWith(bottom: resize ? viewInsets.bottom : 0)`
//!   (`scaffold.dart:3217-3219`, re-audit F07). The safe-area share
//!   survives separately as `minViewPadding`, whose bottom is zeroed
//!   only while a keyboard inset is actually up
//!   (`scaffold.dart:3223-3225`).

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands, Children};
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::ui::{
    AlignItems, BorderColor, Display, FlexDirection, Node, PositionType, UiRect, Val, ZIndex,
};
use bevy_ui_foundation::layout::{
    MainAxisAlignment, OverflowBarAlignment, OverflowBarNode, SafeAreaNode, TextDirection,
    VerticalDirection,
};
use bevy_ui_foundation::{MAX_MEDIA_QUERY_DEPTH, MediaQueryData, MediaQueryDataComponent};

use super::scaffold::{
    Md3ScaffoldGeometry, SCAFFOLD_FAB_MARGIN_DP, SCAFFOLD_FAB_STANDARD_DIAMETER_DP, sanitise_extent,
};
use super::scaffold_fab::{fab_contained_bottom_inset_dp, fab_docked_bottom_inset_dp};
use crate::foundations::breakpoints::{Md3ViewportContext, SafeAreaInsets};
use crate::foundations::safe_area_sync::Md3SafeAreaPolicy;
use crate::foundations::theme::LayoutDirection;

/// Default width of a closed drawer's edge-drag strip in `dp`.
///
/// Flutter's dismissed `DrawerController` collapses to a detector
/// `_kEdgeDragWidth = 20.0` dp wide (`material/drawer.dart:62`), widened
/// by the alignment-side padding when `Scaffold.drawerEdgeDragWidth` is
/// null (`material/drawer.dart:653-661`, `material/scaffold.dart:1973`).
pub const SCAFFOLD_DRAWER_EDGE_DRAG_WIDTH_DP: f32 = 20.0;

/// Directional alignment of the persistent-footer buttons inside their
/// `OverflowBar` (Flutter's `persistentFooterAlignment`,
/// `material/scaffold.dart:1693,1811`), defaulting to `centerEnd`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ScaffoldFooterAlignment {
    /// Pack the footer buttons at the start edge.
    Start,
    /// Center the footer buttons horizontally.
    Center,
    /// Pack the footer buttons at the end edge (Flutter's default,
    /// `AlignmentDirectional.centerEnd`).
    #[default]
    End,
}

impl Md3ScaffoldFooterAlignment {
    /// Every footer alignment in stable declaration order.
    pub const ALL: [Self; 3] = [Self::Start, Self::Center, Self::End];

    /// Maps the directional alignment onto the foundation overflow-bar
    /// main-axis alignment. The bar flips its flex direction under RTL,
    /// so `Start`/`End` stay directional without an explicit resolve.
    #[must_use]
    pub const fn main_axis_alignment(self) -> MainAxisAlignment {
        match self {
            Self::Start => MainAxisAlignment::Start,
            Self::Center => MainAxisAlignment::Center,
            Self::End => MainAxisAlignment::End,
        }
    }
}

/// Decoration of the persistent-footer container (Flutter's
/// `persistentFooterDecoration`, `material/scaffold.dart:1694,1822`).
///
/// Flutter defaults the decoration to a box with a 1 dp top border
/// (`Divider.createBorderSide`, colour `outlineVariant` at M3,
/// `material/divider.dart:166-174,361-369`). The Bevy footer slot is a
/// permanent host container (populated after spawn through
/// [`super::scaffold::Md3ScaffoldState::footer_entity`]), so drawing
/// that border unconditionally would paint a stray line above the
/// bottom bar even for an empty footer; the default therefore stays
/// undecorated and hosts opt into the Flutter decoration explicitly.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Md3ScaffoldFooterDecoration {
    /// No border and no background (the pre-WP-9 footer look).
    #[default]
    None,
    /// Flutter's default decoration: a 1 dp top border in the theme's
    /// `outlineVariant` colour.
    DefaultBorder,
    /// A 1 dp top border in an explicit colour.
    TopBorder(Color),
}

impl Md3ScaffoldFooterDecoration {
    /// Width of the top border in `dp` (`0.0` when undecorated).
    #[must_use]
    pub const fn top_border_width_dp(self) -> f32 {
        match self {
            Self::None => 0.0,
            Self::DefaultBorder | Self::TopBorder(_) => 1.0,
        }
    }

    /// Resolves the top-border colour: `None` for an undecorated
    /// footer, the explicit colour for [`Self::TopBorder`], and
    /// `default_color` (the theme's `outlineVariant`) for
    /// [`Self::DefaultBorder`].
    #[must_use]
    pub const fn resolve_top_border_color(self, default_color: Color) -> Option<Color> {
        match self {
            Self::None => None,
            Self::DefaultBorder => Some(default_color),
            Self::TopBorder(color) => Some(color),
        }
    }
}

/// Resolves the effective closed-drawer edge-drag width in `dp`.
///
/// Mirrors `DrawerController`'s drag-area computation
/// (`material/drawer.dart:653-661`): an explicit width wins verbatim —
/// including `0.0`, which disables the strip — while the Flutter
/// default (`null`) is [`SCAFFOLD_DRAWER_EDGE_DRAG_WIDTH_DP`] plus the
/// `MediaQuery.padding` on the drawer's alignment side (left for a
/// start drawer under LTR, right under RTL; mirrored for the end
/// drawer). Non-finite or negative explicit widths sanitise to `0.0`,
/// matching the drawer builder's sanitisation.
#[must_use]
pub fn effective_drawer_edge_drag_width_dp(
    explicit_width_dp: Option<f32>,
    viewport: &Md3ViewportContext,
    end_drawer: bool,
    direction: LayoutDirection,
) -> f32 {
    if let Some(width_dp) = explicit_width_dp {
        return sanitise_extent(width_dp);
    }
    let padding = viewport.padding();
    let rtl = direction.is_rtl();
    // Alignment side (`drawer.dart:656-661`): start drawer is left in
    // LTR / right in RTL, end drawer mirrors it, so the left padding
    // counts exactly when `end_drawer == rtl`.
    let alignment_side_padding = if end_drawer == rtl {
        padding.left
    } else {
        padding.right
    };
    SCAFFOLD_DRAWER_EDGE_DRAG_WIDTH_DP + sanitise_extent(alignment_side_padding)
}

/// Resolves scaffold body geometry including the WP-9 slot heights.
///
/// `banner_height_dp` / `bottom_sheet_height_dp` are the measured slot
/// heights (0 while the slot is empty). Extends
/// [`super::scaffold::resolve_scaffold_geometry`] (which delegates here
/// with zero slot heights) with Flutter's slot geometry:
///
/// * `contentTop` grows by the banner height unless
///   `extend_body_behind_material_banner` (`scaffold.dart:1040-1044,
///   1071-1079`).
/// * The bottom sheet anchors on `contentBottom`; it never moves the
///   content bottom, but a float FAB is lifted so its centre straddles
///   the sheet's top edge (`scaffold.dart:1143-1153`,
///   `FabFloatOffsetY` in `floating_action_button_location.dart`).
/// * `min_inset_bottom` replaces the padding bottom with the
///   resize-gated keyboard inset instead of taking a maximum with the
///   safe area (`scaffold.dart:3217-3219`); the safe-area share is
///   carried separately as `min_view_padding_bottom` for interactive
///   elements such as the FAB (`scaffold.dart:3223-3225`).
/// * The body media-query paddings follow `_BodyBuilder`
///   (`scaffold.dart:966-975`): the top grows to app-bar + banner when
///   extending behind the app bar, the bottom grows to the bottom
///   widgets when extending the body.
#[must_use]
#[allow(
    clippy::fn_params_excessive_bools,
    reason = "mirrors Flutter's Scaffold parameter set (extendBody, extendBodyBehindAppBar, extendBodyBehindMaterialBanner, resizeToAvoidBottomInset); the slot-free wrapper resolve_scaffold_geometry keeps the original three-flag signature"
)]
pub fn resolve_scaffold_geometry_with_slots(
    viewport: &Md3ViewportContext,
    bottom_height_dp: f32,
    app_bar_height_dp: f32,
    banner_height_dp: f32,
    bottom_sheet_height_dp: f32,
    extend_body: bool,
    extend_body_behind_app_bar: bool,
    extend_body_behind_material_banner: bool,
    resize_to_avoid_bottom_inset: bool,
) -> Md3ScaffoldGeometry {
    let bottom_height_dp = sanitise_extent(bottom_height_dp);
    let app_bar_height_dp = sanitise_extent(app_bar_height_dp);
    let banner_height_dp = sanitise_extent(banner_height_dp);
    let bottom_sheet_height_dp = sanitise_extent(bottom_sheet_height_dp);
    let padding = viewport.padding();
    let view_padding_bottom_dp = sanitise_extent(viewport.view_padding_basis().bottom);
    let keyboard_dp = sanitise_extent(viewport.view_insets.bottom);
    // `padding.copyWith(bottom: resize ? viewInsets.bottom : 0)`
    // (`scaffold.dart:3217-3219`): a replace, never a max (F07).
    let min_inset_bottom_dp = if resize_to_avoid_bottom_inset {
        keyboard_dp
    } else {
        0.0
    };
    // `viewPadding.copyWith(bottom: resize && viewInsets.bottom != 0 ? 0 : null)`
    // (`scaffold.dart:3223-3225`).
    let min_view_padding_bottom_dp = if resize_to_avoid_bottom_inset && keyboard_dp > 0.0 {
        0.0
    } else {
        view_padding_bottom_dp
    };
    let content_bottom_inset_dp = min_inset_bottom_dp.max(bottom_height_dp);
    let body_bottom_inset_dp = if extend_body && min_inset_bottom_dp <= bottom_height_dp {
        0.0
    } else {
        content_bottom_inset_dp
    };
    let content_top_dp = (if extend_body_behind_app_bar {
        0.0
    } else {
        app_bar_height_dp
    }) + if extend_body_behind_material_banner {
        0.0
    } else {
        banner_height_dp
    };
    // `_BodyBuilder` media-query padding (`scaffold.dart:966-975`).
    let body_top_padding_dp = if extend_body_behind_app_bar {
        sanitise_extent(padding.top).max(app_bar_height_dp + banner_height_dp)
    } else {
        sanitise_extent(padding.top)
    };
    let body_bottom_padding_dp = if extend_body {
        sanitise_extent(padding.bottom).max(bottom_height_dp)
    } else {
        sanitise_extent(padding.bottom)
    };
    // `FabFloatOffsetY`: the safe margin reads `minViewPadding.bottom`
    // against the raised content bottom (`floating_action_button_location.dart:566-568`).
    let fab_safe_margin_dp = (min_view_padding_bottom_dp - content_bottom_inset_dp
        + SCAFFOLD_FAB_MARGIN_DP)
        .max(SCAFFOLD_FAB_MARGIN_DP);
    let mut fab_float_bottom_inset_dp = content_bottom_inset_dp + fab_safe_margin_dp;
    if bottom_sheet_height_dp > 0.0 {
        // The FAB straddles the sheet's top edge: its bottom edge sits
        // half a FAB height below the sheet top. The pure resolver has
        // no measured FAB height, so it uses the standard diameter —
        // the same fallback the top-location sync uses before the
        // wrapper is measured (`scaffold.dart:1121-1124`).
        let sheet_straddle_inset = content_bottom_inset_dp + bottom_sheet_height_dp
            - SCAFFOLD_FAB_STANDARD_DIAMETER_DP / 2.0;
        if sheet_straddle_inset > fab_float_bottom_inset_dp {
            fab_float_bottom_inset_dp = sheet_straddle_inset;
        }
    }
    Md3ScaffoldGeometry {
        content_top_dp,
        content_bottom_inset_dp,
        body_bottom_inset_dp,
        min_inset_bottom_dp,
        min_view_padding_bottom_dp,
        bottom_height_dp,
        fab_float_bottom_inset_dp,
        // WP-10: the docked/contained insets at the standard diameter
        // (the sync recomputes them from the measured wrapper height).
        fab_docked_bottom_inset_dp: fab_docked_bottom_inset_dp(
            content_bottom_inset_dp,
            min_inset_bottom_dp,
            min_view_padding_bottom_dp,
            bottom_sheet_height_dp,
            0.0,
            SCAFFOLD_FAB_STANDARD_DIAMETER_DP,
        ),
        fab_contained_bottom_inset_dp: fab_contained_bottom_inset_dp(
            content_bottom_inset_dp,
            min_view_padding_bottom_dp,
            SCAFFOLD_FAB_STANDARD_DIAMETER_DP,
        ),
        app_bar_height_dp,
        material_banner_height_dp: banner_height_dp,
        bottom_sheet_height_dp,
        bottom_sheet_bottom_inset_dp: content_bottom_inset_dp,
        body_top_padding_dp,
        body_bottom_padding_dp,
    }
}

/// Builds the foundation media query standalone scheduling derives
/// from the Md3 viewport resource (no foundation resource present):
/// the viewport's size/ratio, inset groups, and display features
/// (WP-24-10/ADAPT-03), converted through the same
/// `view_padding_basis` the Md3 `padding()` derivation uses, so the
/// scaffold surgery sees identical values.
fn media_query_from_md3_viewport(viewport: &Md3ViewportContext) -> MediaQueryData {
    MediaQueryData::new(
        Vec2::new(viewport.width_dp, viewport.height_dp),
        viewport.effective_device_pixel_ratio(),
    )
    .with_view_padding(viewport.view_padding_basis())
    .with_view_insets(viewport.view_insets)
    .with_system_gesture_insets(viewport.system_gesture_insets)
    .with_display_features(viewport.display_features.clone())
}

/// Projects a foundation media query back onto an
/// [`Md3ViewportContext`] (WP-25-1/ADAPT-24): the reverse of
/// [`media_query_from_md3_viewport`], with `safe_area` re-derived as
/// the media query's `padding()` so the context is internally
/// coherent (the per-window seed in `media_query_sync` derives it
/// the same way).
///
/// The scaffold sync resolves its geometry (content bottom,
/// `minInsets`/`minViewPadding`, FAB margins) against the context
/// projected from [`scaffold_base_media_query`] — the same nearest
/// host its body surgery starts from — instead of the
/// `Md3ViewportContext` resource, mirroring Flutter reading
/// `MediaQuery.of(context)` once for both
/// (`scaffold.dart:966-982,3217-3225`).
///
/// Without a hosted ancestor the base already derives from that
/// resource, so geometry is unchanged for plain hosts.
pub(super) fn md3_viewport_from_media_query(media: &MediaQueryData) -> Md3ViewportContext {
    let mut context = Md3ViewportContext::new(media.size.x, media.size.y)
        .with_device_pixel_ratio(media.device_pixel_ratio)
        .with_view_padding(media.view_padding)
        .with_view_insets(media.view_insets)
        .with_system_gesture_insets(media.system_gesture_insets)
        .with_display_features(media.display_features.clone());
    context.safe_area = context.padding();
    context
}

/// Applies `_BodyBuilder`'s padding surgery to `base`
/// (`scaffold.dart:966-982`): when the body extends behind the app
/// bar, `padding.top` grows to the app-bar + banner height; when it
/// extends under the bottom widgets, `padding.bottom` grows to
/// their height (each a `max` against the base padding, left/right
/// and every other field kept — Flutter's
/// `copyWith(padding: padding.copyWith(top: top, bottom: bottom))`).
///
/// `padding` is derived in the foundation type
/// (`max(0, viewPadding - viewInsets)`), so `with_padding` raises
/// the basis by the same amount on the grown edges; a
/// `maintainBottomViewPadding` consumer below the body then reads
/// that raised basis instead of Flutter's untouched `viewPadding`
/// (the documented derived-padding adaptation, cf.
/// `MediaQueryData::remove_display_features`).
pub(super) fn scaffold_body_media_query(
    base: MediaQueryData,
    extend_body: bool,
    extend_body_behind_app_bar: bool,
    app_bar_height_dp: f32,
    banner_height_dp: f32,
    bottom_height_dp: f32,
) -> MediaQueryData {
    let padding = base.padding();
    let top = if extend_body_behind_app_bar {
        sanitise_extent(padding.top)
            .max(sanitise_extent(app_bar_height_dp) + sanitise_extent(banner_height_dp))
    } else {
        padding.top
    };
    let bottom = if extend_body {
        sanitise_extent(padding.bottom).max(sanitise_extent(bottom_height_dp))
    } else {
        padding.bottom
    };
    base.with_padding(SafeAreaInsets::new(
        top,
        padding.right,
        bottom,
        padding.left,
    ))
}

/// Resolves the media query the scaffold body surgery starts from:
/// the nearest hosted component at or above the scaffold root,
/// reduced by every enabled `SafeAreaNode` ancestor between the
/// root and that host (Flutter's `MediaQuery.removePadding` chain,
/// `widgets/safe_area.dart:128-135`); without a host, the foundation
/// resource, and without that, the Md3 viewport resource translated
/// by [`media_query_from_md3_viewport`].
pub(super) fn scaffold_base_media_query(
    root_entity: Entity,
    viewport: &Md3ViewportContext,
    media: Option<&MediaQueryData>,
    media_components: &Query<&mut MediaQueryDataComponent>,
    parents: &Query<&ChildOf>,
    safe_area_nodes: &Query<&SafeAreaNode>,
) -> MediaQueryData {
    let mut hosted: Option<MediaQueryData> = None;
    let mut removals: Vec<bevy_ui_foundation::layout::UiRect<bool>> = Vec::new();
    let mut current = Some(root_entity);
    for _ in 0..=MAX_MEDIA_QUERY_DEPTH {
        let Some(node) = current else { break };
        if let Ok(safe_area) = safe_area_nodes.get(node) {
            removals.push(safe_area.edges);
        }
        if let Ok(host) = media_components.get(node) {
            hosted = Some(host.0.clone().sanitized());
            break;
        }
        current = parents.get(node).ok().map(ChildOf::parent);
    }
    let mut base = hosted.unwrap_or_else(|| {
        media.map_or_else(
            || media_query_from_md3_viewport(viewport),
            |media| media.clone().sanitized(),
        )
    });
    // Root-first replay: `removePadding` of each wrapper between
    // the scaffold and its media-query host, outermost first.
    for edges in removals.iter().rev() {
        base = base.remove_padding(*edges);
    }
    base
}

/// Spawns the persistent-footer slot: an `OverflowBarNode` row with
/// Flutter's 8 dp padding/spacing (`scaffold.dart:3134-3146`) inside
/// the requested decoration. Hosts populate it afterwards through
/// [`super::scaffold::Md3ScaffoldState::footer_entity`].
///
/// The slot starts `Display::None`: Flutter only contributes a footer
/// slot when `persistentFooterButtons != null` (`scaffold.dart:3317`),
/// so an as-yet unpopulated permanent host must measure 0 dp — with
/// the 8 dp padding displayed it would reserve 16 dp and lift every
/// `contentBottom`-anchored widget (snackbar, bottom sheet, FAB) by
/// that much. The scaffold sync flips the slot back to `Display::Flex`
/// on the first frame it carries children, and hides it again when
/// emptied.
pub(super) fn spawn_footer_slot(
    slots: &mut ChildSpawnerCommands<'_>,
    text_direction: TextDirection,
    alignment: Md3ScaffoldFooterAlignment,
    decoration: Md3ScaffoldFooterDecoration,
    default_border_color: Color,
    extend_body: bool,
) -> Entity {
    let border_width = decoration.top_border_width_dp();
    let mut footer_slot = slots.spawn((
        OverflowBarNode {
            spacing: 8.0,
            alignment: Some(alignment.main_axis_alignment()),
            overflow_spacing: 8.0,
            overflow_alignment: OverflowBarAlignment::End,
            overflow_direction: VerticalDirection::Down,
            text_direction,
            horizontal: true,
            width_is_runtime_fill: false,
        },
        Node {
            display: Display::None,
            width: Val::Percent(100.0),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            justify_content: alignment.main_axis_alignment().justify_content(),
            column_gap: Val::Px(8.0),
            padding: UiRect::all(Val::Px(8.0)),
            border: UiRect::top(Val::Px(border_width)),
            position_type: if extend_body {
                PositionType::Absolute
            } else {
                PositionType::Relative
            },
            bottom: if extend_body { Val::Px(0.0) } else { Val::Auto },
            left: if extend_body { Val::Px(0.0) } else { Val::Auto },
            right: if extend_body { Val::Px(0.0) } else { Val::Auto },
            ..Node::default()
        },
    ));
    if let Some(color) = decoration.resolve_top_border_color(default_border_color) {
        footer_slot.insert(BorderColor::all(color));
    }
    let footer_entity = footer_slot.id();
    footer_slot.with_children(|_| {});
    footer_entity
}

/// Spawns the material-banner slot host below the app bar.
///
/// The host is an absolute full-width strip; the scaffold sync pins
/// its top to the measured app-bar height (Flutter positions the
/// banner at `Offset(0, appBarHeight)`, `scaffold.dart:1071-1074`) and
/// pads the body slot by the banner height so the body content starts
/// below it exactly like `contentTop` does. The `ZIndex(1)` keeps the
/// banner above the body in the extend-behind cases where the two
/// overlap; drawers hosted in the overlay still paint above it.
pub(super) fn spawn_banner_slot(
    slots: &mut ChildSpawnerCommands<'_>,
    banner: Option<impl FnOnce(&mut ChildSpawnerCommands<'_>)>,
) -> Entity {
    let mut host = slots.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(0.0),
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            width: Val::Percent(100.0),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            ..Node::default()
        },
        ZIndex(1),
    ));
    let host_entity = host.id();
    if let Some(banner) = banner {
        host.with_children(banner);
    }
    host_entity
}

/// Spawns the persistent bottom-sheet host inside the scaffold
/// overlay. The sync anchors its bottom edge on `contentBottom`
/// (Flutter: `contentBottom - bottomSheetSize.height` top offset,
/// centred horizontally, `scaffold.dart:1143-1153`), so the sheet
/// stacks above the bottom bar and the snackbar host but below the
/// drawer hosts that follow it in the overlay.
pub(super) fn spawn_bottom_sheet_host(
    overlay: &mut ChildSpawnerCommands<'_>,
    bottom_sheet: Option<impl FnOnce(&mut ChildSpawnerCommands<'_>)>,
) -> Entity {
    let mut host = overlay.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            bottom: Val::Px(0.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            ..Node::default()
        },
        Pickable::IGNORE,
    ));
    let host_entity = host.id();
    if let Some(bottom_sheet) = bottom_sheet {
        host.with_children(bottom_sheet);
    }
    host_entity
}

/// Spawns the end-drawer host as the topmost overlay container.
///
/// Mirrors the start drawer host (full-size absolute overlay,
/// input-transparent container, `scaffold.dart:1284-1287` lays the end
/// drawer out tight over the whole scaffold at `Offset.zero`): the
/// drawer panel itself decides its physical edge from its placement
/// and the theme direction, the host only spans the scaffold.
pub(super) fn spawn_end_drawer_host(
    overlay: &mut ChildSpawnerCommands<'_>,
    end_drawer: Option<impl FnOnce(&mut ChildSpawnerCommands<'_>)>,
) -> Entity {
    let mut host = overlay.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            top: Val::Px(0.0),
            bottom: Val::Px(0.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            ..Node::default()
        },
        Pickable::IGNORE,
    ));
    let host_entity = host.id();
    if let Some(end_drawer) = end_drawer {
        host.with_children(end_drawer);
    }
    host_entity
}

/// Collects the entities below `roots` (depth-capped like the scaffold
/// height measurement) whose [`Md3SafeAreaPolicy`] widens an extent —
/// the closed-drawer edge-drag strips. The scaffold sync retunes
/// their captured base widths from `drawerEdgeDragWidth`.
pub(super) fn collect_edge_strip_entities(
    roots: [Entity; 2],
    children: &Query<&Children>,
    policies: &Query<&Md3SafeAreaPolicy>,
) -> Vec<Entity> {
    let mut strips = Vec::new();
    let mut stack: Vec<(Entity, u32)> = roots.iter().map(|entity| (*entity, 0)).collect();
    while let Some((entity, depth)) = stack.pop() {
        if entity != roots[0]
            && entity != roots[1]
            && policies.get(entity).is_ok_and(|policy| policy.extend_width)
        {
            strips.push(entity);
        }
        if depth < 4
            && let Ok(kids) = children.get(entity)
        {
            stack.extend(kids.iter().map(|child| (*child, depth + 1)));
        }
    }
    strips
}

#[cfg(test)]
mod tests {
    use super::{
        Md3ScaffoldFooterAlignment, Md3ScaffoldFooterDecoration,
        SCAFFOLD_DRAWER_EDGE_DRAG_WIDTH_DP, effective_drawer_edge_drag_width_dp,
        resolve_scaffold_geometry_with_slots,
    };
    use crate::foundations::breakpoints::{Md3ViewportContext, SafeAreaInsets};
    use crate::foundations::theme::LayoutDirection;
    use bevy::color::Color;
    use bevy_ui_foundation::layout::MainAxisAlignment;

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-6,
            "expected {expected}, got {actual}"
        );
    }

    const fn viewport_with_padding(
        top: f32,
        right: f32,
        bottom: f32,
        left: f32,
    ) -> Md3ViewportContext {
        Md3ViewportContext::new(400.0, 800.0)
            .with_safe_area(SafeAreaInsets::new(top, right, bottom, left))
    }

    #[test]
    fn edge_drag_width_defaults_to_twenty_plus_alignment_side_padding() {
        // `dragAreaWidth = edgeDragWidth ?? _kEdgeDragWidth + padding`
        // on the alignment side (`drawer.dart:62,653-661`).
        let viewport = viewport_with_padding(0.0, 3.0, 0.0, 12.0);
        assert_close(
            effective_drawer_edge_drag_width_dp(None, &viewport, false, LayoutDirection::Ltr),
            SCAFFOLD_DRAWER_EDGE_DRAG_WIDTH_DP + 12.0,
        );
        // Start drawer under RTL docks right: the right padding counts.
        assert_close(
            effective_drawer_edge_drag_width_dp(None, &viewport, false, LayoutDirection::Rtl),
            SCAFFOLD_DRAWER_EDGE_DRAG_WIDTH_DP + 3.0,
        );
        // End drawer mirrors both sides.
        assert_close(
            effective_drawer_edge_drag_width_dp(None, &viewport, true, LayoutDirection::Ltr),
            SCAFFOLD_DRAWER_EDGE_DRAG_WIDTH_DP + 3.0,
        );
        assert_close(
            effective_drawer_edge_drag_width_dp(None, &viewport, true, LayoutDirection::Rtl),
            SCAFFOLD_DRAWER_EDGE_DRAG_WIDTH_DP + 12.0,
        );
    }

    #[test]
    fn explicit_edge_drag_width_wins_verbatim_and_zero_disables() {
        let viewport = viewport_with_padding(0.0, 3.0, 0.0, 12.0);
        // An explicit width does not gain the padding (`drawer.dart:653-661`).
        assert_eq!(
            effective_drawer_edge_drag_width_dp(Some(32.0), &viewport, false, LayoutDirection::Ltr),
            32.0
        );
        assert_eq!(
            effective_drawer_edge_drag_width_dp(Some(0.0), &viewport, true, LayoutDirection::Rtl),
            0.0
        );
        // Invalid explicit widths sanitise to the disabled strip.
        assert_eq!(
            effective_drawer_edge_drag_width_dp(Some(-4.0), &viewport, false, LayoutDirection::Ltr),
            0.0
        );
        assert_eq!(
            effective_drawer_edge_drag_width_dp(
                Some(f32::NAN),
                &viewport,
                false,
                LayoutDirection::Ltr
            ),
            0.0
        );
    }

    #[test]
    fn min_inset_replaces_padding_bottom_and_min_view_padding_is_separate() {
        // Safe area 24 dp, no keyboard: Flutter's `copyWith` replace
        // zeroes minInsets.bottom while minViewPadding keeps the
        // view-padding bottom (`scaffold.dart:3217-3225`, F07).
        let viewport = viewport_with_padding(0.0, 0.0, 24.0, 0.0);
        let geometry = resolve_scaffold_geometry_with_slots(
            &viewport, 0.0, 64.0, 0.0, 0.0, false, false, false, true,
        );
        assert_eq!(geometry.min_inset_bottom_dp, 0.0);
        assert_eq!(geometry.min_view_padding_bottom_dp, 24.0);
        assert_eq!(geometry.content_bottom_inset_dp, 0.0);

        // Keyboard up (300 dp): minInsets.bottom is the keyboard, and
        // minViewPadding.bottom collapses to zero.
        let viewport = viewport_with_padding(0.0, 0.0, 24.0, 0.0)
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0));
        let geometry = resolve_scaffold_geometry_with_slots(
            &viewport, 80.0, 64.0, 0.0, 0.0, false, false, false, true,
        );
        assert_eq!(geometry.min_inset_bottom_dp, 300.0);
        assert_eq!(geometry.min_view_padding_bottom_dp, 0.0);
        assert_eq!(geometry.content_bottom_inset_dp, 300.0);

        // Resize off: the keyboard share is zeroed, minViewPadding
        // keeps the full view-padding bottom.
        let geometry = resolve_scaffold_geometry_with_slots(
            &viewport, 80.0, 64.0, 0.0, 0.0, false, false, false, false,
        );
        assert_eq!(geometry.min_inset_bottom_dp, 0.0);
        assert_eq!(geometry.min_view_padding_bottom_dp, 24.0);
        assert_eq!(geometry.content_bottom_inset_dp, 80.0);
    }

    #[test]
    fn banner_pushes_content_top_and_sheet_anchors_on_content_bottom() {
        let viewport = viewport_with_padding(0.0, 0.0, 0.0, 0.0);
        // Banner 52 dp under a 64 dp app bar: contentTop = 116 dp
        // (`scaffold.dart:1071-1079`).
        let geometry = resolve_scaffold_geometry_with_slots(
            &viewport, 80.0, 64.0, 52.0, 48.0, false, false, false, true,
        );
        assert_eq!(geometry.content_top_dp, 116.0);
        assert_eq!(geometry.material_banner_height_dp, 52.0);
        assert_eq!(geometry.bottom_sheet_height_dp, 48.0);
        // The sheet stacks on contentBottom; it does not move it
        // (`scaffold.dart:1085-1088,1143-1153`).
        assert_eq!(geometry.content_bottom_inset_dp, 80.0);
        assert_eq!(geometry.bottom_sheet_bottom_inset_dp, 80.0);
        // Float FAB straddles the sheet top: 80 + 48 - 56/2 = 100 dp
        // from the bottom, above the plain 80 + 16 float.
        assert_eq!(geometry.fab_float_bottom_inset_dp, 100.0);

        // Extending behind the banner (Flutter: banner elevation != 0)
        // removes the banner from contentTop again.
        let geometry = resolve_scaffold_geometry_with_slots(
            &viewport, 80.0, 64.0, 52.0, 0.0, false, false, true, true,
        );
        assert_eq!(geometry.content_top_dp, 64.0);
        assert_eq!(geometry.fab_float_bottom_inset_dp, 96.0);

        // Extending behind the app bar zeroes only the app-bar share.
        let geometry = resolve_scaffold_geometry_with_slots(
            &viewport, 80.0, 64.0, 52.0, 0.0, false, true, false, true,
        );
        assert_eq!(geometry.content_top_dp, 52.0);
    }

    #[test]
    fn body_media_query_paddings_follow_the_extend_flags() {
        // `_BodyBuilder`: bottom = max(padding.bottom, bottomWidgets)
        // when extendBody; top = max(padding.top, appBar + banner)
        // when extendBodyBehindAppBar (`scaffold.dart:966-975`).
        let viewport = viewport_with_padding(10.0, 0.0, 24.0, 0.0);
        let geometry = resolve_scaffold_geometry_with_slots(
            &viewport, 80.0, 64.0, 52.0, 0.0, true, true, false, true,
        );
        assert_eq!(geometry.body_top_padding_dp, 116.0);
        assert_eq!(geometry.body_bottom_padding_dp, 80.0);

        let geometry = resolve_scaffold_geometry_with_slots(
            &viewport, 80.0, 64.0, 52.0, 0.0, false, false, false, true,
        );
        assert_eq!(geometry.body_top_padding_dp, 10.0);
        assert_eq!(geometry.body_bottom_padding_dp, 24.0);
    }

    #[test]
    fn media_query_projection_preserves_the_geometry_insets() {
        // WP-25-1/ADAPT-24: the context projected from the nearest
        // media query must carry the same padding/basis pair the
        // geometry resolver reads from the resource context —
        // keyboard up: padding bottom 0 over a 34 dp basis.
        use super::md3_viewport_from_media_query;
        use bevy::math::Vec2;
        use bevy_ui_foundation::MediaQueryData;

        let media = MediaQueryData::new(Vec2::new(400.0, 800.0), 2.0)
            .with_view_padding(SafeAreaInsets::new(10.0, 4.0, 34.0, 12.0))
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0));
        let context = md3_viewport_from_media_query(&media);
        assert_eq!(
            (
                context.width_dp,
                context.height_dp,
                context.device_pixel_ratio
            ),
            (400.0, 800.0, 2.0)
        );
        assert_eq!(context.padding(), media.padding());
        assert_eq!(context.padding(), SafeAreaInsets::new(10.0, 4.0, 0.0, 12.0));
        assert_eq!(context.view_padding_basis(), media.view_padding);
        assert_eq!(context.safe_area, context.padding());
        let geometry = resolve_scaffold_geometry_with_slots(
            &context, 80.0, 64.0, 0.0, 0.0, false, false, false, true,
        );
        assert_eq!(geometry.min_view_padding_bottom_dp, 0.0);
        assert_eq!(geometry.content_bottom_inset_dp, 300.0);

        // No keyboard: the projected padding bottom is the full
        // basis, and the geometry keeps it as minViewPadding.
        let media = MediaQueryData::new(Vec2::new(400.0, 800.0), 1.0)
            .with_view_padding(SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0));
        let context = md3_viewport_from_media_query(&media);
        assert_eq!(context.padding().bottom, 34.0);
        let geometry = resolve_scaffold_geometry_with_slots(
            &context, 0.0, 64.0, 0.0, 0.0, false, false, false, true,
        );
        assert_eq!(geometry.min_view_padding_bottom_dp, 34.0);
    }

    #[test]
    fn footer_alignment_and_decoration_resolve() {
        // Flutter defaults: `persistentFooterAlignment =
        // AlignmentDirectional.centerEnd` (`scaffold.dart:1693`) and a
        // 1 dp `outlineVariant` top border (`divider.dart:166-174`).
        assert_eq!(
            Md3ScaffoldFooterAlignment::default().main_axis_alignment(),
            MainAxisAlignment::End
        );
        assert_eq!(
            Md3ScaffoldFooterAlignment::Start.main_axis_alignment(),
            MainAxisAlignment::Start
        );
        assert_eq!(
            Md3ScaffoldFooterAlignment::Center.main_axis_alignment(),
            MainAxisAlignment::Center
        );

        let fallback = Color::srgb(0.5, 0.5, 0.5);
        let explicit = Color::srgb(1.0, 0.0, 0.0);
        assert_eq!(Md3ScaffoldFooterDecoration::None.top_border_width_dp(), 0.0);
        assert_eq!(
            Md3ScaffoldFooterDecoration::None.resolve_top_border_color(fallback),
            None
        );
        assert_eq!(
            Md3ScaffoldFooterDecoration::DefaultBorder.resolve_top_border_color(fallback),
            Some(fallback)
        );
        assert_eq!(
            Md3ScaffoldFooterDecoration::TopBorder(explicit).resolve_top_border_color(fallback),
            Some(explicit)
        );
        assert_eq!(
            Md3ScaffoldFooterDecoration::TopBorder(explicit).top_border_width_dp(),
            1.0
        );
    }
}
