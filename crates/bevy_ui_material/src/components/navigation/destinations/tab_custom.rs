//! Per-tab spawning: the tab slot, its content child (label, icon, or a
//! host custom entity), and its active-indicator overlay node.
//!
//! Extracted from `tabs.rs` (md-nav WP-12) to keep that file under the
//! workspace LOC limit; the strip builder, state, and drag observers
//! stay there.

use super::animation::{Md3TabIndicatorFill, Md3TabStripScroll};
use super::model::{
    Md3NavigationIndicator, Md3TabsStyle, Md3TabsVariant, TAB_ICON_SIZE_DP,
    TABS_PRIMARY_INDICATOR_MIN_WIDTH_DP, tab_position_description,
};
use super::spawn::{Md3TabVariant, spawn_icon};
use super::tab_indicator::{TabVisuals, on_tab_activated};
use super::tab_layout::{build_tab_layout, tab_label_token, tab_overlay_tokens};
use super::tabs::{Md3TabItem, Md3TabLabel, Md3TabSpec, Md3TabsState};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing, Md3KeyboardActivated};
use crate::core::interaction::{
    Md3InteractionState, Md3MouseCursor, Md3TouchGestureState, track_md3_pointer_move,
    track_md3_pointer_press,
};
use crate::core::layout::Md3ScrollViewport;
use crate::core::states::Md3Selected;
use crate::effects::{Md3MaxSplashes, Md3RippleState, Md3StackedHighlights};
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeTextColor};
use crate::foundations::typography::{ThemeTextScaleClamp, ThemeTypography};
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChanges as _;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, ParamSet, Query, Res};
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusedInput, InputFocus};
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::text::{FontSize, Justify, LineBreak, TextColor, TextFont, TextLayout};
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, ComputedNode, FlexDirection, JustifyContent, Node,
    Overflow, PositionType, ScrollPosition, UiRect, Val, widget::Text,
};
use bevy::ui_widgets::{Activate, Button as UiButton};
use bevy_ui_foundation::{AxisDirection, ScrollViewState};

/// Inner content row of a scrollable strip: carries the slots in
/// logical child order under a direction-aware flex row, while the
/// strip root stays the physical scroll window (#368).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Md3TabContent;

/// The text direction the strip was last laid out for. The runtime
/// flip system compares it against the theme and mirrors the strip
/// when they differ (#368).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Md3TabsDirection {
    /// Whether the strip currently lays out right-to-left.
    pub(super) rtl: bool,
}

/// Spawns one tab and installs its selection observer.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive spawn of the widget subtree and its observers"
)]
pub(super) fn spawn_tab(
    parent: &mut ChildSpawnerCommands<'_>,
    index: usize,
    total: usize,
    spec: &Md3TabSpec,
    selected: bool,
    variant: Md3TabsVariant,
    style: Md3TabsStyle,
    fixed: bool,
    min_width_dp: f32,
    theme: &Md3Theme,
) -> Entity {
    let scheme = theme.color_scheme();
    let label_token = tab_label_token(variant, style, selected);
    let label_color = scheme.color(label_token);
    // WP-31/NAV-01: themed per-state label scales win over the
    // `titleSmall` default.
    let label_style_token = style.resolved_label_style(selected);
    let label_size_sp = label_style_token.style().size_sp;
    let accessible_name = spec.accessible_name(index, total);

    // WP-2 (N-27): the label keeps Flutter's merged `Tab x of y` name
    // (div5-n2 content-child semantics); the localised position also
    // rides the description so assistive tech can read position apart
    // from the label.
    let mut a11y = Md3A11yMeta::new(Md3A11yRole::Tab)
        .with_label(accessible_name.clone())
        .with_description(tab_position_description(&theme.locale, index, total));
    if selected {
        a11y = a11y.with_selected();
    }
    // The focusable slot carries the tab semantics as a container
    // boundary (the kit-standard same-entity projection), so the
    // focused entity itself is announced as a tab with its
    // selected/disabled state. The content child carries the label
    // meta as a `container: false` annotation at the content width,
    // which the foundation merge folds upward into the slot and
    // hides as a standalone node — one announcement per tab (#364).
    // The slot's own label/description stay empty: the merge
    // concatenates text fields, so carrying the text on both sides
    // would announce the name twice.
    let child_a11y = a11y.clone().with_semantic_container(false);
    let mut slot_a11y = a11y.with_semantic_container(true);
    slot_a11y.label = None;
    slot_a11y.description = None;

    let has_icon = spec.icon_id().is_some();
    let has_label = spec.label_text().is_some();
    let has_custom = spec.has_custom();
    // Flutter's `Tab.build` treats a custom `child` exactly like text
    // (`tabs.dart:199-214`): icon-plus-child is the 72 dp column with an
    // icon margin, alone it is a 46 dp tab.
    let icon_and_label = has_icon && (has_label || has_custom);
    // Flutter lays a tab out as an expanded (fixed) or intrinsic-width
    // (scrollable) slot holding an `InkWell`, inside which the tab
    // semantics wrap a `Center(widthFactor: 1)` around the padded content
    // (`tabs.dart` › `Tab.build`, `TabBar` wrapping): the semantics rect is
    // the shrink-wrapped content width at the full strip height, centred
    // in its slot, never the slot itself. The crate mirrors that split:
    // this entity is the slot (button widget, layout, indicator
    // host, activation observer) carrying the focusable tab
    // semantics as a container boundary, and its single content
    // child below carries the same meta at the content width as a
    // `container: false` annotation that merges upward into the
    // slot. The
    // indicator is painted by the `TabBar` on top of the strip and never
    // participates in the tab's layout, so the crate's indicator is an
    // absolute overlay on the slot too. The only vertical padding is the
    // indicator weight below the content (`tabs.dart` › `TabBar.build`).
    let padding_bottom_dp = style.resolved_layout_indicator_weight();

    // Flutter wraps every tab in an `InkWell` (`material/tabs.dart:2071`):
    // the slot therefore carries the ripple runtime (stacked state
    // layers, splash, touch-gesture origin tracking) exactly like the
    // other InkWell surfaces. The highlights stack as independent
    // Flutter features (a held mouse press paints hover *and* pressed
    // layers), so the slot uses the stacked channels in M3 mode: the
    // themed overlay roles per channel follow the tab's selection
    // (`tab_overlay_tokens`), re-resolved by `tab_indicator.rs` when
    // the selection moves. An explicit `TabBarThemeData.overlayColor`
    // wins as the stack tint.
    let (hover_focus_token, pressed_token) = tab_overlay_tokens(variant, selected);
    let mut tab_stacked = Md3StackedHighlights::default()
        .with_hover_token(hover_focus_token)
        .with_focus_token(hover_focus_token)
        .with_pressed_token(pressed_token);
    if let Some(overlay) = style.overlay_color {
        tab_stacked = tab_stacked.with_tint(overlay);
    }
    let splash_radius_dp = style.resolved_splash_border_radius_dp();
    let tab_ripple = Md3RippleState {
        base_token: SemanticToken::Surface,
        base_alpha: 0.0,
        state_layer_token: hover_focus_token,
        ..Md3RippleState::new(SemanticToken::Surface)
    }
    .with_corner_radii_array([splash_radius_dp; 4]);

    // Flutter wraps every tab in its own `InkWell` focus node
    // (`material/tabs.dart:2071-2082`), so sequential traversal stops
    // on *every* tab: each slot here carries its own `TabIndex(0)`
    // stop like the navigation-bar destinations, never Bevy's
    // roving-tabindex `Tab` widget (one stop per strip, arrows move
    // inside it) — with roving, a second `Tab` left the strip instead
    // of reaching the next tab (#350). Arrow keys still step between
    // tabs through the foundation's geometric directional feed,
    // which gathers every sequential stop.
    let mut tab = parent.spawn((
        UiButton,
        slot_a11y,
        PickingInteraction::default(),
        Md3TabItem {
            index,
            label: accessible_name,
            icon: spec.icon_id().cloned(),
            custom: spec.custom_entity(),
        },
        Md3TabVariant(variant),
        // Every slot is its own sequential stop at index 0: the
        // gather order comes from the tree (logical child order),
        // never from per-tab indices, which would interleave the
        // strip with every other stop in the app (#372 review).
        TabIndex(0),
        Md3FocusRing::new(),
        Md3InteractionState {
            selected,
            ..Md3InteractionState::new()
        },
        Md3TouchGestureState::default(),
        tab_ripple,
        tab_stacked,
        Md3MaxSplashes::DEFAULT,
        // Flutter's TabBar resolves `WidgetStateMouseCursor.clickable` for
        // every tab (`material/tabs.dart:2060-2063`); a themed
        // `mouseCursor` property (WP-31/NAV-01) wins when set.
        style
            .mouse_cursor
            .map_or_else(Md3MouseCursor::clickable, Md3MouseCursor::from_property),
        Node {
            flex_grow: if fixed { 1.0 } else { 0.0 },
            // A zero flex basis makes every fixed slot take an equal share
            // of the strip, exactly like Flutter's `Expanded` tabs; a
            // content-sized basis would let wider labels claim wider
            // slots and shift every following tab centre.
            flex_basis: if fixed { Val::Px(0.0) } else { Val::Auto },
            // Scrollable slots keep their intrinsic width and the strip
            // scrolls; fixed slots must shrink to share the strip.
            flex_shrink: if fixed { 1.0 } else { 0.0 },
            // Md-nav WP-12 (re-audit NAV-08): fixed `Expanded` slots carry
            // no minimum (they shrink below 90 dp on narrow strips);
            // scrollable slots use the resolved builder minimum
            // (intrinsic `0` unless `min_width_dp` was set).
            min_width: Val::Px(min_width_dp.max(0.0)),
            height: Val::Percent(100.0),
            // `TabBar.labelPadding` (default 16 dp, md-nav WP-12 NAV-10).
            padding: UiRect::horizontal(Val::Px(style.resolved_label_padding_dp())),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            // The slot itself stays unclipped (`Overflow::visible`, the
            // `Node` default): the elastic indicator is an absolute
            // child of the destination slot, and Flutter paints it on
            // the whole strip, so mid-slide it must escape the slot
            // into the neighbouring tab instead of stopping at the
            // slot edge. Long-label clipping (WP-7, N-20) lives on the
            // content child below, capped to the slot's inner width.
            // WP-31/NAV-01: themed splash clipping radius.
            border_radius: BorderRadius::all(Val::Px(style.resolved_splash_border_radius_dp())),
            ..Default::default()
        },
        BackgroundColor(Color::NONE),
    ));
    tab.observe(on_tab_activated);
    tab.observe(on_tab_numpad_activated);
    tab.observe(on_tab_keyboard_activated);
    // `PointerDragEnd` targets the drag-start entity and does not
    // bubble to the strip root, so the drag-end latch reset must
    // observe it here on the slot (#372 review).
    tab.observe(super::tabs::on_tabs_pointer_drag_end);
    // Ripple origin + tap-slop tracking for mouse and touch alike
    // (the shared InkWell-runtime pattern): without the press origin
    // the splash would expand from the slot centre instead of the
    // contact point, and a strip drag starting on the tab could not
    // cancel the held ripple.
    tab.observe(track_md3_pointer_press);
    tab.observe(track_md3_pointer_move);
    if selected {
        tab.insert(Md3Selected);
    }
    let owner = tab.id();

    // WP-31/NAV-01: themed indicator fill wins over the variant role.
    let indicator_token = style.resolved_indicator_token(variant);
    let indicator_color = if selected {
        scheme.color(indicator_token)
    } else {
        Color::NONE
    };
    // The content child carries the tab semantics annotation at the
    // shrink-wrapped content width (full strip height), mirroring
    // Flutter's `Semantics` around `Center(widthFactor: 1, child:
    // label)`. A
    // scrollable text tab keeps a content floor derived from an explicit
    // scrollable `min_width_dp` (the resolved minimum minus the slot's
    // label padding on each side); with the intrinsic default the floor
    // is `0`. Clicks pass through to the slot, which owns the button
    // widget and its activation.
    let content_min_width_dp = if min_width_dp > 0.0 && has_label && !has_icon && !has_custom {
        2.0f32
            .mul_add(-style.resolved_label_padding_dp(), min_width_dp)
            .max(0.0)
    } else {
        0.0
    };
    tab.with_children(|slot| {
        let mut content = slot.spawn((
            child_a11y,
            Pickable::IGNORE,
            Node {
                height: Val::Percent(100.0),
                // WP-7 (N-20): long labels clip at the slot's inner edge
                // (the slot's horizontal padding), never wrap and never
                // paint over the neighbouring tab. The cap only bites
                // when the content is wider than the slot; ordinary
                // tabs keep the shrink-wrapped width above.
                max_width: Val::Percent(100.0),
                overflow: Overflow::clip(),
                min_width: Val::Px(content_min_width_dp),
                padding: UiRect::new(Val::ZERO, Val::ZERO, Val::ZERO, Val::Px(padding_bottom_dp)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..Default::default()
            },
        ));
        content.with_children(|content| {
            if let Some(icon) = spec.icon_id() {
                let icon_entity = spawn_icon(
                    content,
                    icon,
                    TAB_ICON_SIZE_DP,
                    false,
                    Some(label_token),
                    label_color,
                    theme,
                );
                if icon_and_label {
                    // `Tab.iconMargin` bottom (md-nav WP-12, NAV-14): a
                    // per-tab margin wins over the strip-level value,
                    // which resolves per variant (primary 2 dp,
                    // secondary 10 dp by default).
                    let margin_dp = spec
                        .explicit_icon_margin_dp()
                        .unwrap_or_else(|| style.resolved_icon_margin_dp(variant));
                    content.commands().entity(icon_entity).insert(Node {
                        margin: UiRect::bottom(Val::Px(margin_dp)),
                        ..Default::default()
                    });
                }
            }

            if let Some(label) = spec.label_text() {
                // Flutter's default `TabBar` label style is `titleSmall`
                // (`w500`). The spawn already took the size from that token but
                // left `TextFont.weight` at Bevy's `400` default, relying on
                // `sync_theme_typography_system` to rewrite it a frame later;
                // carry the token weight from the start so the label is never
                // painted (or measured) at regular weight. Horizontal centring
                // needs no change: the tab pads symmetrically (`16 dp` left and
                // right), centres its column children with
                // `AlignItems::Center`, and centres the primary indicator at
                // `left: 50%` minus half its width, so label and indicator share
                // the tab centre by construction.
                // WP-7 (N-20): strip-local text scale wins over the theme
                // scale; the clamp component keeps the typography sync
                // from regrowing the label at theme scale.
                let label_scale = style
                    .text_scale
                    .filter(|scale| scale.is_finite() && *scale > 0.0)
                    .unwrap_or_else(|| theme.effective_text_scale());
                let mut label_node = content.spawn((
                    Md3TabLabel,
                    // The text node must not block the slot's picking:
                    // a node without `Pickable` blocks lower entities,
                    // so a glyph under the pointer would swallow the
                    // hover and leave the slot's state layer dark
                    // (presses still bubble to the slot's button).
                    Pickable::IGNORE,
                    Text::new(label.to_owned()),
                    TextLayout::new(Justify::Center, LineBreak::NoWrap),
                    TextFont {
                        font_size: FontSize::Px(label_size_sp * label_scale),
                        weight: label_style_token.style().font_weight(),
                        ..Default::default()
                    },
                    TextColor(label_color),
                    ThemeTextColor::new(label_token),
                    ThemeTypography::new(label_style_token),
                ));
                if style.text_scale.is_some() {
                    label_node.insert(ThemeTextScaleClamp::new(label_scale, label_scale));
                }
            }
        });
        // `Tab.child` (md-nav WP-12, NAV-14): reparent the host's custom
        // entity under the content slot *after* the icon row, preserving
        // Flutter's column order (icon above child,
        // `material/tabs.dart:206-214`). A visible text label is never
        // spawned alongside it (Flutter asserts text/child exclusivity,
        // `tabs.dart:122-130`); `labeled_custom` labels are a11y-only.
        if let Some(custom_entity) = spec.custom_entity() {
            content.add_child(custom_entity);
        }

        // Flutter paints the primary indicator *behind* the label: with the
        // default label size it spans the measured label width (24 dp
        // fallback until the first layout measures it) and carries rounded
        // top corners; explicit tab size spans the whole slot square
        // (`material/tabs.dart:1619-1635`, `:2798`, `:610-629`). Secondary
        // tabs draw the same full-slot 2 dp line (their default size is
        // tab, `_TabsSecondaryDefaultsM3` `:2877`), deflated only by
        // `indicatorPadding` — the label padding does not inset it.
        // Icon-only tabs draw one too: stock Flutter's `_getIndicator`
        // has no icon exception (`material/tabs.dart:1588-1647`), and at
        // label size the `Tab` widget is exactly its 24 dp icon
        // (`tabs.dart:199-214`, `:610-618`), which is the centred 24 dp
        // fallback above; at tab size it is the full slot. The old empty
        // indicator only mirrored this crate's own gallery, not stock
        // Flutter.
        {
            // WP-7 (N-15) / md-nav WP-1 (NAV-01/02): weight, radius, and
            // bottom resolve from the strip style and variant.
            let bottom_dp = style.resolved_indicator_bottom();
            let weight_dp = style.resolved_indicator_weight(variant);
            let radius_dp = style.resolved_indicator_radius_dp(variant);
            // `indicatorPadding` horizontal (md-nav WP-12, NAV-14):
            // deflates the indicator rect on both sides.
            let indicator_pad_dp = style.resolved_indicator_padding_x_dp();
            // Bevy clamps every corner radius component to half the node
            // size (`ResolvedBorderRadius` in bevy_ui_render), so a 3 dp
            // bar can never paint Flutter's 3 dp top corners: measured at
            // DPR 2 the kit corners came out at ~1.65 dp effective radius
            // where Flutter's RRect (`material/tabs.dart:1625-1635`,
            // radius = effective weight) tapers the top row by ~1.3 dp.
            // Paint the top half of a pill instead: node height
            // `weight + radius` with the radius on all corners, shifted
            // down by the radius. The strip clips at its bottom edge
            // (`Overflow::clip` fixed, `{Scroll, Clip}` scrollable in
            // `tabs.rs`), so only the top half — square bottom corners,
            // true 3 dp top arcs — is visible. A custom
            // `indicator_bottom_dp > 0` would expose the pill's lower
            // half inside the strip, so it keeps the direct bar.
            let pill = radius_dp > 0.0 && bottom_dp == 0.0;
            let (node_height_dp, node_bottom_dp, node_radius) = if pill {
                (
                    weight_dp + radius_dp,
                    -radius_dp,
                    BorderRadius::px(radius_dp, radius_dp, radius_dp, radius_dp),
                )
            } else {
                (
                    weight_dp,
                    bottom_dp,
                    BorderRadius::px(radius_dp, radius_dp, 0.0, 0.0),
                )
            };
            let indicator_node = match variant {
                Md3TabsVariant::Primary => {
                    let width_dp = 2.0f32
                        .mul_add(-indicator_pad_dp, TABS_PRIMARY_INDICATOR_MIN_WIDTH_DP)
                        .max(0.0);
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(50.0),
                        bottom: Val::Px(node_bottom_dp),
                        width: Val::Px(width_dp),
                        height: Val::Px(node_height_dp),
                        margin: UiRect::left(Val::Px(-width_dp * 0.5)),
                        border_radius: node_radius,
                        ..Default::default()
                    }
                }
                Md3TabsVariant::Secondary => {
                    // Tab size (the secondary default): whole slot,
                    // deflated only by `indicatorPadding`.
                    let inset_dp = indicator_pad_dp;
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(inset_dp),
                        right: Val::Px(inset_dp),
                        bottom: Val::Px(bottom_dp),
                        height: Val::Px(weight_dp),
                        ..Default::default()
                    }
                }
            };
            let mut indicator = slot.spawn((
                Md3NavigationIndicator { selected },
                Md3TabIndicatorFill {
                    token: indicator_token,
                },
                Pickable::IGNORE,
                indicator_node,
                BackgroundColor(indicator_color),
            ));
            if selected {
                indicator.insert((ThemeBackgroundColor::new(indicator_token), Md3Selected));
            }
        }
    });

    owner
}

/// Observer that forwards a focused `NumpadEnter` press to the tab's
/// `Activate` observer.
///
/// Flutter's default shortcuts map `numpadEnter` to `ActivateIntent`
/// alongside `enter` (`widgets/app.dart:1274-1276`), which an
/// `InkWell` answers with its tap handler. Bevy's button observer
/// handles only `Enter`/`Space`, so without this bridge the numpad
/// key would select nothing in a dispatched app (#350). The disabled
/// gate lives in [`on_tab_activated`], reached through the triggered
/// `Activate`.
pub(super) fn on_tab_numpad_activated(
    mut input: On<FocusedInput<KeyboardInput>>,
    mut commands: Commands,
) {
    if input.input.key_code != KeyCode::NumpadEnter
        || input.input.state != ButtonState::Pressed
        || input.input.repeat
    {
        return;
    }
    input.propagate(false);
    commands.trigger(Activate {
        entity: input.focused_entity,
    });
}

/// Scrolls a focused tab into view in a scrollable strip, without
/// selecting it.
///
/// Flutter's sequential traversal requests the newly focused node
/// with a keep-visible alignment (`focus_traversal.dart:601-634`
/// forward, `:657-663` backward, and the directional twin at
/// `:1232-1263`), so tabbing or arrowing to an offscreen tab pans
/// the strip just enough to reveal it. Selection centring is a
/// separate behaviour (`_scrollToCurrentIndex`, `tabs.dart:1830`)
/// and stays in [`advance_tab_indicator_animations_system`]. The
/// reveal is instant, matching `ensureVisible`'s default zero
/// duration, and writes only when the focused tab is actually
/// outside the visible window; the system itself runs only on
/// frames where [`InputFocus`] changed. Pointer-acquired focus
/// never reveals: Flutter only scrolls for traversal requests,
/// and a tap that focuses a tab must not pan the strip (the
/// `Md3FocusRingPolicy` pointer latch is the kit's record of that
/// distinction; any key press clears it in the traversal system,
/// which this system is ordered after).
pub(crate) fn reveal_focused_tab_in_scrollable_strip_system(
    focus: Option<Res<InputFocus>>,
    policy: Option<Res<crate::core::a11y::Md3FocusRingPolicy>>,
    theme: Option<Res<Md3Theme>>,
    parents: Query<&ChildOf>,
    items: Query<&Md3TabItem>,
    visuals: TabVisuals,
    mut strips: Query<
        (
            Option<&Md3TabsStyle>,
            &mut Md3ScrollViewport,
            Option<&mut ScrollPosition>,
            &ComputedNode,
        ),
        With<Md3TabStripScroll>,
    >,
) {
    let (Some(focus), Some(theme)) = (focus, theme) else {
        return;
    };
    if !focus.is_changed() || policy.is_some_and(|policy| policy.pointer_focus) {
        return;
    }
    let Some(slot) = focus.get() else {
        return;
    };
    let Ok(item) = items.get(slot) else {
        return;
    };
    // The strip is the nearest ancestor owning the scroll state
    // (slots sit under the strip, or under its content wrapper).
    let mut strip = slot;
    loop {
        let Ok(parent) = parents.get(strip) else {
            return;
        };
        strip = parent.parent();
        if strips.contains(strip) {
            break;
        }
    }
    let Ok((style, mut viewport, scroll_position, strip_node)) = strips.get_mut(strip) else {
        return;
    };
    let content_hint = viewport.content_size.x;
    let Some(layout) = build_tab_layout(
        strip,
        strip_node,
        &visuals.children,
        &visuals.tab_nodes,
        &visuals.globals,
        &visuals.label_nodes,
        theme.direction.is_rtl(),
        content_hint,
    ) else {
        return;
    };
    let Some(rect) = layout.rect_for(item.index) else {
        return;
    };
    let declared_viewport = viewport.viewport_size.x;
    let viewport_width = if declared_viewport > 0.0 {
        declared_viewport
    } else {
        strip_node.content_size().x * strip_node.inverse_scale_factor
    };
    if !viewport_width.is_finite()
        || viewport_width <= 0.0
        || layout.content_width <= viewport_width
    {
        return;
    }
    // Same scroll-content coordinate adjustment as the selection
    // centring (`centered_tab_offset_for_layout`): measured rects
    // carry the full leading inset, scroll offsets only the excess
    // over `TabBar.padding`'s start inset.
    let padding_start = style.map_or(0.0, |style| style.resolved_padding_horizontal_dp());
    let padding_start = if padding_start.is_finite() && padding_start > 0.0 {
        padding_start
    } else {
        0.0
    };
    let leading_excess = (layout.leading_offset_dp - padding_start).max(0.0);
    let left = rect.left - leading_excess;
    let right = left + rect.width;
    let physical = scroll_position
        .as_deref()
        .map_or(viewport.offset.x, |position| position.0.x);
    if !physical.is_finite() {
        return;
    }
    // Rects and the target below are logical (from-start) offsets;
    // a scrollable RTL strip stores physical offsets (`max -
    // logical`) in the viewport/state/position. Convert the live
    // physical offset to logical for the reveal comparison, and
    // the result back to physical for the writes (#368).
    let max_offset = (layout.content_width - viewport_width).max(0.0);
    let rtl = theme.direction.is_rtl();
    let current_x = if rtl { max_offset - physical } else { physical };
    let desired = if right > current_x + viewport_width {
        right - viewport_width
    } else if left < current_x {
        left
    } else {
        return;
    };
    let desired = desired.clamp(0.0, max_offset);
    if (desired - current_x).abs() <= 0.01 {
        return;
    }
    let desired = if rtl { max_offset - desired } else { desired };
    viewport.offset.x = desired;
    if let Some(mut position) = scroll_position
        && (position.0.x - desired).abs() > 0.01
    {
        position.0.x = desired;
    }
}

/// Mirrors every strip to the theme's current direction (#368).
///
/// Only strips whose [`Md3TabsDirection`] marker lags the theme are
/// touched, and only once per flip: fixed strips toggle
/// `RowReverse` on the root, scrollable strips toggle the inner
/// content row's flex direction, flip the foundation axis, and remap
/// every physical offset (viewport, backend position, foundation
/// state, in-flight centring/spring) as `max - offset` so the same
/// window stays painted. Settled strips are read-only scans.
pub(crate) fn sync_tabs_direction_system(
    theme: Option<Res<Md3Theme>>,
    mut queries: ParamSet<(
        Query<(
            Entity,
            &mut Md3TabsDirection,
            &Md3TabsState,
            Option<&mut Node>,
            Option<&mut Md3ScrollViewport>,
            Option<&mut ScrollPosition>,
            Option<&mut ScrollViewState>,
            Option<&mut Md3TabStripScroll>,
        )>,
        Query<&mut Node, With<Md3TabContent>>,
        Query<&Children>,
    )>,
) {
    let Some(theme) = theme else {
        return;
    };
    let want_rtl = theme.direction.is_rtl();
    let mut scrollable_flips: Vec<Entity> = Vec::new();
    {
        for (
            strip,
            mut direction,
            state,
            mut node,
            mut viewport,
            mut scroll_position,
            mut scroll_view,
            mut scroll,
        ) in queries.p0().iter_mut()
        {
            if direction.rtl == want_rtl {
                continue;
            }
            if state.scrollable {
                scrollable_flips.push(strip);
                if let Some(viewport) = viewport.as_deref_mut() {
                    let max_x = viewport.max_offset().x;
                    if max_x > 0.0 && max_x.is_finite() {
                        viewport.offset.x = max_x - viewport.offset.x;
                        if let Some(position) = scroll_position.as_deref_mut() {
                            position.0.x = max_x - position.0.x;
                        }
                        if let Some(view) = scroll_view.as_deref_mut() {
                            view.offset.x = max_x - view.offset.x;
                        }
                        if let Some(scroll) = scroll.as_deref_mut() {
                            scroll.from = max_x - scroll.from;
                            scroll.to = max_x - scroll.to;
                            scroll.spring_from = max_x - scroll.spring_from;
                            scroll.spring_target = max_x - scroll.spring_target;
                        }
                    }
                }
                if let Some(view) = scroll_view.as_deref_mut() {
                    view.axis_direction = if want_rtl {
                        AxisDirection::Left
                    } else {
                        AxisDirection::Right
                    };
                }
            } else if let Some(node) = node.as_deref_mut() {
                node.flex_direction = if want_rtl {
                    FlexDirection::RowReverse
                } else {
                    FlexDirection::Row
                };
            }
            direction.rtl = want_rtl;
        }
    }
    // Toggle each flipped strip's inner content row in the second
    // ParamSet phase, after the strip writes above are dropped.
    for strip in scrollable_flips {
        let Some(children) = queries
            .p2()
            .get(strip)
            .ok()
            .map(|children| children.iter().copied().collect::<Vec<_>>())
        else {
            continue;
        };
        for child in children {
            if let Ok(mut content) = queries.p1().get_mut(child) {
                content.flex_direction = if want_rtl {
                    FlexDirection::RowReverse
                } else {
                    FlexDirection::Row
                };
            }
        }
    }
}

/// Starts a centred ripple for keyboard activation, mirroring the
/// action buttons' `on_action_keyboard_activated`: the pointer
/// pipeline seeds the origin from the press position, keyboard
/// activation has no pointer, so Flutter's centre splash origin
/// applies (#372 review). It also raises the pressed highlight for
/// the activation duration: Flutter's `activateOnIntent` paints the
/// pressed state and clears it after 100 ms
/// (`material/ink_well.dart:863,882-899`), which the stacked
/// highlights paint from the interaction state.
fn on_tab_keyboard_activated(
    activated: On<Md3KeyboardActivated>,
    mut ripples: Query<&mut Md3RippleState>,
    mut interactions: Query<&mut Md3InteractionState>,
    mut commands: Commands<'_, '_>,
) {
    if let Ok(mut ripple) = ripples.get_mut(activated.entity) {
        ripple.start_confirmed(bevy::math::Vec2::splat(0.5));
    }
    if let Ok(mut interaction) = interactions.get_mut(activated.entity)
        && !interaction.pressed
    {
        interaction.pressed = true;
    }
    commands
        .entity(activated.entity)
        .insert(Md3TabKeyboardPress {
            remaining_secs: TAB_KEYBOARD_PRESS_SECS,
        });
}

/// How long a keyboard activation keeps the pressed highlight
/// painted (Flutter's `_activationDuration`, `ink_well.dart:863`).
const TAB_KEYBOARD_PRESS_SECS: f32 = 0.100;

/// Remaining keyboard-press highlight time for one tab slot.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3TabKeyboardPress {
    /// Seconds left before the pressed highlight clears.
    pub(super) remaining_secs: f32,
}

/// Clears the keyboard pressed highlight when its activation
/// duration elapses. Runs only while a timer component is present.
pub(crate) fn tick_tab_keyboard_press_system(
    time: Option<Res<bevy::time::Time>>,
    mut presses: Query<(
        Entity,
        &mut Md3TabKeyboardPress,
        Option<&mut Md3InteractionState>,
    )>,
    mut commands: Commands<'_, '_>,
) {
    let delta = time.as_deref().map_or(0.0, bevy::time::Time::delta_secs);
    for (entity, mut press, mut interaction) in &mut presses {
        press.remaining_secs -= delta;
        if press.remaining_secs <= 0.0 {
            if let Some(interaction) = interaction.as_deref_mut()
                && interaction.pressed
            {
                interaction.pressed = false;
            }
            commands.entity(entity).remove::<Md3TabKeyboardPress>();
        }
    }
}
