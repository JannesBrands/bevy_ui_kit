//! Spawning of destination items, icons, scrims, and drawer edge strips.

use super::animation::{
    Md3DestinationSelectionAnimation, NAVIGATION_BAR_SELECTION_DURATION_SECS,
    NAVIGATION_RAIL_DESTINATION_DURATION_SECS,
};
use super::model::{
    Md3NavigationBadge, Md3NavigationDestination, Md3NavigationDrawerEdgeStrip, Md3NavigationIcon,
    Md3NavigationIndicator, Md3NavigationIndicatorStyle, Md3NavigationItem, Md3NavigationLabel,
    Md3NavigationLabelBehavior, Md3NavigationRailIndicator, Md3NavigationScrim, Md3TabsVariant,
    NAVIGATION_BAR_LABEL_GAP_DP, NAVIGATION_ITEM_HEIGHT_DP,
    NAVIGATION_RAIL_COLLAPSED_LABEL_DESTINATION_HEIGHT_DP, NAVIGATION_RAIL_COLLAPSED_WIDTH_DP,
    NAVIGATION_RAIL_DESTINATION_HEIGHT_DP, tab_position_description,
};
use super::systems::on_navigation_item_dismissed;
use super::tooltip::{
    Md3NavigationBarTooltip, Md3NavigationBarTooltipText, on_navigation_bar_tooltip_pointer_move,
    on_navigation_bar_tooltip_pointer_press,
};
use super::visuals::{
    on_drawer_edge_strip_pointer_drag, on_drawer_edge_strip_pointer_drag_end,
    on_drawer_pointer_drag_end, on_navigation_item_activated, on_navigation_scrim_activated,
    on_navigation_scrim_request_close,
};
use crate::components::actions::buttons::md3_icon_glyph;
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::assets::Md3ButtonIcon;
use crate::core::assets::Md3IconId;
use crate::core::states::{Md3Disabled, Md3Selected};
use crate::foundations::color::SemanticToken;
use crate::foundations::safe_area_sync::Md3SafeAreaPolicy;
use crate::foundations::state_layer::{disabled_color, disabled_color_for, srgb_matched_alpha};
use crate::foundations::state_property::Md3StateProperty;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeColorAlpha, ThemeTextColor};
use crate::foundations::typography::{ThemeTypography, TypeScaleToken};
use bevy::color::{Alpha, Color};
use bevy::ecs::children;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::system::Commands;
use bevy::ecs::system::EntityCommands;
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::text::{FontSize, TextColor, TextFont, TextLayout};
use bevy::ui::auto_directional_navigation::AutoDirectionalNavigation;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, CornerRadius, Display, FlexDirection,
    InteractionDisabled, JustifyContent, Node, PositionType, UiRect, Val, ZIndex, widget::Text,
};
use bevy::ui_widgets::{Button as UiButton, Dialog, ModalDialog, ModalDialogBarrier};
use bevy_ui_foundation::{TapSlopGuard, TapSlopTracker, TextScaler};

/// Which surface owns one rendered destination, for its state overlay.
///
/// Flutter resolves the bar and rail destination overlays differently
/// (`_IndicatorInkWell` in `navigation_bar.dart:645-666` falls back to the
/// theme hover/focus colours, while the rail passes explicit
/// `primary`-based splash/hover colours, `navigation_rail.dart:968-996`),
/// so the state-layer sync reads the kind off the item.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Md3DestinationOverlayKind {
    /// Navigation-bar destination.
    Bar,
    /// Collapsed or expanded navigation-rail destination.
    Rail,
    /// Navigation-drawer destination (keeps the M3 state layer).
    Drawer,
}

/// Per-item overlay configuration carried from spawn to the state-layer
/// sync: the owning surface kind and, for the bar, the resolved
/// `NavigationBarThemeData.overlayColor` property.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3DestinationOverlayStyle {
    /// Owning surface kind.
    pub(super) kind: Md3DestinationOverlayKind,
    /// Bar destination overlay property (`overlayColor`), if any.
    pub(super) overlay_color: Option<Md3StateProperty<Color>>,
}

/// Marker of the state-overlay node painted over one indicator pill.
///
/// The node is the pill's first child, sized to the full (unscaled)
/// indicator rect and centred on the pill, so the hover/focus/press
/// overlay covers the scaled pill and the ring around it exactly like
/// Flutter's `InkResponse` highlight rect (`getRectCallback`,
/// `navigation_bar.dart:658-665`, `navigation_rail.dart:1037-1055`),
/// while the icon above it stays untinted.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Md3DestinationOverlay;

/// Layout used by a rendered destination item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Md3DestinationLayout {
    /// Navigation-bar item with a pill indicator.
    Bar,
    /// Collapsed rail item with an icon-only indicator.
    RailCollapsed,
    /// Expanded rail item with an icon and a visible label.
    RailExpanded,
    /// Full-width drawer item with a pill-shaped active background.
    Drawer,
}

/// Icon pair of one navigation destination glyph node.
///
/// Installed only when a destination declares
/// [`Md3NavigationDestination::selected_icon`], so the ordinary single-glyph
/// path stays untouched.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub(super) struct Md3NavigationIconSelection {
    /// Glyph shown while the destination is unselected.
    pub(super) unselected: Md3IconId,
    /// Glyph shown while the destination is selected.
    pub(super) selected: Option<Md3IconId>,
}

/// Primary/secondary style of one rendered tab.
///
/// The hover state layer resolves different overlay roles per variant
/// (`_TabsPrimaryDefaultsM3` vs `_TabsSecondaryDefaultsM3` in
/// `material/tabs.dart`), so each tab carries its strip's variant.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Md3TabVariant(pub(super) Md3TabsVariant);

pub(super) use super::options::Md3DestinationOptions;

/// Spawns the formatted badge pill for a destination (WP-2, N-35).
///
/// The pill is 16 dp high with a 16 dp minimum width, full radius, an `error`
/// background, and centred `onError` text. `placement` positions it: an
/// absolute overlay on the icon container, or a trailing inline pill in a
/// drawer row.
///
/// The label is a child because a text node has no layout of its own: it
/// neither centres its text nor grows with it.
fn spawn_badge_node(
    parent: &mut ChildSpawnerCommands<'_>,
    destination: &Md3NavigationDestination,
    theme: &Md3Theme,
    placement: Node,
) {
    let Some(badge) = destination.badge_text() else {
        return;
    };
    let scheme = theme.color_scheme();
    parent.spawn((
        Md3NavigationBadge,
        Pickable::IGNORE,
        BackgroundColor(scheme.color(SemanticToken::Error)),
        ThemeBackgroundColor::new(SemanticToken::Error),
        Node {
            min_width: Val::Px(16.0),
            height: Val::Px(16.0),
            padding: UiRect::horizontal(Val::Px(4.0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border_radius: BorderRadius::all(Val::Px(8.0)),
            ..placement
        },
        children![(
            // Badge text scale is clamped at spawn (md-adaptive WP-3):
            // Flutter badges do not grow past 1.3×.
            TextScaler::clamped_max(1.3),
            Pickable::IGNORE,
            Text::new(badge),
            TextFont {
                font_size: FontSize::Px(11.0 * theme.effective_text_scale().clamp(0.0, 1.3)),
                ..Default::default()
            },
            TextLayout::no_wrap(),
            TextColor(scheme.color(SemanticToken::OnError)),
            ThemeTextColor::new(SemanticToken::OnError),
        )],
    ));
}

/// Absolute badge overlay at the top-end corner of its (relative) parent
/// container — the indicator pill, or the icon wrapper when no pill paints.
fn spawn_badge_overlay(
    parent: &mut ChildSpawnerCommands<'_>,
    destination: &Md3NavigationDestination,
    theme: &Md3Theme,
) {
    let (left, right) = if theme.direction.is_rtl() {
        (Val::Px(0.0), Val::Auto)
    } else {
        (Val::Auto, Val::Px(0.0))
    };
    spawn_badge_node(
        parent,
        destination,
        theme,
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(0.0),
            left,
            right,
            ..Default::default()
        },
    );
}

/// Reparents a destination's custom content entity under `parent`'s target.
///
/// The target is the pill, wrapper, or drawer row that hosts the icon slot
/// (md-nav WP-13, NAV-F4). This is a no-op when [`Md3NavigationDestination`]
/// carries no custom widget, so callers branch on
/// [`Md3NavigationDestination::has_custom`] first and only fall back to the
/// glyph spawn when this returns without placing anything.
///
/// The host entity keeps its own `Node`. The pill/wrapper/item that receives
/// it already centres its content (`AlignItems::Center` /
/// `JustifyContent::Center`, `Overflow::visible` by default), so an oversized
/// custom widget paints past the pill instead of being clipped by a wrapper
/// we do not spawn.
fn spawn_destination_custom(
    parent: &mut ChildSpawnerCommands<'_>,
    destination: &Md3NavigationDestination,
) {
    if let Some(custom) = destination.custom_widget {
        let host = parent.target_entity();
        parent.commands().entity(custom).insert(ChildOf(host));
    }
}

/// Custom content or the ordinary icon glyph, whichever the destination
/// declares; badge overlays are the caller's job.
#[allow(
    clippy::too_many_arguments,
    reason = "mirrors spawn_destination_icon plus the custom branch"
)]
fn spawn_destination_content(
    parent: &mut ChildSpawnerCommands<'_>,
    destination: &Md3NavigationDestination,
    selected: bool,
    token: Option<SemanticToken>,
    color: Color,
    theme: &Md3Theme,
) {
    if destination.has_custom() {
        spawn_destination_custom(parent, destination);
    } else {
        spawn_destination_icon(parent, destination, selected, token, color, theme);
    }
}

/// Icon (or custom content) wrapped in a relative container carrying
/// the badge overlay, for layouts without an indicator pill to host
/// the badge.
#[allow(
    clippy::too_many_arguments,
    reason = "mirrors spawn_destination_icon plus the destination badge"
)]
fn spawn_icon_with_badge_overlay(
    parent: &mut ChildSpawnerCommands<'_>,
    destination: &Md3NavigationDestination,
    selected: bool,
    token: Option<SemanticToken>,
    color: Color,
    theme: &Md3Theme,
) {
    let mut wrapper = parent.spawn(Node {
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..Default::default()
    });
    wrapper.with_children(|container| {
        spawn_destination_content(container, destination, selected, token, color, theme);
        spawn_badge_overlay(container, destination, theme);
    });
}

/// Spawns the state-overlay node over one indicator pill (see
/// [`Md3DestinationOverlay`]): absolute, full indicator size, centred on
/// the pill's centre, so it covers the pill at every animation scale
/// (the pill node itself shrinks while its selection animates).
fn spawn_destination_overlay(
    parent: &mut ChildSpawnerCommands<'_>,
    width_dp: f32,
    height_dp: f32,
    corner_radius_dp: f32,
) -> Entity {
    parent
        .spawn((
            Md3DestinationOverlay,
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(width_dp),
                height: Val::Px(height_dp),
                left: Val::Percent(50.0),
                top: Val::Px(0.0),
                margin: UiRect::left(Val::Px(-width_dp / 2.0)),
                border_radius: BorderRadius::all(Val::Px(corner_radius_dp)),
                ..Default::default()
            },
            BackgroundColor(Color::NONE),
        ))
        .id()
}

/// Spawns one destination item and installs its selection observer.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive spawn of the widget subtree and its observers"
)]
pub(super) fn spawn_destination_item(
    parent: &mut ChildSpawnerCommands<'_>,
    index: usize,
    destination: &Md3NavigationDestination,
    selected: bool,
    layout: Md3DestinationLayout,
    options: Md3DestinationOptions,
    theme: &Md3Theme,
) -> Entity {
    let scheme = theme.color_scheme();
    let show_label = options.label_behavior != Md3NavigationLabelBehavior::AlwaysHide;
    let node = match layout {
        Md3DestinationLayout::Bar => Node {
            // Flutter `Expanded` (`navigation_bar.dart:301-329`): a tight
            // equal share of the bar width. The zero basis (and zero
            // minimum width) keeps the share independent of the animated
            // pill's layout width — in Flutter the pill scale is a
            // paint-time `Transform` (`navigation_bar.dart:851-856`), so
            // a growing/shrinking pill never reflows its siblings.
            flex_grow: 1.0,
            flex_basis: Val::Percent(0.0),
            min_width: Val::Px(0.0),
            min_height: Val::Px(72.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(NAVIGATION_BAR_LABEL_GAP_DP),
            ..Default::default()
        },
        Md3DestinationLayout::RailCollapsed => Node {
            // Flutter `_RailDestination` (`navigation_rail.dart:740-768`):
            // the destination spans the full `minWidth` (80 dp); without
            // a visible label it pitches 44 dp (6 + 32 + 6), with one it
            // grows to the icon + gap + label + bottom-spacing stack.
            width: Val::Px(NAVIGATION_RAIL_COLLAPSED_WIDTH_DP),
            min_height: Val::Px(if options.rail_label_type.shows_label(selected) {
                NAVIGATION_RAIL_COLLAPSED_LABEL_DESTINATION_HEIGHT_DP
            } else {
                NAVIGATION_RAIL_DESTINATION_HEIGHT_DP
            }),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(4.0),
            ..Default::default()
        },
        Md3DestinationLayout::RailExpanded => Node {
            width: Val::Percent(100.0),
            // Flutter's extended destination is the same 44 dp icon part
            // (`navigation_rail.dart:749-768`) with the label beside it.
            min_height: Val::Px(NAVIGATION_RAIL_DESTINATION_HEIGHT_DP),
            // WP-3 (N-09): the expanded row mirrors in RTL (label on the
            // start side of the icon); the symmetric 12 dp padding is its
            // own mirror image.
            flex_direction: if theme.direction.is_rtl() {
                FlexDirection::RowReverse
            } else {
                FlexDirection::Row
            },
            align_items: AlignItems::Center,
            justify_content: JustifyContent::FlexStart,
            column_gap: Val::Px(12.0),
            padding: UiRect::axes(Val::Px(12.0), Val::Px(4.0)),
            ..Default::default()
        },
        Md3DestinationLayout::Drawer => Node {
            // WP-31/NAV-01: `indicatorSize`/`tileHeight` theme slots —
            // the drawer row is its own indicator pill.
            width: valid_positive_dp(options.indicator_width_dp)
                .map_or(Val::Percent(100.0), Val::Px),
            min_height: Val::Px(
                valid_positive_dp(options.indicator_height_dp)
                    .or_else(|| valid_positive_dp(options.tile_height_dp))
                    .unwrap_or(NAVIGATION_ITEM_HEIGHT_DP),
            ),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::FlexStart,
            column_gap: Val::Px(12.0),
            padding: UiRect::axes(Val::Px(16.0), Val::Px(4.0)),
            border_radius: BorderRadius::all(Val::Px(indicator_radius_dp(
                options.indicator_shape,
                28.0,
            ))),
            ..Default::default()
        },
    };

    let disabled = destination.disabled;
    // Drawer items paint their selection through the scaled pill child
    // (see the Drawer content branch below); the item root itself stays
    // transparent in every layout.
    let root_background = Color::NONE;

    // WP-2 (N-27): bar destinations are tabs (`tabBar`/`tab` in Flutter,
    // `navigation_bar.dart:293-306`); rail and drawer destinations keep
    // button semantics. The description carries the tooltip when set
    // (F-12, falling back to the label itself as the accessible name),
    // otherwise the localised tab position for bar items.
    let is_bar = layout == Md3DestinationLayout::Bar;
    let role = if is_bar {
        Md3A11yRole::Tab
    } else {
        Md3A11yRole::Button
    };
    let mut a11y = Md3A11yMeta::new(role).with_label(destination.label.clone());
    if let Some(tooltip) = &destination.tooltip {
        a11y = a11y.with_description(tooltip.clone());
    } else if is_bar && options.total > 0 {
        a11y = a11y.with_description(tab_position_description(
            &theme.locale,
            index,
            options.total,
        ));
    }
    if selected {
        a11y = a11y.with_selected();
    }
    if disabled {
        a11y = a11y.with_disabled();
    }

    let mut item = parent.spawn((
        UiButton,
        PickingInteraction::default(),
        destination.clone(),
        Md3NavigationItem { index },
        TabIndex(0),
        Md3FocusRing::new(),
        a11y,
        node,
        BackgroundColor(root_background),
        TapSlopGuard,
        TapSlopTracker::default(),
    ));
    item.observe(on_navigation_item_activated);
    item.observe(on_navigation_item_dismissed);
    if layout == Md3DestinationLayout::Drawer {
        // The stock `Button` observer consumes `PointerDragEnd` on the item
        // (`propagate(false)`), so a drawer drag that started on a
        // destination would never finish and the panel would freeze
        // mid-motion. Re-observe at the item level (the carousel pattern);
        // the handler resolves the drawer through its ancestors.
        item.observe(on_drawer_pointer_drag_end);
    }
    if selected {
        item.insert(Md3Selected);
    }
    // WP-25-4 (NAV-14): enabled destinations join the foundation
    // directional feed (WP-22-9/F-08, `AutoDirectionalNavigation`) so
    // arrow keys step between bar/rail/drawer destinations
    // geometrically (`FocusNode.focusInDirection`,
    // `focus_manager.dart:1256`); a disabled destination is never an
    // arrow target, mirroring the enabled-only marker on action
    // surfaces (`buttons/surface.rs`). The Md3 traversal pass consumes
    // the fed edges first and records the press as stopped, so exactly
    // one step happens per key press.
    if !disabled {
        item.insert(AutoDirectionalNavigation::default());
    }
    // Bar, rail, and drawer destinations own a selection controller
    // (500 ms bar/drawer, 200 ms rail) that the surface system advances
    // from its current value. WP-10 (N-22): drawer items animate over
    // 500 ms like Flutter's drawer destinations instead of snapping;
    // the surface sync paints the scaled pill child behind the row.
    let selection_animation = match layout {
        Md3DestinationLayout::Bar => Some(Md3DestinationSelectionAnimation::settled(
            selected,
            NAVIGATION_BAR_SELECTION_DURATION_SECS,
            64.0,
            disabled,
        )),
        Md3DestinationLayout::RailCollapsed | Md3DestinationLayout::RailExpanded => {
            Some(Md3DestinationSelectionAnimation::settled(
                selected,
                NAVIGATION_RAIL_DESTINATION_DURATION_SECS,
                56.0,
                disabled,
            ))
        }
        Md3DestinationLayout::Drawer => Some(Md3DestinationSelectionAnimation::settled(
            selected,
            NAVIGATION_BAR_SELECTION_DURATION_SECS,
            0.0,
            disabled,
        )),
    };
    if let Some(animation) = selection_animation {
        item.insert(animation);
    }
    item.insert(Md3DestinationOverlayStyle {
        kind: match layout {
            Md3DestinationLayout::Bar => Md3DestinationOverlayKind::Bar,
            Md3DestinationLayout::RailCollapsed | Md3DestinationLayout::RailExpanded => {
                Md3DestinationOverlayKind::Rail
            }
            Md3DestinationLayout::Drawer => Md3DestinationOverlayKind::Drawer,
        },
        overlay_color: options.overlay_color,
    });
    // Flutter wraps bar destinations (only) in a tooltip whose message is
    // `tooltip ?? label` (`navigation_bar.dart:619-620`); an empty message
    // installs nothing. The runtime spawns the shared surface lazily, so
    // no tooltip entity exists while none is shown.
    if layout == Md3DestinationLayout::Bar {
        let text = destination
            .tooltip
            .clone()
            .unwrap_or_else(|| destination.label.clone());
        if !text.is_empty() {
            item.insert((
                Md3NavigationBarTooltipText(text.into()),
                Md3NavigationBarTooltip::new(),
            ));
            item.observe(on_navigation_bar_tooltip_pointer_press);
            item.observe(on_navigation_bar_tooltip_pointer_move);
        }
    }
    if disabled {
        item.insert((InteractionDisabled, Md3Disabled));
    }
    // Drawer items carry their indicator on the scaled pill child
    // spawned in the content branch below (Flutter's
    // `NavigationIndicator`, `navigation_bar.dart:845-880`), not on the
    // item root.
    let owner = item.id();

    let icon_token = if selected {
        SemanticToken::OnSecondaryContainer
    } else {
        SemanticToken::OnSurfaceVariant
    };
    let label_token = match (selected, layout) {
        (true, Md3DestinationLayout::Drawer) => SemanticToken::OnSecondaryContainer,
        (true, _) => SemanticToken::OnSurface,
        (false, _) => SemanticToken::OnSurfaceVariant,
    };
    // WP-26-11/MAT-01 + WP-31/NAV-01: themed item colours override
    // both tokens (the specific icon/label theme slots win over the
    // legacy combined item colour); the disabled dimming below still
    // wins. `selected_item_color` is only ever set for the bar layout,
    // so resolving it for every layout changes nothing there.
    let (icon_token, label_token) = {
        let icon_override = if selected {
            options.selected_icon_color.or(options.selected_item_color)
        } else {
            options
                .unselected_icon_color
                .or(options.unselected_item_color)
        };
        let label_override = if selected {
            options.selected_label_color.or(options.selected_item_color)
        } else {
            options
                .unselected_label_color
                .or(options.unselected_item_color)
        };
        (
            icon_override.unwrap_or(icon_token),
            label_override.unwrap_or(label_token),
        )
    };
    // Disabled destinations dim icon and label to 38 % of a layout role:
    // `onSurfaceVariant` for bar/drawer
    // (`navigation_bar_defaults_m3.g.dart:37,57`,
    // `navigation_drawer_defaults_m3.g.dart:41,55`), but `onSurface` in
    // the rail (WP-4, N-38; `navigation_rail.dart:716-726`). WP-29-1
    // (NAV-12): keep the role bound with `ThemeTextColor(...).with_alpha(<solved 38 %>)`
    // instead of freezing a static colour, so a host `text_theme` /
    // `typography` slot colour cannot overwrite the 38 % dim and runtime
    // theme switches re-resolve it (`navigation_bar.dart:1453-1454`).
    let disabled_role = match layout {
        Md3DestinationLayout::RailCollapsed | Md3DestinationLayout::RailExpanded => {
            SemanticToken::OnSurface
        }
        Md3DestinationLayout::Bar | Md3DestinationLayout::Drawer => SemanticToken::OnSurfaceVariant,
    };
    let disabled_ink = disabled_color_for(&scheme, scheme.color(disabled_role), 0.38);
    // The solved 38 % alpha for the `ThemeColorAlpha` bindings below:
    // binding the nominal 0.38 would paint paler in Bevy's linear
    // blend than Flutter's sRGB blend of the disabled role.
    let disabled_alpha = srgb_matched_alpha(scheme.color(disabled_role), scheme.surface, 0.38);
    let icon_color = if disabled {
        disabled_ink
    } else {
        scheme.color(icon_token)
    };
    let label_color = if disabled {
        disabled_ink
    } else {
        scheme.color(label_token)
    };
    let icon_theme_token = Some(if disabled { disabled_role } else { icon_token });
    let label_theme_token = Some(if disabled { disabled_role } else { label_token });

    // The indicator overlay node (when the layout spawns one) doubles as
    // the splash paint target below: Flutter clips the destination
    // splash/highlight to the indicator rect (`rectCallback`,
    // `navigation_bar.dart:658-665`, `navigation_rail.dart:1037-1055`),
    // which is exactly this node's rect.
    let mut splash_overlay: Option<(Entity, f32)> = None;
    let splash_overlay = &mut splash_overlay;
    item.with_children(|content| {
        match layout {
            Md3DestinationLayout::Bar | Md3DestinationLayout::RailCollapsed => {
                let (default_width, default_height) = match layout {
                    Md3DestinationLayout::Bar => (64.0, 32.0),
                    Md3DestinationLayout::RailCollapsed => (56.0, 32.0),
                    Md3DestinationLayout::RailExpanded | Md3DestinationLayout::Drawer => (0.0, 0.0),
                };
                // WP-31/NAV-01: themed indicator size/shape win per axis.
                let indicator_width =
                    valid_positive_dp(options.indicator_width_dp).unwrap_or(default_width);
                let indicator_height =
                    valid_positive_dp(options.indicator_height_dp).unwrap_or(default_height);
                let indicator_background = if selected {
                    if disabled {
                        disabled_color(&scheme, 0.12)
                    } else {
                        scheme.color(options.indicator)
                    }
                } else {
                    Color::NONE
                };
                if options.use_indicator {
                    let mut indicator = content.spawn((
                        Md3NavigationIndicator { selected },
                        Md3NavigationIndicatorStyle {
                            token: options.indicator,
                            shape: options.indicator_shape,
                        },
                        Pickable::IGNORE,
                        Node {
                            width: Val::Px(indicator_width),
                            height: Val::Px(indicator_height),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border_radius: BorderRadius::all(Val::Px(indicator_radius_dp(
                                options.indicator_shape,
                                indicator_height / 2.0,
                            ))),
                            ..Default::default()
                        },
                        BackgroundColor(indicator_background),
                    ));
                    if selected {
                        if !disabled {
                            indicator.insert(ThemeBackgroundColor::new(options.indicator));
                        }
                        indicator.insert(Md3Selected);
                    }
                    // The pill is the relative container for the icon: the
                    // badge overlays its top-right corner (WP-2, N-35).
                    // Custom destinations (WP-13, NAV-F4) place their
                    // host entity where the glyph would sit, inside the
                    // same pill.
                    indicator.with_children(|pill| {
                        let overlay = spawn_destination_overlay(
                            pill,
                            indicator_width,
                            indicator_height,
                            indicator_radius_dp(options.indicator_shape, indicator_height / 2.0),
                        );
                        *splash_overlay = Some((
                            overlay,
                            indicator_radius_dp(options.indicator_shape, indicator_height / 2.0),
                        ));
                        spawn_destination_content(
                            pill,
                            destination,
                            selected,
                            icon_theme_token,
                            icon_color,
                            theme,
                        );
                        spawn_badge_overlay(pill, destination, theme);
                    });
                } else {
                    spawn_icon_with_badge_overlay(
                        content,
                        destination,
                        selected,
                        icon_theme_token,
                        icon_color,
                        theme,
                    );
                }
            }
            // Flutter's extended rail and the drawer put the icon directly on
            // the row; the extended rail still wraps it in a circular
            // `secondaryContainer` indicator when `useIndicator` is enabled
            // (the M3 default, `navigation_rail.dart` › `_RailDestination`).
            Md3DestinationLayout::RailExpanded => {
                let indicator_background = if selected {
                    if disabled {
                        disabled_color(&scheme, 0.12)
                    } else {
                        scheme.color(options.indicator)
                    }
                } else {
                    Color::NONE
                };
                if options.use_indicator {
                    let indicator_width =
                        valid_positive_dp(options.indicator_width_dp).unwrap_or(56.0);
                    let indicator_height =
                        valid_positive_dp(options.indicator_height_dp).unwrap_or(32.0);
                    let mut indicator = content.spawn((
                        Md3NavigationRailIndicator { selected },
                        Md3NavigationIndicatorStyle {
                            token: options.indicator,
                            shape: options.indicator_shape,
                        },
                        Pickable::IGNORE,
                        Node {
                            width: Val::Px(indicator_width),
                            height: Val::Px(indicator_height),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border_radius: BorderRadius::all(Val::Px(indicator_radius_dp(
                                options.indicator_shape,
                                16.0,
                            ))),
                            ..Default::default()
                        },
                        BackgroundColor(indicator_background),
                    ));
                    if selected {
                        if !disabled {
                            indicator.insert(ThemeBackgroundColor::new(options.indicator));
                        }
                        indicator.insert(Md3Selected);
                    }
                    indicator.with_children(|pill| {
                        let overlay = spawn_destination_overlay(
                            pill,
                            indicator_width,
                            indicator_height,
                            indicator_radius_dp(options.indicator_shape, 16.0),
                        );
                        *splash_overlay =
                            Some((overlay, indicator_radius_dp(options.indicator_shape, 16.0)));
                        spawn_destination_content(
                            pill,
                            destination,
                            selected,
                            icon_theme_token,
                            icon_color,
                            theme,
                        );
                        spawn_badge_overlay(pill, destination, theme);
                    });
                } else {
                    spawn_icon_with_badge_overlay(
                        content,
                        destination,
                        selected,
                        icon_theme_token,
                        icon_color,
                        theme,
                    );
                }
            }
            Md3DestinationLayout::Drawer => {
                let pill_background = if selected {
                    if disabled {
                        disabled_color(&scheme, 0.12)
                    } else {
                        scheme.color(options.indicator)
                    }
                } else {
                    Color::NONE
                };
                let pill_overlay = super::drawer_pill::spawn_drawer_pill(
                    content,
                    selected,
                    disabled,
                    options.indicator,
                    options.indicator_shape,
                    indicator_radius_dp(options.indicator_shape, 28.0),
                    pill_background,
                );
                *splash_overlay = Some((
                    pill_overlay,
                    indicator_radius_dp(options.indicator_shape, 28.0),
                ));
                // WP-13 (NAV-F4): custom content takes the icon slot of
                // the row; the ordinary glyph spawns only when no custom
                // widget is set.
                spawn_destination_content(
                    content,
                    destination,
                    selected,
                    icon_theme_token,
                    icon_color,
                    theme,
                );
            }
        }

        // WP-13 (NAV-F4): custom content replaces the visible label as
        // well as the icon glyph, and is always visible — the bar/rail
        // label behaviours below never apply to it. The label string
        // still feeds the item root's accessibility name above. Runtime
        // syncs guard on the (now absent) label/icon markers, so a
        // custom destination repaints its pill and selection without a
        // label node to fade (see `systems`/`visuals`).
        if show_label && !destination.has_custom() {
            let display = match layout {
                // Labels exist in both rail layouts so a runtime
                // expand/collapse only flips `Display` instead of rebuilding
                // the destination tree.
                Md3DestinationLayout::RailCollapsed
                    if options.rail_label_type.shows_label(selected) =>
                {
                    Display::Flex
                }
                Md3DestinationLayout::RailCollapsed => Display::None,
                // Navigation-bar labels stay laid out in every mode; the
                // `onlyShowSelected` fade drives their opacity instead of a
                // `Display` flip, like Flutter's `FadeTransition`
                // (`navigation_bar.dart:934,971`).
                Md3DestinationLayout::Bar => Display::Flex,
                _ if !options.label_behavior.shows_label(selected) => Display::None,
                _ => Display::Flex,
            };
            // WP-31/NAV-01: per-state rail label scales win over the
            // single bar/drawer label style, which wins over the
            // layout default.
            let state_label_style = if selected {
                options.selected_label_style
            } else {
                options.unselected_label_style
            };
            let typography = state_label_style
                .or(options.label_style)
                .unwrap_or_else(|| label_typography(layout));
            let mut label = content.spawn((
                Md3NavigationLabel,
                // Fixed-height bar/rail surfaces clamp label scaling at
                // 1.3 (Flutter `navigation_bar.dart:31`); the component
                // keeps the clamp across runtime theme-scale changes.
                TextScaler::clamped_max(1.3),
                Text::new(destination.label.clone()),
                TextFont {
                    font_size: FontSize::Px(
                        typography.style().size_sp * theme.effective_text_scale().clamp(0.0, 1.3),
                    ),
                    ..Default::default()
                },
                TextColor(label_color),
                ThemeTypography::new(typography),
                Node {
                    display,
                    // WP-31/NAV-01: themed `labelPadding` top component.
                    padding: UiRect::top(Val::Px(
                        options
                            .label_padding_dp
                            .filter(|value| value.is_finite() && *value >= 0.0)
                            .unwrap_or(0.0),
                    )),
                    ..Default::default()
                },
            ));
            if let Some(token) = label_theme_token {
                if disabled {
                    label.insert(ThemeTextColor::new(token).with_alpha(disabled_alpha));
                } else {
                    label.insert(ThemeTextColor::new(token));
                }
            }
            if layout == Md3DestinationLayout::Bar
                && options.label_behavior == Md3NavigationLabelBehavior::OnlyShowSelected
            {
                let visibility = if selected { 1.0 } else { 0.0 };
                let alpha = if disabled {
                    visibility * disabled_alpha
                } else {
                    visibility
                };
                label.insert(ThemeColorAlpha::new(alpha));
            }
        }

        // Drawer badges render as an inline pill at the end of the row
        // (Flutter's `NavigationDrawerDestination` badge placement); bar
        // and rail badges already overlay the icon above.
        if layout == Md3DestinationLayout::Drawer {
            spawn_badge_node(
                content,
                destination,
                theme,
                Node {
                    margin: UiRect::left(Val::Auto),
                    ..Default::default()
                },
            );
        }
    });

    if let Some((overlay, radius_dp)) = *splash_overlay {
        super::overlay::attach_destination_splash(
            &mut parent.commands(),
            owner,
            layout,
            overlay,
            radius_dp,
            options.overlay_color,
            scheme.color(SemanticToken::Primary),
        );
    }

    owner
}

/// Spawns the destination glyph and installs the selected-icon swap, if any.
pub(super) fn spawn_destination_icon(
    parent: &mut ChildSpawnerCommands<'_>,
    destination: &Md3NavigationDestination,
    selected: bool,
    token: Option<SemanticToken>,
    color: Color,
    theme: &Md3Theme,
) -> Entity {
    let icon = if selected {
        destination
            .selected_icon
            .as_ref()
            .unwrap_or(&destination.icon)
    } else {
        &destination.icon
    };
    // WP-27-1: the ambient icon theme size resolves the destination
    // glyph size (Flutter `IconThemeData.size`, fallback 24 dp);
    // widget-owned icon sizes elsewhere stay with their builders.
    let icon_size_dp = theme
        .icon_theme
        .map_or(24.0, |icon_theme| icon_theme.size_dp_or(24.0));
    // Flutter's `selectedIcon` is the filled counterpart codepoint
    // (`Icons.home` vs `Icons.home_outlined`); Material Symbols carries
    // both designs in one codepoint, so the filled design is `FILL 1`
    // exactly while the explicit `selected_icon` is on show — the same
    // rule `IconButton` applies (`shows_filled_selected_icon`).
    let filled = selected && destination.selected_icon.is_some();
    let entity = spawn_icon(parent, icon, icon_size_dp, filled, token, color, theme);
    if destination.disabled {
        // The binding multiplies the resolved token colour, so it
        // carries the solved alpha for that foreground over the
        // scheme surface (the nominal 0.38 would paint paler).
        let scheme = theme.color_scheme();
        let fg = token.map_or(color, |token| scheme.color(token));
        parent
            .commands()
            .entity(entity)
            .insert(ThemeColorAlpha::new(srgb_matched_alpha(
                fg,
                scheme.surface,
                0.38,
            )));
    }
    if destination.selected_icon.is_some() {
        parent
            .commands()
            .entity(entity)
            .insert(Md3NavigationIconSelection {
                unselected: destination.icon.clone(),
                selected: destination.selected_icon.clone(),
            });
    }
    entity
}

/// Returns the label typography token for a destination layout.
pub(super) const fn label_typography(layout: Md3DestinationLayout) -> TypeScaleToken {
    match layout {
        Md3DestinationLayout::Bar
        | Md3DestinationLayout::RailCollapsed
        | Md3DestinationLayout::RailExpanded => TypeScaleToken::LabelMedium,
        Md3DestinationLayout::Drawer => TypeScaleToken::LabelLarge,
    }
}

/// Spawns a Material Symbols icon text node for `icon`.
///
/// The node carries [`Md3ButtonIcon`] so apps with an icon-font system (such as
/// the gallery's `GalleryIconFont` setup) automatically apply their Material
/// Symbols font instead of Bevy's default font.
pub(super) fn spawn_icon(
    parent: &mut ChildSpawnerCommands<'_>,
    icon: &Md3IconId,
    size_sp: f32,
    filled: bool,
    token: Option<SemanticToken>,
    color: Color,
    _theme: &Md3Theme,
) -> Entity {
    let mut entity = parent.spawn((
        Md3NavigationIcon,
        Md3ButtonIcon { icon: icon.clone() },
        Pickable::IGNORE,
        Text::new(md3_icon_glyph(icon)),
        TextFont {
            // Icons never scale with the text scale (fixed 24 dp glyph
            // box); labels clamp instead — see the label spawn above.
            font_size: FontSize::Px(size_sp),
            // `FILL 1` paints the filled Material Symbols design,
            // `FILL 0` the outline (see `spawn_destination_icon`).
            font_variations: crate::components::actions::buttons::surface::icon_font_variations(
                filled,
            ),
            ..Default::default()
        },
        TextColor(color),
    ));
    if let Some(token) = token {
        entity.insert(ThemeTextColor::new(token));
    }
    entity.id()
}

/// Installs the shared modal focus trap (`Dialog` + `ModalDialog` +
/// modal `TabGroup`) on `owner` (WP-2, N-28).
///
/// Mirrors the dialog pattern the modal drawer already used: the stock
/// `ModalDialog` traps tab focus inside the panel. Modal rails share the
/// same helper so both modal surfaces trap focus identically.
pub(super) fn install_modal_trap(owner: &mut EntityCommands<'_>) {
    owner.insert((
        Dialog,
        ModalDialog,
        TabGroup {
            order: 0,
            modal: true,
        },
    ));
}

/// Installs the modal trap on `owner` from a `Commands` queue.
pub(super) fn install_modal_trap_commands(commands: &mut Commands, owner: Entity) {
    commands.entity(owner).insert((
        Dialog,
        ModalDialog,
        TabGroup {
            order: 0,
            modal: true,
        },
    ));
}

/// Spawns a modal scrim that dismisses `owner` when activated.
///
/// `dialog_role_on_scrim` keeps the `Dialog` accessibility role on the scrim
/// (modal rails). Modal drawers move the role onto the panel itself and
/// instead install the stock [`ModalDialogBarrier`] here (`modal_barrier`),
/// whose `RequestClose` requests the scrim observer translates into the
/// drawer dismissal — the dialog pattern.
pub(super) fn spawn_scrim(
    parent: &mut ChildSpawnerCommands<'_>,
    owner: Entity,
    z_index: i32,
    dialog_role_on_scrim: bool,
    modal_barrier: bool,
    alpha: f32,
    color: Color,
    theme: Option<&Md3Theme>,
) -> Entity {
    let host = parent.target_entity();
    let mut commands = parent.commands();
    spawn_scrim_commands(
        &mut commands,
        owner,
        host,
        z_index,
        dialog_role_on_scrim,
        modal_barrier,
        alpha,
        color,
        theme,
    )
}

/// Commands-based [`spawn_scrim`] for surfaces that become modal at
/// runtime (the surface sync system spawns their scrim after the fact).
pub(super) fn spawn_scrim_commands(
    commands: &mut Commands,
    owner: Entity,
    parent: Entity,
    z_index: i32,
    dialog_role_on_scrim: bool,
    modal_barrier: bool,
    alpha: f32,
    color: Color,
    theme: Option<&Md3Theme>,
) -> Entity {
    let role = if dialog_role_on_scrim {
        Md3A11yRole::Dialog
    } else {
        Md3A11yRole::Generic
    };
    let scrim_id = {
        let mut scrim = commands.spawn((
            UiButton,
            Md3NavigationScrim { owner },
            Pickable::default(),
            Md3A11yMeta::new(role).with_label(theme.map_or_else(
                || {
                    md3_builtin_label(
                        &bevy_ui_foundation::date::Locale::default(),
                        Md3BuiltInLabel::DismissNavigation,
                    )
                },
                |theme| md3_builtin_label(&theme.locale, Md3BuiltInLabel::DismissNavigation),
            )),
            ChildOf(parent),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..Default::default()
            },
            ZIndex(z_index),
            // WP-10 (N-23): configured scrim colour/alpha (drawer
            // default: black at NAVIGATION_DRAWER_SCRIM_OPACITY =
            // `Colors.black54`, md-nav WP-21-1, NAV-02); the scrim sync
            // multiplies alpha by the owner's open progress.
            BackgroundColor(color.with_alpha(alpha.clamp(0.0, 1.0))),
        ));
        if modal_barrier {
            scrim.insert(ModalDialogBarrier);
        }
        scrim.observe(on_navigation_scrim_activated);
        scrim.observe(on_navigation_scrim_request_close);
        scrim.id()
    };
    // Every modal scrim installs the shared trap on its owner, so the
    // spawn path and the runtime (`spawn_scrim_commands`) path agree
    // (WP-2, N-28).
    install_modal_trap_commands(commands, owner);
    scrim_id
}

/// Spawns a closed drawer's edge-drag strip as a sibling of `owner`.
///
/// Mirrors Flutter's dismissed `DrawerController`, which collapses to a
/// translucent detector at the docked edge (`drawer.dart:663-679`): a
/// transparent full-height strip of the configured width anchored to that edge.
///
/// The surface sync keeps it displayed and pickable only while the drawer is
/// closed, so the opening drag starts here while the panel itself is
/// `Display::None`.
pub(super) fn spawn_drawer_edge_strip(
    parent: &mut ChildSpawnerCommands<'_>,
    owner: Entity,
    enabled: bool,
    open: bool,
    rtl: bool,
    start_inset_dp: Option<f32>,
    width_dp: f32,
) -> Entity {
    // WP-10 (N-24): a zero width disables the strip outright.
    let enabled = enabled && width_dp > 0.0;
    let visible = enabled && !open;
    let (left, right) = if rtl {
        (Val::Auto, Val::Px(0.0))
    } else {
        (Val::Px(0.0), Val::Auto)
    };
    // Flutter widens the dismissed drawer's edge detector by the
    // start-side padding (`material/drawer.dart:653-661`): the
    // strip keeps its edge anchor and grows inward by the inset
    // (`extend_width`), it is not shifted away from the edge. The
    // edge-strip sync keeps `start_on_left` current when the theme
    // direction flips at runtime.
    let mut strip_policy = Md3SafeAreaPolicy::start_offset().start_on_left(!rtl);
    if let Some(inset) = start_inset_dp {
        strip_policy = strip_policy.start_inset_dp(inset);
    }
    let mut strip = parent.spawn((
        Md3NavigationDrawerEdgeStrip {
            owner,
            enabled,
            dragging: false,
        },
        strip_policy,
        if visible {
            Pickable::default()
        } else {
            Pickable::IGNORE
        },
        Node {
            position_type: PositionType::Absolute,
            left,
            right,
            top: Val::Px(0.0),
            width: Val::Px(width_dp),
            height: Val::Percent(100.0),
            display: if visible {
                Display::Flex
            } else {
                Display::None
            },
            ..Default::default()
        },
        BackgroundColor(Color::NONE),
        ZIndex(3),
    ));
    strip.observe(on_drawer_edge_strip_pointer_drag);
    strip.observe(on_drawer_edge_strip_pointer_drag_end);
    strip.id()
}

/// Queues a copy of `host`'s inner corner radius onto `child`.
///
/// The host `Node` is read when the command runs, after the host and child
/// have been spawned, so the child background nests exactly inside the host's
/// border instead of covering it with a square corner.
pub(super) fn mirror_host_inner_radius(commands: &mut Commands, host: Entity, child: Entity) {
    commands.queue(move |world: &mut bevy::ecs::world::World| {
        let Some(host_node) = world.get::<Node>(host) else {
            return;
        };
        let radius = inner_corner_radius(&host_node.border_radius, &host_node.border);
        if let Some(mut node) = world.get_mut::<Node>(child) {
            node.border_radius = radius;
        }
    });
}

/// Returns the inner corner radius of a rounded host after subtracting its
/// border widths.
///
/// Bevy clips an `Overflow::clip()` child to a rectangle
/// (`bevy_ui-0.20.1/src/layout/clipping.rs`), while Flutter clips it to the
/// ancestor's `Clip.antiAlias` rounded rect. A rail that fills a rounded host
/// therefore has to round its own background by the host's *inner* radius
/// (`outer_radius - border_width`) to keep the host border visible around the
/// corners.
///
/// Non-pixel radii (percent/auto) cannot be resolved here and fall back to
/// square corners.
pub(super) fn inner_corner_radius(radius: &BorderRadius, border: &UiRect) -> BorderRadius {
    /// Converts a length to pixels, treating every non-pixel unit as zero.
    const fn px(value: Val) -> f32 {
        match value {
            Val::Px(value) => value,
            _ => 0.0,
        }
    }
    let corner_px = |corner: CornerRadius| {
        let x = px(corner.x);
        let y = px(corner.y);
        if y > 0.0 { x.min(y) } else { x }
    };
    let left = px(border.left);
    let right = px(border.right);
    let top = px(border.top);
    let bottom = px(border.bottom);
    let corner = |radius: CornerRadius, edge_a: f32, edge_b: f32| {
        (corner_px(radius) - edge_a.max(edge_b)).max(0.0)
    };
    BorderRadius::px(
        corner(radius.top_left, left, top),
        corner(radius.top_right, right, top),
        corner(radius.bottom_right, right, bottom),
        corner(radius.bottom_left, left, bottom),
    )
}

/// Returns a finite positive dp override, clearing anything else.
fn valid_positive_dp(value: Option<f32>) -> Option<f32> {
    value.filter(|value| value.is_finite() && *value > 0.0)
}

/// Resolves an indicator corner radius (WP-31/NAV-01).
///
/// The themed shape's uniform (top-left) radius wins when it is finite and
/// non-negative, otherwise the layout's pill fallback is used.
fn indicator_radius_dp(shape: Option<crate::foundations::shape::ShapeSpec>, fallback: f32) -> f32 {
    shape
        .map(|spec| spec.radii()[0])
        .filter(|radius| radius.is_finite() && *radius >= 0.0)
        .unwrap_or(fallback)
}

/// Clamps `index` to the last valid item, or zero for an empty list.
pub(super) const fn clamp_index(index: usize, len: usize) -> usize {
    if len == 0 {
        0
    } else if index >= len {
        len - 1
    } else {
        index
    }
}
