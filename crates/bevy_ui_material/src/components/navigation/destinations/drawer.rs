//! Modal and standard navigation drawer builders. The drawer headers
//! live in the sibling `drawer_header` submodule.

use super::animation::{
    Md3NavigationDrawerTransition, drawer_reveal_transform, drawer_reveal_width_dp,
    sanitize_drawer_width_dp,
};
use super::model::{
    Md3DrawerEntry, Md3NavigationDestination, Md3NavigationDrawerBarrier,
    Md3NavigationDrawerMarker, Md3NavigationDrawerRevealMode, Md3NavigationDrawerVariant,
    Md3NavigationState, NAVIGATION_DRAWER_TILE_PADDING_DP, NAVIGATION_DRAWER_WIDTH_DP,
};
use super::spawn::{
    Md3DestinationLayout, Md3DestinationOptions, clamp_index, install_modal_trap,
    spawn_destination_item, spawn_drawer_edge_strip, spawn_scrim,
};
use super::visuals::{on_drawer_pointer_drag, on_drawer_pointer_drag_end};
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::interaction::Md3InteractionState;
use crate::core::layout::Md3ScrollViewport;
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes_more::Md3NavigationDrawerThemeData;
use crate::foundations::component_themes_rest::Md3DrawerThemeData;
use crate::foundations::elevation::{
    ElevationLevel, ThemeElevation, ThemeShadowColor, apply_surface_tint,
};
use crate::foundations::safe_area_sync::sanitize_safe_area_inset;
use crate::foundations::state_property::resolve_state_property;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use bevy::color::Color;
use bevy::ecs::bundle::Bundle;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::system::EntityCommands;
use bevy::picking::Pickable;
use bevy::ui::{
    BackgroundColor, BorderRadius, Display, FlexDirection, Node, Overflow, RelativeCursorPosition,
    ScrollPosition, UiRect, Val, ZIndex,
};
use bevy_ui_foundation::numeric::fraction_or;
use bevy_ui_foundation::{DragStartBehavior, ScrollAxis, ScrollViewState};

/// Fluent builder for a Material Design 3 navigation drawer.
///
/// Standard drawers stay inside the layout. Modal drawers are paired with a
/// scrim that emits `Md3Dismissed` with `DismissReason::OutsideClick` and
/// hides the drawer when activated.
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity builder; flags mirror independent Flutter options plus explicitness tracking (WP-24-5)"
)]
pub struct Md3NavigationDrawer<A: Bundle = ()> {
    destinations: Vec<Md3NavigationDestination>,
    selected_index: usize,
    variant: Md3NavigationDrawerVariant,
    open: bool,
    header: Option<Entity>,
    child: Option<Entity>,
    footer: Option<Entity>,
    elevation: ElevationLevel,
    elevation_explicit: bool,
    barrier_dismissible: bool,
    enable_open_drag_gesture: bool,
    indicator: SemanticToken,
    // WP-31/NAV-01: the themed `indicatorColor` resolves under an
    // explicit `indicator(...)` setter, so track it like background.
    indicator_explicit: bool,
    background: SemanticToken,
    background_explicit: bool,
    theme_data: Option<Md3NavigationDrawerThemeData>,
    drawer_theme: Option<Md3DrawerThemeData>,
    width_explicit: bool,
    start_inset_dp: Option<f32>,
    entries: Vec<Md3DrawerEntry>,
    tile_padding_dp: f32,
    placement: super::model::Md3NavigationDrawerPlacement,
    scrim_alpha: f32,
    scrim_color: Option<Color>,
    edge_drag_width_dp: f32,
    width_dp: f32,
    drag_start_behavior: DragStartBehavior,
    reveal_mode: Md3NavigationDrawerRevealMode,
    action: A,
}

impl Md3NavigationDrawer<()> {
    /// Creates an open standard drawer for `destinations`.
    #[must_use]
    pub const fn new(destinations: Vec<Md3NavigationDestination>) -> Self {
        Self {
            destinations,
            selected_index: 0,
            variant: Md3NavigationDrawerVariant::Standard,
            open: true,
            header: None,
            child: None,
            footer: None,
            // WP-3 (N-08): Flutter's M3 `Drawer` rests tonal-only
            // (`surfaceContainerLow`, `shadowColor` transparent,
            // `drawer.dart:789-795`), so the default is Level0; an
            // explicit `.elevation(Level1)` opts into a real shadow.
            elevation: ElevationLevel::Level0,
            elevation_explicit: false,
            barrier_dismissible: true,
            enable_open_drag_gesture: true,
            indicator: SemanticToken::SecondaryContainer,
            indicator_explicit: false,
            background: SemanticToken::SurfaceContainerLow,
            background_explicit: false,
            theme_data: None,
            drawer_theme: None,
            width_explicit: false,
            start_inset_dp: None,
            entries: Vec::new(),
            tile_padding_dp: NAVIGATION_DRAWER_TILE_PADDING_DP,
            placement: super::model::Md3NavigationDrawerPlacement::Start,
            scrim_alpha: super::model::NAVIGATION_DRAWER_SCRIM_OPACITY,
            scrim_color: None,
            edge_drag_width_dp: super::model::NAVIGATION_DRAWER_EDGE_DRAG_WIDTH_DP,
            width_dp: NAVIGATION_DRAWER_WIDTH_DP,
            drag_start_behavior: DragStartBehavior::Start,
            reveal_mode: Md3NavigationDrawerRevealMode::Translation,
            action: (),
        }
    }
}

impl<A: Bundle> Md3NavigationDrawer<A> {
    /// Selects the initially active destination.
    #[must_use]
    pub const fn selected_index(mut self, index: usize) -> Self {
        self.selected_index = index;
        self
    }

    /// Selects the standard or modal drawer variant.
    #[must_use]
    pub const fn variant(mut self, variant: Md3NavigationDrawerVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Opens or closes the drawer.
    #[must_use]
    pub const fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Places `header` above the destinations.
    ///
    /// Flutter's `NavigationDrawer.header` is built before the destination
    /// list and is not part of the selection order; `Md3NavigationDrawerHeader`
    /// produces a matching header entity.
    #[must_use]
    pub const fn header(mut self, header: Entity) -> Self {
        self.header = Some(header);
        self
    }

    /// Adds an arbitrary content entity below the header and above the
    /// destinations.
    ///
    /// Flutter's `Drawer.child` hosts arbitrary widgets; destination-based
    /// drawers can use this slot for extra content without leaving the
    /// selection list.
    #[must_use]
    pub const fn child(mut self, child: Entity) -> Self {
        self.child = Some(child);
        self
    }

    /// Appends an arbitrary footer entity after the destinations.
    #[must_use]
    pub const fn footer(mut self, footer: Entity) -> Self {
        self.footer = Some(footer);
        self
    }

    /// Overrides the drawer surface elevation (`Drawer.elevation`).
    #[must_use]
    pub const fn elevation(mut self, elevation: ElevationLevel) -> Self {
        self.elevation = elevation;
        self.elevation_explicit = true;
        self
    }

    /// Enables or disables dismissal by activating the modal scrim
    /// (`DrawerController.drawerBarrierDismissible`).
    #[must_use]
    pub const fn barrier_dismissible(mut self, dismissible: bool) -> Self {
        self.barrier_dismissible = dismissible;
        self
    }

    /// Enables or disables opening the drawer by dragging from the closed
    /// drawer's edge strip (`DrawerController.enableOpenDragGesture`,
    /// default `true`).
    #[must_use]
    pub const fn enable_open_drag_gesture(mut self, enabled: bool) -> Self {
        self.enable_open_drag_gesture = enabled;
        self
    }

    /// Overrides the active-indicator fill (`NavigationDrawer.indicatorColor`).
    #[must_use]
    pub const fn indicator(mut self, token: SemanticToken) -> Self {
        self.indicator = token;
        self.indicator_explicit = true;
        self
    }

    /// Overrides the drawer container role
    /// (`NavigationDrawer.backgroundColor`).
    #[must_use]
    pub const fn background(mut self, token: SemanticToken) -> Self {
        self.background = token;
        self.background_explicit = true;
        self
    }

    /// Sets the navigation-drawer component-theme overrides.
    ///
    /// The values (`NavigationDrawerThemeData`, WP-24-5) are resolved
    /// under the widget `background`/`elevation`/`scrim_color`
    /// parameters and over `Md3Theme::navigation_drawer_theme`.
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3NavigationDrawerThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets the legacy drawer-theme overrides.
    ///
    /// `DrawerThemeData` (WP-26-11/MAT-01) is resolved below the
    /// navigation-drawer theme and under the explicit widget
    /// parameters (including [`Self::width_dp`]).
    #[must_use]
    pub const fn drawer_theme_data(mut self, theme_data: Md3DrawerThemeData) -> Self {
        self.drawer_theme = Some(theme_data);
        self
    }

    /// Pins a hard start-edge inset in `dp` for the closed drawer's
    /// edge-drag strip instead of reading the viewport.
    ///
    /// Flutter widens the strip by the start-side padding
    /// (`material/drawer.dart:653-661`: `_kEdgeDragWidth +
    /// MediaQuery.padding` on the start side); the value wins over
    /// the viewport's start-side inset and also applies when no
    /// viewport context exists.
    ///
    /// Negative or non-finite values sanitise to `0.0`.
    #[must_use]
    pub const fn start_inset_dp(mut self, inset_dp: f32) -> Self {
        self.start_inset_dp = Some(sanitize_safe_area_inset(inset_dp));
        self
    }

    /// Replaces the destination list with a scrollable entry list.
    ///
    /// Entries (WP-8, N-25) are destinations, dividers, and custom
    /// entities in order. When set (non-empty), the constructor
    /// destinations are ignored and selection indexes count
    /// destination entries only.
    #[must_use]
    pub fn entries(mut self, entries: Vec<Md3DrawerEntry>) -> Self {
        self.entries = entries;
        self
    }

    /// Sets the horizontal tile padding in dp (`tilePadding`, default
    /// 12; WP-8 N-25). Non-finite or negative values fall back to 0.
    #[must_use]
    pub const fn tile_padding_dp(mut self, padding_dp: f32) -> Self {
        self.tile_padding_dp = if padding_dp.is_finite() && padding_dp >= 0.0 {
            padding_dp
        } else {
            0.0
        };
        self
    }

    /// Docks the drawer to the start or end edge (WP-10, F-09). The
    /// panel slides in from that edge (mirrored in RTL for `Start`);
    /// the rounded corners and edge strip follow the placement.
    ///
    /// Desktop note (WP-10, N-24; md-nav WP-15, NAV-13; md-nav WP-21-1,
    /// NAV-01): by default the panel grows from the docked edge through
    /// its allocated width (`WidthFactor`); the `Translation` slide and
    /// the `Squeeze` scale remain opt-in via `reveal_mode`.
    ///
    /// The edge-drag gesture is not auto-disabled per platform —
    /// desktop hosts pass `enable_open_drag_gesture(false)` to opt out.
    #[must_use]
    pub const fn placement(
        mut self,
        placement: super::model::Md3NavigationDrawerPlacement,
    ) -> Self {
        self.placement = placement;
        self
    }

    /// Sets the modal scrim alpha (nominal, re-solved against the
    /// scheme surface at paint time).
    ///
    /// The default is 0.32, Flutter's M3 scrim nominal
    /// (`drawer.dart:751-756`). Non-finite values fall back to that
    /// default.
    #[must_use]
    pub const fn scrim_alpha(mut self, alpha: f32) -> Self {
        self.scrim_alpha = fraction_or(alpha, super::model::NAVIGATION_DRAWER_SCRIM_OPACITY);
        self
    }

    /// Sets the modal scrim colour (default black).
    #[must_use]
    pub const fn scrim_color(mut self, color: Color) -> Self {
        self.scrim_color = Some(color);
        self
    }

    /// Sets the closed drawer's edge-drag strip width in dp (default
    /// 20); `0.0` disables the strip entirely (WP-10, N-24).
    #[must_use]
    pub const fn edge_drag_width_dp(mut self, width_dp: f32) -> Self {
        self.edge_drag_width_dp = if width_dp.is_finite() && width_dp >= 0.0 {
            width_dp
        } else {
            0.0
        };
        self
    }

    /// Sets the drawer width in dp (`Drawer.width`, default 304;
    /// md-nav WP-3, NAV-F6).
    ///
    /// Flutter's `Drawer` takes `BoxConstraints.expand(width: width ??
    /// _kWidth)` with `_kWidth = 304.0` (`material/drawer.dart:61,276`).
    /// The value lands on the root `Node`'s `width`/`max_width` (scaled
    /// by the reveal progress in the default `WidthFactor` mode, md-nav
    /// WP-21-1, NAV-01) and also drives the slide translation, the
    /// drag-progress conversion, and the fling threshold (all
    /// width-relative in Flutter).
    ///
    /// Non-finite or non-positive values fall back to 304 dp.
    #[must_use]
    pub const fn width_dp(mut self, width_dp: f32) -> Self {
        self.width_dp = sanitize_drawer_width_dp(width_dp);
        self.width_explicit = true;
        self
    }

    /// Sets where opening/closing drags begin
    /// (`DrawerController.dragStartBehavior`, default `Start`;
    /// md-nav WP-3, NAV-F6).
    ///
    /// Simplified mapping (UMSETZEN-VEREINFACHT): Bevy has no
    /// arena-win callback separate from its `PointerDrag` events.
    ///
    /// [`DragStartBehavior::Down`] replays the first event's total
    /// travel from the down position (Flutter's `down`,
    /// `material/drawer.dart:366-369`). The default
    /// [`DragStartBehavior::Start`] debits the pre-acceptance travel
    /// and applies only each event's incremental delta (`start`,
    /// `drawer.dart:366-368`).
    ///
    /// Both the panel drag and the edge-strip drag follow the setting.
    #[must_use]
    pub const fn drag_start_behavior(mut self, behavior: DragStartBehavior) -> Self {
        self.drag_start_behavior = behavior;
        self
    }

    /// Sets how the panel reveals while it settles or is dragged
    /// (md-nav WP-15, NAV-13; md-nav WP-21-1, NAV-01).
    ///
    /// Flutter fits the panel into its slot with a nested
    /// `Align(widthFactor: _controller.value)` whose inner alignment
    /// anchors the far edge (`material/drawer.dart:779-790`): the
    /// allocated width grows from the docked edge while the full-size
    /// content shifts toward that edge, so the revealed edge is flush
    /// and the content keeps its size.
    ///
    /// [`Md3NavigationDrawerRevealMode::Translation`] is the default. It
    /// paints exactly that geometry: the panel translates by the
    /// remaining width at constant layout width.
    ///
    /// The docked edge is anchored by the host layout (the flex
    /// start/end or absolute placement the host gives the panel — the
    /// Bevy analogue of Flutter's outer `Align` at the docked edge,
    /// `drawer.dart:642-645`).
    ///
    /// [`Md3NavigationDrawerRevealMode::WidthFactor`] mirrors only the
    /// allocation on the panel `Node`: the surface sync writes
    /// `progress × width` into `width`/`max_width`, Taffy re-lays the
    /// content out in the factored width, and the transform stays at
    /// identity (the content compresses instead of sliding).
    ///
    /// [`Md3NavigationDrawerRevealMode::Squeeze`] paints
    /// `UiTransform.scale.x = progress` at constant layout width,
    /// anchored at the docked edge, so at half progress the panel
    /// occupies half its width with no slide translation (left-docked;
    /// right-docked panels shift by the remaining width to keep the
    /// outer edge anchored). The content paints squeezed instead of
    /// re-laying out, which is why it is not the default.
    ///
    /// The settle, the fling thresholds, and the edge-drag geometry are
    /// mode-agnostic: both drags keep mapping finger travel to progress
    /// over the configured width.
    ///
    /// Desktop note: Flutter only offers the edge-drag strip on
    /// non-desktop platforms (`drawer.dart:663-664`) and skips the
    /// panel drag on desktop (`drawer.dart:736-749`); Bevy has no
    /// platform auto-gate here, so desktop hosts pass
    /// `enable_open_drag_gesture(false)` to opt out of the strip.
    #[must_use]
    pub const fn reveal_mode(mut self, mode: Md3NavigationDrawerRevealMode) -> Self {
        self.reveal_mode = mode;
        self
    }

    /// Replaces the action bundle attached to the drawer root.
    #[must_use]
    pub fn action<B: Bundle>(self, action: B) -> Md3NavigationDrawer<B> {
        let Self {
            destinations,
            selected_index,
            variant,
            open,
            header,
            child,
            footer,
            elevation,
            barrier_dismissible,
            enable_open_drag_gesture,
            indicator,
            background,
            start_inset_dp,
            entries,
            tile_padding_dp,
            placement,
            scrim_alpha,
            scrim_color,
            edge_drag_width_dp,
            width_dp,
            drag_start_behavior,
            reveal_mode,
            elevation_explicit,
            background_explicit,
            indicator_explicit,
            theme_data,
            drawer_theme,
            width_explicit,
            ..
        } = self;
        Md3NavigationDrawer {
            destinations,
            selected_index,
            variant,
            open,
            header,
            child,
            footer,
            elevation,
            elevation_explicit,
            barrier_dismissible,
            enable_open_drag_gesture,
            indicator,
            indicator_explicit,
            background,
            background_explicit,
            theme_data,
            drawer_theme,
            width_explicit,
            start_inset_dp,
            entries,
            tile_padding_dp,
            placement,
            scrim_alpha,
            scrim_color,
            edge_drag_width_dp,
            width_dp,
            drag_start_behavior,
            reveal_mode,
            action,
        }
    }

    /// Spawns the navigation drawer as a child of `parent`.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the drawer subtree, entries wrapper, and modal scrim"
    )]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let Self {
            destinations,
            selected_index,
            variant,
            open,
            header,
            child,
            footer,
            elevation,
            barrier_dismissible,
            enable_open_drag_gesture,
            indicator,
            background,
            start_inset_dp,
            entries,
            tile_padding_dp,
            placement,
            scrim_alpha,
            scrim_color,
            edge_drag_width_dp,
            width_dp,
            drag_start_behavior,
            reveal_mode,
            elevation_explicit,
            background_explicit,
            indicator_explicit,
            theme_data,
            drawer_theme,
            width_explicit,
            action,
        } = self;
        let scheme = theme.color_scheme();
        // WP-24-5 + WP-26-11/MAT-01: effective theme = builder clone
        // filled from `Md3Theme.navigation_drawer_theme`, then the
        // legacy `DrawerThemeData` (builder clone over
        // `Md3Theme.drawer_theme`) fills the remaining slots, all
        // under the explicit widget parameters (tracked per field
        // above).
        let drawer_theme = drawer_theme
            .unwrap_or_default()
            .filled_from_opt(theme.drawer_theme.as_ref());
        let theme_data = theme_data
            .unwrap_or_default()
            .filled_from_opt(theme.navigation_drawer_theme.as_ref());
        let background = if background_explicit {
            background
        } else {
            theme_data
                .background_color
                .or(drawer_theme.background_color)
                .unwrap_or(background)
        };
        let elevation = if elevation_explicit {
            elevation
        } else {
            theme_data
                .elevation
                .or(drawer_theme.elevation)
                .unwrap_or(elevation)
        };
        // WP-31/NAV-01: themed indicator fill under the explicit
        // widget setter; shadow/tint resolve over the legacy drawer
        // theme slots the same way background/elevation do.
        let indicator = if indicator_explicit {
            indicator
        } else {
            theme_data.indicator_color.unwrap_or(indicator)
        };
        let selected_icon_color = resolve_state_property(
            None,
            theme_data.icon_theme_color.as_ref(),
            Md3InteractionState {
                selected: true,
                ..Md3InteractionState::new()
            },
        )
        .copied();
        let unselected_icon_color = resolve_state_property(
            None,
            theme_data.icon_theme_color.as_ref(),
            Md3InteractionState::new(),
        )
        .copied();
        let shadow_color = theme_data.shadow_color.or(drawer_theme.shadow_color);
        let surface_tint_color = theme_data
            .surface_tint_color
            .or(drawer_theme.surface_tint_color);
        // Continuous drawer elevation binds only when no
        // explicit/level source above it claimed the slot; the
        // navigation-drawer theme's continuous dp outranks the legacy
        // `DrawerThemeData.elevation` double (WP-31/NAV-01).
        let elevation_binding = if !elevation_explicit
            && theme_data.elevation.is_none()
            && drawer_theme.elevation.is_none()
            && let Some(dp) = theme_data
                .elevation_dp
                .filter(|dp| dp.is_finite() && *dp >= 0.0)
                .or(drawer_theme.elevation_dp)
        {
            ThemeElevation::at_dp(dp)
        } else {
            ThemeElevation::new(elevation)
        };
        let scrim_color = scrim_color
            .or(theme_data.scrim_color)
            .or(drawer_theme.scrim_color);
        let width_dp = if width_explicit {
            width_dp
        } else {
            drawer_theme
                .width_dp
                .map_or(width_dp, sanitize_drawer_width_dp)
        };
        // WP-8: with entries set, selection indexes destination entries.
        let destination_count = if entries.is_empty() {
            destinations.len()
        } else {
            entries
                .iter()
                .filter(|entry| matches!(entry, Md3DrawerEntry::Destination(_)))
                .count()
        };
        let selected_index = clamp_index(selected_index, destination_count);
        let state = Md3NavigationState::new(selected_index)
            .with_count(destination_count)
            .with_drawer_open(open);
        // Flutter's M3 `Drawer` rounds the trailing corners at 16 dp
        // (`drawer.dart:289-310`); WP-10: the rounded side follows the
        // placement (End mirrors both radius and dock edge, RTL flips).
        let rtl = theme.direction.is_rtl();
        let rounded_right = placement.docks_left(rtl);
        // WP-26-11/MAT-01: `DrawerThemeData.shape`/`endShape` feed the
        // trailing-corner radius; the dock-side corners stay square.
        // Selection is logical (`shape` for a Start drawer,
        // `endShape` for an End drawer, regardless of RTL);
        // `rounded_right` only decides which physical corners round.
        let drawer_radius_dp = resolve_drawer_theme_radius_dp(placement, &drawer_theme);
        let drawer_radius = if rounded_right {
            BorderRadius::px(0.0, drawer_radius_dp, drawer_radius_dp, 0.0)
        } else {
            BorderRadius::px(drawer_radius_dp, 0.0, 0.0, drawer_radius_dp)
        };
        // Seed the settled reveal transform and allocated width so the
        // panel is correct before the first surface sync (md-nav WP-15,
        // NAV-13; md-nav WP-21-1, NAV-01); the sync repaints the same
        // mapping every frame while it moves.
        let initial_progress = if open { 1.0 } else { 0.0 };
        let initial_transform =
            drawer_reveal_transform(initial_progress, width_dp, rounded_right, reveal_mode);
        let initial_width_dp = drawer_reveal_width_dp(initial_progress, width_dp, reveal_mode);

        let mut root = parent.spawn((
            Md3NavigationDrawerMarker,
            state,
            variant,
            Md3NavigationDrawerTransition::settled(
                open,
                width_dp,
                drag_start_behavior,
                reveal_mode,
            ),
            Md3NavigationDrawerBarrier {
                dismissible: barrier_dismissible,
            },
            placement,
            super::model::Md3NavigationDrawerScrimStyle {
                alpha: scrim_alpha,
                color: scrim_color,
            },
            Md3A11yMeta::new(if variant.is_modal() && open {
                Md3A11yRole::Dialog
            } else {
                Md3A11yRole::Navigation
            })
            .with_label(md3_builtin_label(
                &theme.locale,
                Md3BuiltInLabel::NavigationDrawer,
            )),
            Node {
                width: Val::Px(initial_width_dp),
                max_width: Val::Px(initial_width_dp),
                height: Val::Percent(100.0),
                // Flutter's NavigationDrawer ListView starts at the panel
                // top with no vertical padding (`navigation_drawer.dart:201-206`);
                // only the horizontal tile padding insets the destinations.
                padding: UiRect::axes(Val::Px(tile_padding_dp), Val::Px(0.0)),
                flex_direction: FlexDirection::Column,
                border_radius: drawer_radius,
                display: if open { Display::Flex } else { Display::None },
                ..Default::default()
            },
            initial_transform,
            // WP-26-11/MAT-01 + WP-31/NAV-01: a themed
            // `surfaceTintColor` (navigation-drawer theme over the
            // legacy drawer theme) composites over the fill at spawn
            // (snapshot semantics for concrete colours) and drops the
            // token binding below, so the colour sync does not
            // repaint it exact.
            BackgroundColor(apply_surface_tint(
                scheme.color(background),
                surface_tint_color,
                elevation_binding.dp(),
            )),
            ThemeBackgroundColor::new(background),
            elevation_binding,
            ZIndex(2),
            action,
        ));
        if surface_tint_color.is_some() {
            root.remove::<ThemeBackgroundColor>();
        }
        if let Some(shadow_color) = shadow_color {
            root.insert(ThemeShadowColor::new(shadow_color));
        }
        let owner = root.id();
        if variant.is_modal() && open {
            install_modal_drawer_trap(&mut root);
        }
        // Panel drags move the settle progress directly (Flutter's drawer
        // drag on the panel, `drawer.dart:742-745`); the release flings.
        root.observe(on_drawer_pointer_drag);
        root.observe(on_drawer_pointer_drag_end);
        if let Some(header) = header {
            // WP-8 (N-26): a standalone header carries Flutter's 16 dp
            // inset; inside the drawer the root already contributes
            // `tile_padding_dp`, so the header's own horizontal padding
            // shrinks by that amount (effective inset stays 16 dp at
            // the default padding).
            root.commands()
                .queue(move |world: &mut bevy::ecs::world::World| {
                    if let Some(mut node) = world.get_mut::<Node>(header) {
                        let shrink = |value: Val| match value {
                            Val::Px(px) => Val::Px((px - tile_padding_dp).max(0.0)),
                            other => other,
                        };
                        node.padding.left = shrink(node.padding.left);
                        node.padding.right = shrink(node.padding.right);
                    }
                });
            root.add_child(header);
        }
        if let Some(child) = child {
            root.add_child(child);
        }
        // Md-nav WP-3 (NAV-06): the destination list always scrolls.
        // Flutter's `NavigationDrawer` lays out
        // `Column[header, Expanded(ListView), footer]`
        // (`material/navigation_drawer.dart:193-206`), so plain
        // destinations and WP-8 entries share one scroll wrapper;
        // header, child, and footer stay outside it. WP-8 (N-25):
        // entries additionally interleave dividers and custom entities
        // in order inside the same wrapper.
        root.with_children(|drawer| {
            // WP-2/A-01 + WP-13/SCROLL-17: foundation scroll bundle
            // (state + Material config + drag observers) instead of
            // the stock `ScrollArea` wheel path (single writer). The
            // panel drag on the drawer root stays horizontal-only, so
            // vertical list drags reach these observers unconsumed
            // (Flutter's drawer panel drag vs. nested list scroll,
            // `drawer.dart:742-745`).
            let scroll_config = crate::md3_scroll_config(false);
            let mut scroll_view = ScrollViewState::default();
            scroll_view.axis = ScrollAxis::Vertical;
            scroll_view.auto_measure = false;
            scroll_view.apply_effective_physics(&scroll_config.effective_physics());
            let mut wrapper = drawer.spawn((
                Md3ScrollViewport::default(),
                ScrollPosition(bevy::math::Vec2::ZERO),
                scroll_view,
                scroll_config,
                RelativeCursorPosition::default(),
                Node {
                    flex_grow: 1.0,
                    min_height: Val::Px(0.0),
                    width: Val::Percent(100.0),
                    overflow: Overflow::scroll_y(),
                    flex_direction: FlexDirection::Column,
                    // Flutter's destination ListView stacks tiles gap-free;
                    // spacing lives inside each tile.
                    ..Default::default()
                },
            ));
            let wrapper_root = wrapper.id();
            bevy_ui_foundation::register_scroll_drag_observers(
                wrapper.commands_mut(),
                wrapper_root,
            );
            let wrapper_id = wrapper.id();
            wrapper.with_children(|list| {
                if entries.is_empty() {
                    for (index, destination) in destinations.iter().enumerate() {
                        spawn_destination_item(
                            list,
                            index,
                            destination,
                            index == selected_index,
                            Md3DestinationLayout::Drawer,
                            Md3DestinationOptions::drawer(indicator, destination_count)
                                // WP-31/NAV-01: themed tile height, indicator
                                // shape/size, label style, and icon colours.
                                .with_tile_height(theme_data.tile_height_dp)
                                .with_indicator_shape(theme_data.indicator_shape)
                                .with_indicator_size(
                                    theme_data.indicator_width_dp,
                                    theme_data.indicator_height_dp,
                                )
                                .with_label_style(theme_data.label_text_style)
                                .with_icon_colors(selected_icon_color, unselected_icon_color),
                            theme,
                        );
                    }
                } else {
                    let mut dest_index = 0usize;
                    for entry in &entries {
                        match entry {
                            Md3DrawerEntry::Destination(destination) => {
                                spawn_destination_item(
                                    list,
                                    dest_index,
                                    destination,
                                    dest_index == selected_index,
                                    Md3DestinationLayout::Drawer,
                                    Md3DestinationOptions::drawer(indicator, destination_count)
                                // WP-31/NAV-01: themed tile height, indicator
                                // shape/size, label style, and icon colours.
                                .with_tile_height(theme_data.tile_height_dp)
                                .with_indicator_shape(theme_data.indicator_shape)
                                .with_indicator_size(
                                    theme_data.indicator_width_dp,
                                    theme_data.indicator_height_dp,
                                )
                                .with_label_style(theme_data.label_text_style)
                                .with_icon_colors(selected_icon_color, unselected_icon_color),
                                    theme,
                                );
                                dest_index += 1;
                            }
                            Md3DrawerEntry::Divider => {
                                list.spawn((
                                    Pickable::IGNORE,
                                    Node {
                                        width: Val::Percent(100.0),
                                        height: Val::Px(1.0),
                                        margin: UiRect::new(
                                            Val::ZERO,
                                            Val::ZERO,
                                            Val::Px(8.0),
                                            Val::Px(8.0),
                                        ),
                                        flex_shrink: 0.0,
                                        ..Default::default()
                                    },
                                    BackgroundColor(scheme.color(SemanticToken::OutlineVariant)),
                                    ThemeBackgroundColor::new(SemanticToken::OutlineVariant),
                                ));
                            }
                            Md3DrawerEntry::Custom(entity) => {
                                list.commands().entity(*entity).insert(ChildOf(wrapper_id));
                            }
                        }
                    }
                }
            });
            // WP-24-9/SCROLL-02: material overscroll glow on the panel
            // root, spawned last like other overlays.
            bevy_ui_foundation::scroll::spawn_overscroll_indicator(
                wrapper.commands_mut(),
                wrapper_root,
                ScrollAxis::Vertical,
                crate::material_overscroll_indicator(theme),
            );
        });
        if let Some(footer) = footer {
            root.add_child(footer);
        }

        if variant.is_modal() && open {
            // The Dialog role lives on the panel (installed above); the
            // scrim carries the modal barrier instead.
            spawn_scrim(
                parent,
                owner,
                1,
                false,
                true,
                scrim_alpha,
                scrim_color.unwrap_or(Color::BLACK),
                Some(theme),
            );
        }

        // The closed drawer's edge strip is a sibling, not a child: the panel
        // is `Display::None` while dismissed, so a child strip could never
        // receive the opening drag (`drawer.dart:663-679`).
        spawn_drawer_edge_strip(
            parent,
            owner,
            enable_open_drag_gesture,
            open,
            rtl ^ placement.is_end(),
            start_inset_dp,
            edge_drag_width_dp,
        );

        owner
    }

    /// Spawns the drawer under `parent`, resolving the theme from
    /// the nearest `ThemeScope` at or above `parent`
    /// (WP-26-11/MAT-02; `fallback` outside every scope).
    #[must_use]
    pub fn spawn_scoped(
        self,
        world: &mut bevy::ecs::world::World,
        parent: Entity,
        fallback: &Md3Theme,
    ) -> Entity {
        let theme =
            crate::foundations::theme_scope::theme_for_spawn_parent(world, parent, fallback);
        let mut drawer = Entity::PLACEHOLDER;
        {
            let mut commands = world.commands();
            commands.entity(parent).with_children(|child| {
                drawer = self.spawn(child, &theme);
            });
        }
        world.flush();
        drawer
    }
}

/// Resolves the trailing-corner radius from `DrawerThemeData`.
///
/// Flutter uses `drawerTheme.shape` for a Start drawer and
/// `drawerTheme.endShape` for an End drawer regardless of RTL, and
/// per the theme modelling rules `shape` carries its portable radius
/// in its top-left corner while `end_shape` carries it in its
/// top-right corner.
///
/// The non-matching shape is the fallback; with neither set (or a
/// non-finite/negative radius) the radius defaults to 16 dp.
#[must_use]
fn resolve_drawer_theme_radius_dp(
    placement: super::model::Md3NavigationDrawerPlacement,
    drawer_theme: &Md3DrawerThemeData,
) -> f32 {
    let radius = if placement.is_end() {
        drawer_theme
            .end_shape
            .map(|shape| shape.top_right)
            .or_else(|| drawer_theme.shape.map(|shape| shape.top_left))
    } else {
        drawer_theme
            .shape
            .map(|shape| shape.top_left)
            .or_else(|| drawer_theme.end_shape.map(|shape| shape.top_right))
    };
    radius
        .filter(|radius| radius.is_finite() && *radius >= 0.0)
        .unwrap_or(16.0)
}

/// Installs the modal focus trap on a drawer panel.
///
/// Mirrors the dialog pattern: the stock `ModalDialog` traps tab focus
/// inside the panel and focuses a descendant shortly after the install,
/// and (with the scrim's `ModalDialogBarrier`) turns Escape/scrim presses
/// into `RequestClose`, which the scrim observer translates into the
/// drawer dismissal.
///
/// A drawer that opens at runtime gets the same trap from the surface
/// sync when its scrim spawns.
fn install_modal_drawer_trap(root: &mut EntityCommands<'_>) {
    // Shared with modal rails since WP-2 (helper lives in `spawn.rs`).
    install_modal_trap(root);
}

/// Spawns an open standard drawer for `destinations`.
pub fn md_navigation_drawer(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    destinations: Vec<Md3NavigationDestination>,
) -> Entity {
    Md3NavigationDrawer::new(destinations).spawn(parent, theme)
}

#[cfg(test)]
mod tests {
    use super::resolve_drawer_theme_radius_dp;
    use crate::components::navigation::destinations::model::Md3NavigationDrawerPlacement;
    use crate::foundations::component_themes_rest::Md3DrawerThemeData;
    use crate::foundations::shape::ShapeSpec;

    #[test]
    fn drawer_theme_radius_prefers_matching_shape_per_placement() {
        let drawer_theme = Md3DrawerThemeData {
            shape: Some(ShapeSpec::symmetrical(20.0)),
            end_shape: Some(ShapeSpec::symmetrical(28.0)),
            ..Default::default()
        };

        assert_eq!(
            resolve_drawer_theme_radius_dp(Md3NavigationDrawerPlacement::Start, &drawer_theme),
            20.0
        );
        assert_eq!(
            resolve_drawer_theme_radius_dp(Md3NavigationDrawerPlacement::End, &drawer_theme),
            28.0
        );
    }

    #[test]
    fn drawer_theme_radius_reads_end_shape_top_right_radius() {
        let drawer_theme = Md3DrawerThemeData {
            end_shape: Some(ShapeSpec::corners([0.0, 24.0, 24.0, 0.0])),
            ..Default::default()
        };

        assert_eq!(
            resolve_drawer_theme_radius_dp(Md3NavigationDrawerPlacement::End, &drawer_theme),
            24.0
        );
    }

    #[test]
    fn drawer_theme_radius_falls_back_to_the_other_shape() {
        let only_shape = Md3DrawerThemeData {
            shape: Some(ShapeSpec::corners([20.0, 99.0, 99.0, 20.0])),
            ..Default::default()
        };

        assert_eq!(
            resolve_drawer_theme_radius_dp(Md3NavigationDrawerPlacement::End, &only_shape),
            20.0
        );

        let only_end_shape = Md3DrawerThemeData {
            end_shape: Some(ShapeSpec::corners([99.0, 28.0, 28.0, 99.0])),
            ..Default::default()
        };

        assert_eq!(
            resolve_drawer_theme_radius_dp(Md3NavigationDrawerPlacement::Start, &only_end_shape),
            28.0
        );
    }

    #[test]
    fn drawer_theme_radius_defaults_to_16_without_any_shape() {
        let drawer_theme = Md3DrawerThemeData::default();

        assert_eq!(
            resolve_drawer_theme_radius_dp(Md3NavigationDrawerPlacement::Start, &drawer_theme),
            16.0
        );
        assert_eq!(
            resolve_drawer_theme_radius_dp(Md3NavigationDrawerPlacement::End, &drawer_theme),
            16.0
        );
    }
}
