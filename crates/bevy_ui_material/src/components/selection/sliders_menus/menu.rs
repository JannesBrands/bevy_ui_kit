//! Menu builder, spawning, and display synchronization.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::menu_events::{on_menu_dismissed, on_menu_event, on_menu_row_focused_key};
use super::menu_state::{
    MENU_DEFAULT_WIDTH_DP, MENU_DIVIDER_HEIGHT_DP, MENU_MAX_WIDTH_DP, MENU_MIN_WIDTH_DP,
    Md3MenuAnchor, Md3MenuDensity, Md3MenuItem, Md3MenuItemFade, Md3MenuItemIndex, Md3MenuKind,
    Md3MenuState, Md3MenuStyle, Md3MenuTransition, Md3PopupMenuPosition,
    menu_elevation_level_for_dp, menu_row_colors,
};
use super::menu_submenu::{
    Md3SubmenuPanel, on_submenu_row_pointer_out, on_submenu_row_pointer_over,
};
use crate::components::containment::shape_to_border_radius;
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::assets::Md3ButtonIcon;
use crate::core::assets::{Md3IconId, material_symbol_glyph};
use crate::core::interaction::{
    Md3InteractionState, Md3TouchGestureState, track_md3_pointer_move, track_md3_pointer_press,
};
use crate::core::layout::Md3ScrollViewport;
use crate::core::states::Md3Disabled;
use crate::effects::highlights::Md3StackedHighlights;
use crate::effects::ripple::Md3RippleState;
use crate::effects::state_layer::Md3StateLayerFade;
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes::Md3MenuThemeData;
use crate::foundations::component_themes_rest::{Md3MenuAnchorThemeData, Md3MenuStyleData};
use crate::foundations::elevation::{
    ElevationLevel, ThemeElevation, ThemeElevationBoxShadowTable, ThemeShadowColor,
};
use crate::foundations::shape::{ShapeSpec, ThemeShape};
use crate::foundations::state_layer::{StateLayerTokens, srgb_matched_color};
use crate::foundations::state_property::resolve_state_property;
use crate::foundations::theme::{
    LayoutDirection, Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeContext, ThemeTextColor,
};
use crate::usize_to_f32;
use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::input_focus::InputFocus;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{Text, TextColor};
use bevy::text::{FontSize, TextFont};
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, Display, FlexDirection, GlobalZIndex,
    InteractionDisabled, Node, Overflow, PositionType, RelativeCursorPosition, ScrollPosition,
    UiRect, Val, ZIndex,
};
use bevy::ui_widgets::{MenuEvent, MenuItem as UiMenuItem, MenuPopup};
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{
    OverlayFlipToFit, OverlayPortal, ScrollAxis, ScrollViewState, scaled_menu_padding_dp,
};

/// Builder for a Material Design 3 menu.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Md3Menu {
    pub(super) state: Md3MenuState,
    kind: Md3MenuKind,
    elevation: Option<ThemeElevation>,
    elevation_table_shadow: bool,
    shape: Option<ShapeSpec>,
    menu_padding: Option<UiRect>,
    background_token: Option<SemanticToken>,
    background_color: Option<Color>,
    theme_data: Option<Md3MenuThemeData>,
    menu_anchor_theme: Option<Md3MenuAnchorThemeData>,
    /// Submenu panel anchors its overlay portal to this parent-menu row
    /// (WP-28-1/F-18) instead of the inline `Parent` placement.
    submenu_anchor: Option<Entity>,
}

impl Md3Menu {
    /// Creates a closed baseline menu (`MenuAnchor` kind).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: Md3MenuState::new(),
            kind: Md3MenuKind::MenuAnchor,
            elevation: None,
            elevation_table_shadow: false,
            shape: None,
            menu_padding: None,
            background_token: None,
            background_color: None,
            theme_data: None,
            menu_anchor_theme: None,
            submenu_anchor: None,
        }
    }

    /// Sets the panel elevation level (Flutter
    /// `PopupMenuButton.elevation`, `popup_menu.dart:965`), painted
    /// through the panel's `ThemeElevation`. Unset keeps the M3 menu
    /// default ([`ElevationLevel::Level2`], 3 dp —
    /// `_PopupMenuDefaultsM3`, `popup_menu.dart:1839`).
    #[must_use]
    pub const fn elevation(mut self, level: ElevationLevel) -> Self {
        self.elevation = Some(ThemeElevation::new(level));
        self
    }

    /// Sets the panel elevation from a free dp value (Flutter
    /// `PopupMenuButton.elevation` double, `popup_menu.dart:965`).
    ///
    /// WP-26-1/F30: the height binds continuously through
    /// [`ThemeElevation::at_dp`] — in-between heights such as 2, 4, or
    /// 10 dp paint the exact elevation model at that height (the
    /// `drawShadow` model for `Material` menus, the
    /// `kElevationToShadow` interpolation for a marked
    /// `DropdownButton` menu) instead of snapping to the nearest M3
    /// rung. Non-finite input keeps the M3 menu default (Level2, 3 dp);
    /// negative input collapses to 0 dp.
    #[must_use]
    pub const fn elevation_dp(mut self, dp: f32) -> Self {
        self.elevation = Some(if dp.is_finite() {
            ThemeElevation::at_dp(dp)
        } else {
            ThemeElevation::new(menu_elevation_level_for_dp(dp))
        });
        self
    }

    /// Sets the panel elevation binding directly (internal forwarding
    /// for the popup-menu button builder).
    #[must_use]
    pub(super) const fn elevation_binding(mut self, elevation: ThemeElevation) -> Self {
        self.elevation = Some(elevation);
        self
    }

    /// Marks the panel to paint its elevation from the
    /// `kElevationToShadow` `BoxShadow` table instead of the
    /// `Material` `drawShadow` model (internal forwarding for the
    /// `DropdownButton` builder: Flutter's `_DropdownMenuPainter`
    /// paints `kElevationToShadow[elevation]` verbatim, unlike the
    /// `Material` surfaces behind popup/menu-anchor/dropdown-menu
    /// panels).
    #[must_use]
    pub(super) const fn elevation_table_shadow(mut self) -> Self {
        self.elevation_table_shadow = true;
        self
    }

    /// Sets the panel shape (Flutter `PopupMenuButton.shape`,
    /// `popup_menu.dart:969`): corner radii resolve through the
    /// direction-aware `ShapeSpec` instead of the density radius and
    /// bind a `ThemeShape` on the panel.
    #[must_use]
    pub const fn shape(mut self, shape: ShapeSpec) -> Self {
        self.shape = Some(shape);
        self
    }

    /// Sets the padding inside the panel (Flutter
    /// `PopupMenuButton.menuPadding`, `popup_menu.dart:970`): replaces
    /// the default vertical-only 8 dp panel padding. The open/close
    /// height animation accounts for the override's vertical extent.
    #[must_use]
    pub const fn menu_padding(mut self, padding: UiRect) -> Self {
        self.menu_padding = Some(padding);
        self
    }

    /// Overrides the panel fill with a semantic colour token
    /// (`PopupMenuThemeData.color`, `popup_menu_theme.dart:66`).
    ///
    /// Wins over [`Self::theme_data`]'s colour; unset, the panel keeps
    /// its style-derived surface role.
    #[must_use]
    pub const fn background_token(mut self, token: SemanticToken) -> Self {
        self.background_token = Some(token);
        self
    }

    /// Overrides the panel fill with a free colour (Flutter
    /// `DropdownButton.dropdownColor`, `dropdown.dart:1285`, forwarded
    /// by the dropdown builders).
    ///
    /// Wins over [`Self::background_token`] and the theme colour; the
    /// panel then paints the colour as a snapshot without a
    /// `ThemeBackgroundColor` token binding, so a later theme switch
    /// does not repaint it. The open/close fade multiplies the
    /// colour's own alpha, exactly like the token surface.
    #[must_use]
    pub const fn background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Sets the component-theme overrides (`PopupMenuThemeData`,
    /// `popup_menu_theme.dart:66-112` simplified) resolved under every
    /// explicit builder parameter (`widget > theme > M3 defaults`,
    /// WP-20-1/F03).
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3MenuThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets the opened-menu theme overrides (`MenuThemeData`,
    /// WP-26-11/MAT-01) resolved under the explicit builder
    /// parameters and the popup [`Self::theme_data`], over
    /// `Md3Theme::menu_anchor_theme`.
    ///
    /// Its style's fill/elevation/shape/padding project onto the popup
    /// slots, its shadow colour binds through `ThemeShadowColor`, its
    /// tint composites over the fill, and its side colour paints the
    /// panel border.
    #[must_use]
    pub fn menu_anchor_theme_data(mut self, theme_data: Md3MenuAnchorThemeData) -> Self {
        self.menu_anchor_theme = Some(theme_data);
        self
    }

    /// Sets whether a `PopupMenu`-kind panel opens over or under its
    /// button (Flutter `PopupMenuButton.position`); the default is
    /// [`Md3PopupMenuPosition::Over`].
    #[must_use]
    pub const fn popup_position(mut self, position: Md3PopupMenuPosition) -> Self {
        self.state.popup_position = position;
        self
    }

    /// Sets the entry highlighted (and scrolled into view) when the
    /// menu opens (Flutter `PopupMenuButton.initialValue` by index,
    /// `popup_menu.dart:964`).
    #[must_use]
    pub const fn initial_value_index(mut self, index: usize) -> Self {
        self.state.initial_selected_index = Some(index);
        self
    }

    /// Selects the menu surface kind (width clamp + opening duration).
    #[must_use]
    pub const fn kind(mut self, kind: Md3MenuKind) -> Self {
        self.kind = kind;
        self
    }

    /// Sets the placement offset from the anchor in logical pixels
    /// (Flutter `PopupMenuButton.offset`).
    #[must_use]
    pub const fn offset(mut self, offset: Vec2) -> Self {
        self.state.offset = offset;
        self
    }

    /// Sets whether the panel may render wider than its anchor
    /// (Flutter `MenuAnchor.crossAxisUnconstrained`, default `true`).
    #[must_use]
    pub const fn cross_axis_unconstrained(mut self, unconstrained: bool) -> Self {
        self.state.cross_axis_unconstrained = unconstrained;
        self
    }

    /// Sets whether a tap on the anchor closes an open menu (Flutter
    /// `MenuAnchor.anchorTapClosesMenu`, default `false`).
    #[must_use]
    pub const fn anchor_tap_closes_menu(mut self, closes: bool) -> Self {
        self.state.anchor_tap_closes_menu = closes;
        self
    }

    /// Sets the delay in seconds before hovering a submenu entry
    /// opens its panel (Flutter `SubmenuButton.hoverOpenDelay`,
    /// `menu_anchor.dart:1771,1882-1892`, default `Duration.zero`).
    ///
    /// WP-27-2/F35: with the default `0.0` the panel opens on hover
    /// entry exactly as before; a positive value arms a per-row
    /// timer (cancelled when the pointer leaves the row first).
    ///
    /// A per-item [`Md3MenuItem::hover_open_delay_secs`] wins over
    /// this surface default. Non-finite or negative input collapses
    /// to an immediate opening.
    #[must_use]
    pub const fn hover_open_delay_secs(mut self, delay_secs: f32) -> Self {
        self.state.hover_open_delay_secs = positive_or(delay_secs, 0.0);
        self
    }

    /// Sets the hover-open delay from a [`std::time::Duration`]
    /// (Flutter's `hoverOpenDelay` type); see
    /// [`Self::hover_open_delay_secs`].
    #[must_use]
    pub const fn hover_open_delay(self, delay: std::time::Duration) -> Self {
        self.hover_open_delay_secs(delay.as_secs_f32())
    }

    /// Sets the directional placement offset from the anchor in
    /// logical pixels (Flutter `MenuAnchor.alignmentOffset`): `dx`
    /// mirrors under RTL, on top of the physical [`Self::offset`].
    #[must_use]
    pub const fn alignment_offset(mut self, offset: Vec2) -> Self {
        self.state.alignment_offset = offset;
        self
    }

    /// Sets the visual density.
    #[must_use]
    pub const fn density(mut self, density: Md3MenuDensity) -> Self {
        self.state.density = density;
        self.state.gap_dp = density.gap_dp();
        self
    }

    /// Sets the colour treatment.
    #[must_use]
    pub const fn style(mut self, style: Md3MenuStyle) -> Self {
        self.state.style = style;
        self
    }

    /// Adds a menu entry.
    #[must_use]
    pub fn item(mut self, item: Md3MenuItem) -> Self {
        self.state.push_item(item);
        self
    }

    /// Adds several menu entries.
    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = Md3MenuItem>) -> Self {
        self.state.items.extend(items);
        self
    }

    /// Sets the extra gap between entries.
    #[must_use]
    pub const fn gap(mut self, gap_dp: f32) -> Self {
        self.state.gap_dp = gap_dp;
        self
    }

    /// Draws a divider after every item except the last one, as
    /// [`Md3MenuItem::divider_after`] does for a single item.
    #[must_use]
    pub const fn dividers(mut self) -> Self {
        self.state.show_dividers = true;
        self
    }

    /// Caps the menu surface height in logical pixels.
    ///
    /// Mirrors `DropdownMenu.menuHeight`; taller menus become scrollable.
    #[must_use]
    pub const fn max_height(mut self, height_dp: f32) -> Self {
        if height_dp.is_finite() && height_dp > 0.0 {
            self.state.explicit_max_height = Some(height_dp);
            self.state.max_height = Some(height_dp);
        }
        self
    }

    /// Opens the menu at a pointer position as a context menu.
    #[must_use]
    pub const fn context_menu(mut self, cursor: Vec2) -> Self {
        self.state.anchor = Md3MenuAnchor::Cursor(cursor);
        self.state.open = true;
        self
    }

    /// Anchors the menu to a dropdown trigger (Dropdown kind).
    #[must_use]
    pub const fn dropdown(mut self, trigger: Entity) -> Self {
        self.state.anchor = Md3MenuAnchor::Entity(trigger);
        self.kind = Md3MenuKind::Dropdown;
        self
    }

    /// Sets the anchor directly.
    #[must_use]
    pub const fn anchor(mut self, anchor: Md3MenuAnchor) -> Self {
        self.state.anchor = anchor;
        self
    }

    /// Anchors a submenu panel's overlay portal to its parent-menu row
    /// (WP-28-1/F-18, Flutter's per-`SubmenuButton` `MenuAnchor`).
    #[must_use]
    pub(super) const fn submenu_anchor(mut self, row: Entity) -> Self {
        self.submenu_anchor = Some(row);
        self
    }

    /// Opens the menu.
    #[must_use]
    pub const fn opened(mut self) -> Self {
        self.state.open = true;
        self
    }

    /// Disables user input.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.state.disabled = true;
        self
    }

    /// Returns the state that [`Self::spawn`] attaches.
    #[must_use]
    pub fn state(&self) -> Md3MenuState {
        self.state.clone()
    }

    /// Spawns the menu as a child of `parent`.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        let mut state = self.state;
        let kind = self.kind;
        let submenu_anchor = self.submenu_anchor;
        // WP-20-1/F03 + WP-24-5 + WP-26-11/MAT-01: widget > builder
        // popup theme > builder `MenuThemeData` style > theme
        // `menu_anchor_theme` style > `Md3Theme.menu_theme` > M3
        // defaults (`PopupMenuThemeData`, `popup_menu_theme.dart:66-112`;
        // `MenuThemeData`, `menu_theme.dart:38`).
        let anchor_style = self
            .menu_anchor_theme
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.menu_anchor_theme.as_ref())
            .style;
        let anchor_popup = anchor_style
            .as_ref()
            .map(Md3MenuStyleData::popup_theme_data);
        let theme_data = self
            .theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(anchor_popup.as_ref())
            .filled_from_opt(theme.menu_theme.as_ref());
        // WP-27-2/F30: the continuous theme double wins over its
        // level alias inside the filled theme (the anchor-style
        // projection now carries `elevation_dp` through untouched).
        let elevation_override = self
            .elevation
            .or_else(|| theme_data.elevation_dp.map(ThemeElevation::at_dp))
            .or_else(|| theme_data.elevation.map(ThemeElevation::new));
        let elevation_table_shadow = self.elevation_table_shadow;
        let shape_override = self.shape.or(theme_data.shape);
        let menu_padding_override = self.menu_padding.or(theme_data.menu_padding);
        let scheme = theme.color_scheme();
        let background_token = self
            .background_token
            .or_else(|| {
                resolve_state_property(
                    None,
                    theme_data.background_color.as_ref(),
                    Md3InteractionState::new(),
                )
                .copied()
            })
            .unwrap_or_else(|| state.style.background_token());
        // WP-26-9/MAT-17: a free `dropdownColor` override paints as a
        // snapshot surface (no token binding below).
        let surface_color = self
            .background_color
            .unwrap_or_else(|| scheme.color(background_token));
        // F36: Flutter's M3 menu shape has no border side; only the crate's
        // Vibrant expressive variant keeps its 1 dp outline — unless the
        // effective `MenuStyle.side` paints one (WP-26-11/MAT-01).
        let border_token = match state.style {
            Md3MenuStyle::Standard => None,
            Md3MenuStyle::Vibrant => Some(SemanticToken::Outline),
        };
        let side_color = anchor_style.as_ref().and_then(|style| style.side_color);
        let has_border = border_token.is_some() || side_color.is_some();
        // `dividers()` is shorthand for `divider_after` on every item but
        // the last, so all code below only reads the per-item flag.
        if state.show_dividers
            && let Some((_last, items)) = state.items.split_last_mut()
        {
            for item in items {
                item.divider_after = true;
            }
        }
        let items = state.items.clone();
        let divider_count = items.iter().filter(|item| item.divider_after).count();
        // WP-8/T23: explicit row heights (DropdownButton `itemHeight`
        // or the 24 dp dense height) drive every panel estimate; the
        // 48 dp default stands in for content-sized (`auto`) rows,
        // whose intrinsic height only Taffy knows.
        let row_height_dp = state.resolved_item_height_dp();
        let item_height_auto = state.item_height_auto;
        // F35: dividers occupy a 16 dp box (hairline centred), counted in
        // every height computation.
        let content_height = (usize_to_f32(items.len())).mul_add(
            row_height_dp,
            usize_to_f32(divider_count) * MENU_DIVIDER_HEIGHT_DP,
        );
        let max_height = state.max_height;
        let viewport = Md3ScrollViewport::new(
            Vec2::new(MENU_DEFAULT_WIDTH_DP, content_height),
            Vec2::new(
                MENU_DEFAULT_WIDTH_DP,
                max_height.map_or(row_height_dp, |height| height.min(content_height)),
            ),
        );
        // WP-13/SCROLL-17: the panel is a foundation scroll root, like
        // every other Md3 scrollable — Material config (Android
        // clamping preset; the viewport's `bounce` is false here),
        // pinned logical extents, and the foundation drag observers
        // registered below. The foundation viewport extent is the
        // *capped* panel height: without a `max_height` the panel
        // sizes to its content and there is nothing to scroll.
        let scroll_config = crate::md3_scroll_config(viewport.bounce);
        let mut scroll_view = ScrollViewState::default();
        scroll_view.axis = ScrollAxis::Vertical;
        scroll_view.content_extent = Vec2::new(MENU_DEFAULT_WIDTH_DP, content_height);
        scroll_view.viewport_extent = Vec2::new(
            MENU_DEFAULT_WIDTH_DP,
            max_height.map_or(content_height, |height| height.min(content_height)),
        );
        scroll_view.auto_measure = false;
        scroll_view.apply_effective_physics(&scroll_config.effective_physics());
        let disabled = state.disabled;
        let open = state.open;
        let gap_dp = state.gap_dp;
        let corner_radius_dp = state.density.corner_radius_dp();
        // Popup menus (dropdown- and cursor-anchored) follow Flutter's
        // `MenuAnchor` panel: vertical-only 8 dp padding
        // (`menu_anchor.dart:83,4257-4260`), so rows and their state fills
        // span the full panel width. Inline (`Parent`-anchored) previews
        // keep the 8 dp all-round panel padding. Flutter paints the panel
        // border *inside* its shape, so the 8 dp inset is border 1 dp +
        // padding 7 dp here: the border-box panel then keeps Flutter's
        // outer height (rows + 16 dp) instead of growing by the border.
        let popup_anchor = matches!(
            state.anchor,
            Md3MenuAnchor::Entity(_) | Md3MenuAnchor::Cursor(_)
        );
        // F-18: submenu panels are overlay popups anchored to their
        // parent-menu row, not in-flow children of the parent menu.
        let overlay_popup = popup_anchor || submenu_anchor.is_some();
        // WP-12: the `initialValue` row paints highlighted like a
        // selected row even before any selection exists
        // (`popup_menu.dart:740-743`).
        let selected_index = state.selected_index.or(state.initial_selected_index);
        let highlighted_index = state.highlighted_index;
        // Row fills are solved against the tinted panel surface (the
        // rows' real backdrop) so the linear blend lands on Flutter's
        // sRGB state-layer blends.
        let tinted_surface = crate::foundations::elevation::apply_surface_tint(
            scheme.color(background_token),
            anchor_style
                .as_ref()
                .and_then(|style| style.surface_tint_color),
            elevation_override
                .as_ref()
                .map_or(ElevationLevel::Level2.dp(), |elevation| elevation.dp()),
        );
        let (highlight_color, hover_color, pressed_color, focused_color) =
            menu_row_colors(kind, scheme.color(SemanticToken::OnSurface), tinted_surface);
        // Disabled-row ink re-solved over the panel surface above: the
        // nominal 38 % would paint paler in Bevy's linear blend. The
        // fade system multiplies `base_alpha` (this colour's alpha)
        // by the stagger opacity, so both numbers come from here.
        let disabled_row_color = srgb_matched_color(
            scheme.color(SemanticToken::OnSurface),
            surface_color,
            StateLayerTokens::DISABLED_CONTENT,
        );
        let disabled_row_alpha = disabled_row_color.alpha();
        let menu_placement = state.portal_placement(theme.direction);
        let density_horizontal = theme.visual_density.horizontal();
        let effective_text_scale = theme.effective_text_scale();
        // MenuItemButton labels use the M3 labelLarge text style
        // (14 sp, w500, 0.1 tracking: `_MenuButtonDefaultsM3.textStyle`
        // and plain popup items alike), not the default text metrics.
        let label_style =
            theme.resolved_text_style(crate::foundations::typography::TypeScaleToken::LabelLarge);
        let anchor_entity = match state.anchor {
            Md3MenuAnchor::Entity(entity) => Some(entity),
            Md3MenuAnchor::Parent | Md3MenuAnchor::Cursor(_) => None,
        };
        let spawn_top_padding = menu_padding_override.map_or_else(
            || if has_border { 7.0 } else { 8.0 },
            |padding| match padding.top {
                Val::Px(px) => px,
                _ => 0.0,
            },
        );
        // Settled panel height for the open/close height animation: vertical
        // padding plus every row (and divider) with the density gaps,
        // capped by an explicit `max_height` when the host set one. A
        // `menuPadding` override (WP-12) replaces the default 16 dp of
        // vertical insets (border-box: 2×1 dp border plus the padding).
        let vertical_padding_dp = menu_padding_override.map_or(16.0, |padding| {
            let px = |value: Val| match value {
                Val::Px(px) => px,
                _ => 0.0,
            };
            f32::mul_add(
                f32::from(u8::from(has_border)),
                2.0,
                px(padding.top) + px(padding.bottom),
            )
        });
        let child_count = items.len() + divider_count;
        let full_height_dp = gap_dp.mul_add(
            usize_to_f32(child_count.saturating_sub(1)),
            usize_to_f32(divider_count).mul_add(
                MENU_DIVIDER_HEIGHT_DP,
                (usize_to_f32(items.len())).mul_add(row_height_dp, vertical_padding_dp),
            ),
        );
        let uncapped_height_dp = full_height_dp;
        let full_height_dp = max_height.map_or(full_height_dp, |cap| full_height_dp.min(cap));

        let a11y = Md3A11yMeta::new(Md3A11yRole::Menu);
        let a11y = if disabled { a11y.with_disabled() } else { a11y };

        let entity = commands
            .spawn((
                state,
                Md3MenuTransition {
                    kind,
                    open_duration_secs: kind.open_duration_secs(),
                    close_duration_secs: kind.close_duration_secs(),
                    measured_width_dp: 0.0,
                    shadow_base_alpha: [0.0; 4],
                    shadow_count: 0,
                    raw: f32::from(u8::from(open)),
                    muted_elapsed_secs: 0.0,
                    full_height_dp,
                    uncapped_height_dp,
                    applied_max_height_dp: max_height,
                    surface_color: tinted_surface,
                    border_color: side_color.unwrap_or_else(|| {
                        border_token.map_or(Color::NONE, |token| scheme.color(token))
                    }),
                    background_token,
                    background_override: self.background_color,
                    surface_tint_color: anchor_style
                        .as_ref()
                        .and_then(|style| style.surface_tint_color),
                    elevation_dp: elevation_override
                        .as_ref()
                        .map_or(ElevationLevel::Level2.dp(), |elevation| elevation.dp()),
                    border_token,
                    side_color,
                    highlight_color,
                    hover_color,
                    pressed_color,
                    focused_color,
                    focus_was_inside: false,
                    announced_open: open,
                },
                MenuPopup::default(),
                ThemeContext::Menu,
                Md3InteractionState {
                    disabled,
                    ..Md3InteractionState::new()
                },
                a11y,
                // WP-12: builder elevation override; the M3 default is
                // Level2 (3 dp, `_PopupMenuDefaultsM3`).
                elevation_override.unwrap_or_else(|| ThemeElevation::new(ElevationLevel::Level2)),
                viewport,
                ChildOf(parent),
                ZIndex(2),
                Node {
                    display: if open { Display::Flex } else { Display::None },
                    // Popup panels overlay their anchor instead of taking
                    // part in the parent's flow (Flutter's `MenuAnchor`
                    // overlay): opening one must not grow the dropdown
                    // root or push following siblings down. The display
                    // sync writes the anchor-relative insets each frame;
                    // inline previews stay in flow.
                    position_type: if overlay_popup {
                        PositionType::Absolute
                    } else {
                        PositionType::Relative
                    },
                    left: if overlay_popup {
                        Val::Px(0.0)
                    } else {
                        Val::Auto
                    },
                    top: if overlay_popup {
                        Val::Px(0.0)
                    } else {
                        Val::Auto
                    },
                    width: Val::Auto,
                    // F33: the 112–280 dp clamp applies only to PopupMenu
                    // kind; MenuAnchor/Dropdown panels size intrinsically
                    // (the entity-anchor sync still floors at anchor width).
                    min_width: if kind.clamps_width() {
                        Val::Px(MENU_MIN_WIDTH_DP)
                    } else {
                        Val::Auto
                    },
                    max_width: if kind.clamps_width() {
                        Val::Px(MENU_MAX_WIDTH_DP)
                    } else {
                        Val::Auto
                    },
                    max_height: max_height.map_or(Val::Auto, Val::Px),
                    // WP-13: settled panels scroll past the cap through
                    // the foundation root (the transition sync restores
                    // this after the open/close clip animation).
                    overflow: Overflow::scroll_y(),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(gap_dp),
                    // Borderless panels pad the full 8 dp; bordered panels
                    // keep border 1 dp + padding 7 dp inside the shape.
                    // A `menuPadding` override replaces the inset
                    // wholesale (WP-12, `popup_menu.dart:970`).
                    padding: menu_padding_override.unwrap_or_else(|| {
                        let inset = if has_border { 7.0 } else { 8.0 };
                        if overlay_popup {
                            UiRect::vertical(Val::Px(inset))
                        } else {
                            UiRect::all(Val::Px(inset))
                        }
                    }),
                    border: UiRect::all(Val::Px(if has_border { 1.0 } else { 0.0 })),
                    // WP-12: a shape override resolves direction-aware
                    // radii instead of the density radius.
                    border_radius: shape_override.map_or_else(
                        || BorderRadius::all(Val::Px(corner_radius_dp)),
                        |shape| shape_to_border_radius(shape.resolve(theme.direction)),
                    ),
                    ..Node::default()
                },
                BackgroundColor(surface_color),
                BorderColor::all(border_token.map_or(Color::NONE, |token| scheme.color(token))),
            ))
            .id();
        if self.background_color.is_none() {
            commands
                .entity(entity)
                .insert(ThemeBackgroundColor::new(background_token));
        }
        if elevation_table_shadow {
            // DropdownButton menu: Flutter paints the
            // `kElevationToShadow` table here, not a Material shadow.
            commands.entity(entity).insert(ThemeElevationBoxShadowTable);
        }

        // WP-13/SCROLL-17: foundation scroll bundle on the panel root
        // (inserted here because the spawn tuple is at Bevy's bundle
        // arity limit) plus its drag observers; wheel routes through
        // the same foundation state.
        commands.entity(entity).insert((
            ScrollPosition(Vec2::ZERO),
            scroll_view,
            scroll_config,
            RelativeCursorPosition::default(),
        ));
        bevy_ui_foundation::register_scroll_drag_observers(commands, entity);

        if let Some(token) = border_token {
            commands.entity(entity).insert(ThemeBorderColor::new(token));
        }

        if let Some(shape) = shape_override {
            commands.entity(entity).insert(ThemeShape::new(shape));
        }

        if overlay_popup {
            // The absolute panel overlaps the siblings that follow its root
            // in document order; lift the whole panel subtree above them
            // (painting and picking), like Flutter's overlay route. Inline
            // previews keep the local `ZIndex` only.
            commands.entity(entity).insert(GlobalZIndex(2));
        }

        // F32: entity-anchored panels are positioned by a foundation
        // `OverlayPortal` (below the anchor, flip-to-fit with the popup
        // menu's 8 dp screen padding, `popup_menu.dart:856-907`). The
        // display sync mirrors the portal's `open` to the mounted state
        // and forwards runtime placement changes (directional offset,
        // RTL edge) into the placement. WP-11/M16: a tap on the anchor
        // closes an open menu only when `anchor_tap_closes_menu` is set.
        // F-18: submenu panels anchor their own portal to the parent row
        // and hang beside it through `submenu_portal_placement`.
        if let Some(portal_anchor) = submenu_anchor.or(anchor_entity) {
            let placement = if submenu_anchor.is_some() {
                super::menu_submenu::submenu_portal_placement(theme.direction, spawn_top_padding)
            } else {
                menu_placement
            };
            commands.entity(entity).insert((
                OverlayPortal {
                    anchor: Some(portal_anchor),
                    anchor_placement: Some(placement),
                    dismiss_on_scrim: false,
                    dismiss_on_escape: false,
                    open,
                    maintain_state: false,
                },
                OverlayFlipToFit::new(8.0),
            ));
            if submenu_anchor.is_none() {
                super::menu_submenu::observe_menu_anchor_tap(commands, portal_anchor, entity);
            }
        }
        if disabled {
            commands
                .entity(entity)
                .insert((InteractionDisabled, Md3Disabled));
        }

        for (index, item) in items.iter().enumerate() {
            let item_disabled = disabled || item.disabled;
            let mut item_a11y =
                Md3A11yMeta::new(Md3A11yRole::MenuItem).with_label(item.label.clone());
            if item.selected {
                item_a11y = item_a11y.with_selected();
            }
            if item_disabled {
                item_a11y = item_a11y.with_disabled();
            }

            // Dropdown popups simulate focus on the highlighted entry with
            // an `onSurface` 12 % fill (`dropdown_menu.dart:943,970-975`);
            // the highlighted entry is the dropdown's selected value, so
            // paint that row here. Inline previews paint no fill.
            let highlighted = popup_anchor
                && !item_disabled
                && (item.selected
                    || selected_index == Some(index)
                    || highlighted_index == Some(index));
            // The row carries only the native `MenuItem` widget. Attaching
            // `Button` as well made both click observers emit `Activate`
            // (`button.rs:60-113` and `menu.rs:341-360`), so a single click
            // activated the entry twice.
            //
            // Press feedback rides the shared ripple runtime like
            // Flutter's row ink: a plain `InkWell` stack for popup-menu
            // items (`popup_menu.dart:453-459`) and legacy dropdown items
            // (`dropdown.dart:228-239`), the `MenuItemButton` overlay
            // tokens (onSurface 8 %/10 %/10 %) for menu-anchor and
            // dropdown-menu rows (`menu_anchor.dart:4140-4165`). The
            // selected-row fill stays a plain background (below);
            // hover/pressed/focus paint through the stacked channels.
            let row_stacked = match kind {
                Md3MenuKind::PopupMenu | Md3MenuKind::Dropdown => Md3StackedHighlights::plain(),
                Md3MenuKind::MenuAnchor | Md3MenuKind::DropdownMenu => {
                    Md3StackedHighlights::default()
                        .with_hover_token(SemanticToken::OnSurface)
                        .with_focus_token(SemanticToken::OnSurface)
                        .with_pressed_token(SemanticToken::OnSurface)
                }
            };
            let row = commands
                .spawn((
                    UiMenuItem,
                    Md3RippleState {
                        base_token: SemanticToken::Surface,
                        base_alpha: 0.0,
                        state_layer_token: SemanticToken::OnSurface,
                        ..Md3RippleState::new(SemanticToken::Surface)
                    }
                    .with_corner_radii_array([0.0; 4]),
                    Md3StateLayerFade::default(),
                    row_stacked,
                    Md3MenuItemIndex(index),
                    Md3MenuItemFade {
                        index,
                        base_alpha: if item_disabled {
                            disabled_row_alpha
                        } else {
                            1.0
                        },
                    },
                    PickingInteraction::default(),
                    Md3TouchGestureState::default(),
                    Md3InteractionState {
                        disabled: item_disabled,
                        selected: item.selected,
                        ..Md3InteractionState::new()
                    },
                    item_a11y,
                    ChildOf(entity),
                    Node {
                        width: Val::Percent(100.0),
                        min_height: if item_height_auto {
                            Val::Auto
                        } else {
                            Val::Px(row_height_dp)
                        },
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(12.0),
                        // Dropdown entries without a leading icon carry a
                        // 4 dp input-start gap on top of the 12 dp entry
                        // padding, aligning the label with the trigger text
                        // (`dropdown_menu.dart:65-67,921-926,1035-1043`).
                        // That gap is dropdown-only: popup-menu items sit
                        // at the plain 12 dp entry padding (their text
                        // measured 4 dp right of Flutter's when the 16 dp
                        // base leaked into PopupMenu panels).
                        // WP-11/M14: horizontal paddings follow Flutter's
                        // `_scaledPadding` (`menu_anchor.dart:4196-4225`)
                        // via the foundation function: theme density term,
                        // 8 dp floor, 1x/2x/3x text-scale interpolation.
                        padding: UiRect {
                            left: Val::Px(scaled_menu_padding_dp(
                                if popup_anchor
                                    && item.leading_icon.is_none()
                                    && matches!(
                                        kind,
                                        Md3MenuKind::Dropdown | Md3MenuKind::DropdownMenu
                                    )
                                {
                                    16.0
                                } else {
                                    12.0
                                },
                                density_horizontal,
                                effective_text_scale,
                            )),
                            right: Val::Px(scaled_menu_padding_dp(
                                12.0,
                                density_horizontal,
                                effective_text_scale,
                            )),
                            ..UiRect::default()
                        },
                        ..Node::default()
                    },
                    BackgroundColor(if highlighted {
                        highlight_color
                    } else {
                        Color::NONE
                    }),
                ))
                .id();

            // Disabled rows are not tab stops and carry no focus ring; every
            // row tracks pointer contact for long-press (and tap-slop) purposes.
            if !item_disabled {
                commands
                    .entity(row)
                    .insert((TabIndex(0), Md3FocusRing::new()));
            }
            commands.entity(row).observe(track_md3_pointer_press);
            commands.entity(row).observe(track_md3_pointer_move);
            if item_disabled {
                commands
                    .entity(row)
                    .insert((InteractionDisabled, Md3Disabled));
            }
            commands.entity(row).observe(on_menu_dismissed);
            // WP-21-3/M1: directional-arrow submenu entry/exit off the
            // focused-input channel (see `on_menu_row_focused_key`).
            commands.entity(row).observe(on_menu_row_focused_key);

            // F37+WP-27-2/F35: hovering a submenu entry opens its panel
            // beside the row (Flutter `SubmenuButton` hover behaviour);
            // activation takes the same path through `on_menu_event`.
            // A positive `hoverOpenDelay` arms the row's hover timer
            // instead of opening immediately, and leaving the row
            // cancels it (see `menu_submenu`).
            if item.has_children() {
                commands.entity(row).observe(on_submenu_row_pointer_over);
                commands.entity(row).observe(on_submenu_row_pointer_out);
            }

            // Disabled entries render their label with `onSurface` at 38 %
            // (`menu_item_button.dart` / M3 disabled content token). The colour
            // is set directly because the theme bindings cannot carry alpha.
            let label_color = if item_disabled {
                disabled_row_color
            } else {
                scheme.color(SemanticToken::OnSurface)
            };
            let icon_color = if item_disabled {
                disabled_row_color
            } else {
                scheme.color(SemanticToken::OnSurfaceVariant)
            };

            // `MenuItemButton.leadingIcon` is a 24 dp icon in
            // `onSurfaceVariant` (`menu_defaults_m3.g.dart:99-121`).
            if let Some(name) = item.leading_icon.as_deref() {
                let icon = Md3IconId::Custom(name.to_owned());
                let glyph = material_symbol_glyph(&icon);
                let mut icon_entity = commands.spawn((
                    Md3ButtonIcon { icon },
                    Text::new(glyph),
                    TextFont {
                        font_size: FontSize::Px(24.0),
                        ..TextFont::default()
                    },
                    TextColor(icon_color),
                    bevy::text::TextLayout::justify(bevy::text::Justify::Center),
                    Pickable::IGNORE,
                    ChildOf(row),
                ));
                if !item_disabled {
                    icon_entity.insert(ThemeTextColor::new(SemanticToken::OnSurfaceVariant));
                }
            }

            let mut label = commands.spawn((
                Text::new(item.label.clone()),
                TextFont {
                    font_size: FontSize::Px(label_style.size_sp),
                    weight: label_style.font_weight(),
                    ..TextFont::default()
                },
                bevy::text::LetterSpacing::Px(label_style.tracking_sp),
                bevy::text::LineHeight::Px(label_style.line_height_sp),
                TextColor(label_color),
                Node {
                    flex_grow: 1.0,
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(row),
            ));
            if !item_disabled {
                label.insert(ThemeTextColor::new(SemanticToken::OnSurface));
            }

            if let Some(shortcut) = item.shortcut.as_deref() {
                let mut shortcut_entity = commands.spawn((
                    Text::new(shortcut),
                    TextFont {
                        font_size: FontSize::Px(theme.scaled_sp(12.0)),
                        ..TextFont::default()
                    },
                    TextColor(icon_color),
                    Pickable::IGNORE,
                    ChildOf(row),
                ));
                if !item_disabled {
                    shortcut_entity.insert(ThemeTextColor::new(SemanticToken::OnSurfaceVariant));
                }
            }

            // `MenuItemButton.trailingIcon`; submenu entries fall back to
            // Flutter `SubmenuButton`'s directional chevron (`arrow_right`
            // mirrored under RTL, `menu_anchor.dart:2111-2125`).
            let trailing = item
                .trailing_icon
                .clone()
                .or_else(|| item.submenu.then(|| "chevron_right".to_owned()));
            if let Some(name) = trailing {
                let icon = if name == "chevron_right" || name == "chevron_left" {
                    match theme.direction {
                        LayoutDirection::Rtl => Md3IconId::ChevronLeft,
                        LayoutDirection::Ltr => Md3IconId::ChevronRight,
                    }
                } else {
                    Md3IconId::Custom(name)
                };
                let glyph = material_symbol_glyph(&icon);
                let mut icon_entity = commands.spawn((
                    Md3ButtonIcon { icon },
                    Text::new(glyph),
                    TextFont {
                        font_size: FontSize::Px(24.0),
                        ..TextFont::default()
                    },
                    TextColor(icon_color),
                    bevy::text::TextLayout::justify(bevy::text::Justify::Center),
                    Pickable::IGNORE,
                    ChildOf(row),
                ));
                if !item_disabled {
                    icon_entity.insert(ThemeTextColor::new(SemanticToken::OnSurfaceVariant));
                }
            }

            if item.divider_after {
                // F35: 16 dp divider box with the hairline centred
                // (`popup_menu.dart:44,115`).
                let divider = commands
                    .spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(MENU_DIVIDER_HEIGHT_DP),
                            flex_direction: FlexDirection::Column,
                            justify_content: bevy::ui::JustifyContent::Center,
                            flex_shrink: 0.0,
                            ..Node::default()
                        },
                        Pickable::IGNORE,
                        ChildOf(entity),
                    ))
                    .id();
                commands.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(1.0),
                        flex_shrink: 0.0,
                        ..Node::default()
                    },
                    BackgroundColor(scheme.color(SemanticToken::OutlineVariant)),
                    ThemeBackgroundColor::new(SemanticToken::OutlineVariant),
                    Pickable::IGNORE,
                    ChildOf(divider),
                ));
            }
        }

        // WP-26-11/MAT-01: the effective `MenuStyle.shadowColor`
        // binds through the elevation shadow channel on the panel.
        if let Some(shadow_color) = anchor_style.as_ref().and_then(|style| style.shadow_color) {
            commands
                .entity(entity)
                .insert(ThemeShadowColor::new(shadow_color));
        }

        // WP-24-9/SCROLL-02: material overscroll glow on the panel
        // root, spawned last like other overlays.
        bevy_ui_foundation::scroll::spawn_overscroll_indicator(
            commands,
            entity,
            ScrollAxis::Vertical,
            crate::material_overscroll_indicator(theme),
        );

        let menu_entity = entity;
        commands.entity(entity).observe(on_menu_dismissed);
        commands.entity(entity).observe(
            move |event: On<MenuEvent>,
                  menus: Query<&mut Md3MenuState>,
                  rows: Query<&Md3MenuItemIndex>,
                  panels: Query<(Entity, &Md3SubmenuPanel)>,
                  parents: Query<&ChildOf>,
                  theme: Option<Res<Md3Theme>>,
                  focus: Option<ResMut<InputFocus>>,
                  commands: Commands| {
                on_menu_event(
                    event,
                    menu_entity,
                    menus,
                    rows,
                    panels,
                    parents,
                    theme,
                    focus,
                    commands,
                );
            },
        );

        entity
    }
}

/// Spawns a menu and returns its entity.
#[must_use]
pub fn md_menu(commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
    Md3Menu::new().spawn(commands, parent, theme)
}
