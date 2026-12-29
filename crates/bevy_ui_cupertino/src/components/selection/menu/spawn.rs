//! `CupertinoMenuAnchor` builder and spawn: trigger, overlay host and
//! scrim portal, panel with its scrollable item content, and observer
//! attachment.

use super::super::shared::CupertinoControlPart;
use super::observers::{
    on_menu_event, on_menu_item_activate, on_menu_item_focused_input, on_menu_item_press,
    on_menu_item_swipe_enter, on_menu_scrim_click, on_menu_trigger_activate,
};
use super::state::{
    CupertinoMenuAnchorState, CupertinoMenuCheckGlyph, CupertinoMenuOwner,
    MENU_ANCHOR_REVERSE_DAMPING, MENU_ANCHOR_REVERSE_STIFFNESS, MENU_ATTACHMENT_OFFSET_DP,
    MENU_FONT_DP, MENU_ITEM_HEIGHT_DP, MENU_ITEM_LETTER_SPACING_DP, MENU_ITEM_LINE_HEIGHT,
    MENU_ITEM_TEXT_COLOR, MENU_OVERLAY_PADDING_DP, MENU_PANEL_PADDING_DP, MENU_PANEL_RADIUS_DP,
    MENU_TRIGGER_HEIGHT_DP, cupertino_menu_width_dp,
};
use crate::components::shared::spawn_text;
use crate::foundation::motion::SpringScalar;
use crate::foundation::{
    AnyUiElement, IntoUiElement, OverlayAnchorPlacement, OverlayFlipToFit, OverlayHost,
    OverlayMenuPlacement, OverlayPortal, ParentElement, ScrollAxis, ScrollView, Styled, UiOpacity,
};
use crate::foundations::colors::CupertinoColors;
use crate::foundations::icons::{CupertinoIcon, CupertinoIconGlyph};
use crate::foundations::localization::CupertinoLocalizationLabel;
use crate::foundations::theme::{
    CupertinoBgColor, CupertinoBorderColor, CupertinoFocusHalo, CupertinoIconColor,
    CupertinoTextColor, CupertinoThemeData,
};
use accesskit::Role;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, ResMut};
use bevy::input_focus::{InputFocus, tab_navigation::TabIndex};
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{BackgroundColor, BorderColor, Text, TextColor};
use bevy::text::{FontSize, FontWeight, Justify, LetterSpacing, LineHeight, TextFont, TextLayout};
use bevy::ui::{
    AlignItems, BorderRadius, BoxShadow, Display, FlexDirection, InteractionDisabled, Node,
    Overflow, PositionType, UiRect, UiTransform, Val,
};
use bevy::ui_widgets::{Button, MenuEvent, MenuItem as UiMenuItem, MenuPopup};
use bevy_ui_foundation::flutter_box_shadow;
use bevy_ui_foundation::{SemanticsProperties, UiProportionalLeading};

/// Builder for an anchored `iOS` popover menu.
#[derive(Debug, Clone, PartialEq)]
pub struct CupertinoMenuAnchor {
    trigger: String,
    items: Vec<String>,
    selected_index: Option<usize>,
    disabled: bool,
    width: Option<f32>,
    placement: Option<OverlayAnchorPlacement>,
    consume_outside_taps: bool,
    overlay_padding: f32,
}

impl CupertinoMenuAnchor {
    /// Creates a menu with a trigger label and no items.
    ///
    /// The panel width resolves dynamically from the viewport width and
    /// the effective text scale (`_CupertinoMenuWidth.fromScreenWidth`,
    /// `cupertino/menu_anchor.dart:116-144`: 250 phone / 262 tablet /
    /// 370 phone large-text / 343 tablet large-text).
    ///
    /// The placement follows Flutter's menu layout delegate (ratio
    /// side/alignment, flip across the anchor midpoint, 8 dp attachment
    /// gap and viewport padding) unless [`Self::placement`] overrides it.
    #[must_use]
    pub fn new(trigger: impl Into<String>) -> Self {
        Self {
            trigger: trigger.into(),
            items: Vec::new(),
            selected_index: None,
            disabled: false,
            width: None,
            placement: None,
            consume_outside_taps: false,
            overlay_padding: MENU_OVERLAY_PADDING_DP,
        }
    }

    /// Appends a menu item.
    #[must_use]
    pub fn item(mut self, label: impl Into<String>) -> Self {
        self.items.push(label.into());
        self
    }

    /// Appends several menu items.
    #[must_use]
    pub fn items<I, S>(mut self, items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.items.extend(items.into_iter().map(Into::into));
        self
    }

    /// Marks the initially selected item.
    #[must_use]
    pub const fn selected(mut self, index: usize) -> Self {
        self.selected_index = Some(index);
        self
    }

    /// Disables the anchor and its items.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Sets the panel width in logical pixels, overriding the dynamic
    /// Flutter width resolution for every viewport/text-scale input. A
    /// non-finite or non-positive width leaves the dynamic resolution
    /// in charge.
    #[must_use]
    pub const fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Sets an explicit anchored placement, opting out of Flutter's
    /// menu layout delegate (ratio side/alignment with flip across the
    /// anchor midpoint). The panel then positions through the generic
    /// anchored placement with flip-to-fit at the overlay padding.
    #[must_use]
    pub const fn placement(mut self, placement: OverlayAnchorPlacement) -> Self {
        self.placement = Some(placement);
        self
    }

    /// Sets whether a tap outside the panel that dismisses the menu is
    /// consumed instead of also reaching the widgets underneath
    /// (Flutter's `consumeOutsideTaps`, default `false`,
    /// `cupertino/menu_anchor.dart:384-393`).
    #[must_use]
    pub const fn consume_outside_taps(mut self, consume: bool) -> Self {
        self.consume_outside_taps = consume;
        self
    }

    /// Sets the viewport padding kept around the panel in logical
    /// pixels (Flutter's `overlayPadding`, default 8). A non-finite or
    /// negative padding falls back to the default at spawn.
    #[must_use]
    pub const fn overlay_padding(mut self, padding: f32) -> Self {
        self.overlay_padding = padding;
        self
    }

    /// Spawns the menu anchor as a child of `parent`.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let root = commands
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    ..Node::default()
                },
                ChildOf(parent),
            ))
            .id();

        // Flutter's `CupertinoMenuAnchor.child` is user-supplied; a bare
        // text trigger inherits the ambient `DefaultTextStyle`, which
        // `CupertinoApp` installs from `textTheme.textStyle`
        // (`cupertino/app.dart:597`, 17 pt / `-0.41` tracking /
        // `cupertino/text_theme.dart:19-26`). Bind the Bevy trigger text to
        // that theme style (size, weight, tracking, colour) so a customised
        // `text` style restyles the trigger, like the dialog/sheet texts.
        let trigger_style = &theme.text_theme.text;
        let trigger_color = trigger_style.color.unwrap_or(CupertinoColors::LABEL);
        let trigger_font_size = theme.scaled_style_size(trigger_style);
        // Audit B10/B11: the trigger is a row of the plain label text
        // plus a `CupertinoIcon::Chevron` icon-font glyph. The former
        // trailing U+25BE codepoint is missing from the sample/theme
        // fonts and rendered as tofu; the icon glyph entity also
        // gives the bare text its visible button affordance. The
        // row container carries the part/owner/Button/semantics and
        // focus surface, like every other row widget's root.
        let trigger = commands
            .spawn((
                CupertinoControlPart::MenuTrigger,
                CupertinoMenuOwner(root),
                Button,
                PickingInteraction::default(),
                Pickable::default(),
                // WP-5/A-07: expanded state lives on the trigger's
                // properties (synced by the menu sync); the foundation
                // sync publishes Expand/Collapse exclusively.
                SemanticsProperties::new(Role::Button).expanded(false),
                Node {
                    height: Val::Px(MENU_TRIGGER_HEIGHT_DP),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(4.0),
                    ..Node::default()
                },
                ChildOf(root),
            ))
            .id();
        commands.spawn((
            Text::new(self.trigger.clone()),
            TextFont {
                font: trigger_style.font_source(),
                font_size: FontSize::Px(trigger_font_size),
                weight: FontWeight(trigger_style.font_weight),
                style: trigger_style.font_style.unwrap_or_default(),
                font_features: trigger_style.font_features.clone().unwrap_or_default(),
                font_variations: trigger_style.resolved_font_variations(),
                ..TextFont::default()
            },
            LetterSpacing::Px(trigger_style.letter_spacing),
            TextColor(theme.resolved_color(&trigger_color)),
            CupertinoTextColor(trigger_color),
            Node::default(),
            Pickable::IGNORE,
            ChildOf(trigger),
        ));
        let chevron_binding = theme.icon_theme.dimmed_color(trigger_color);
        commands
            .spawn((
                Text::new(CupertinoIcon::Chevron.glyph()),
                CupertinoIconGlyph(CupertinoIcon::Chevron),
                TextFont {
                    font_size: FontSize::Px(
                        theme.icon_theme.resolved_size(trigger_font_size, theme),
                    ),
                    font_variations: theme.icon_theme.font_variations(),
                    ..TextFont::default()
                },
                Node::default(),
                Pickable::IGNORE,
                ChildOf(trigger),
            ))
            .insert((
                CupertinoIconColor(chevron_binding),
                TextColor(theme.resolved_color(&chevron_binding)),
            ));

        // The portal mounts under a full-viewport overlay host spawned
        // next to the menu root — Flutter's overlay (`cupertino/
        // menu_anchor.dart` builds the panel into the nearest
        // `Overlay`). The auto-sized menu root cannot serve as the
        // portal parent: foundation placement would clamp the panel to
        // the trigger-sized root rect, and an inset-0 scrim under it
        // would never cover the viewport, so outside taps could never
        // reach it.
        let host = OverlayHost::spawn(commands, Some(parent));

        // Panel geometry that the runtime size sync owns from here on:
        // an authored finite positive width wins outright; otherwise
        // the width resolves from the (at spawn still unknown) screen
        // width — phone-width fallback — and the effective text scale,
        // and the sync corrects it once media/window inputs land.
        let authored_width = self.width.filter(|width| width.is_finite() && *width > 0.0);
        let spawn_width = authored_width
            .unwrap_or_else(|| cupertino_menu_width_dp(0.0, theme.effective_text_scale()));
        let overlay_padding = if self.overlay_padding.is_finite() && self.overlay_padding >= 0.0 {
            self.overlay_padding
        } else {
            MENU_OVERLAY_PADDING_DP
        };

        // The scrim portal root covers the whole overlay while open:
        // a click landing on it (outside the panel) dismisses the
        // menu, exactly like Flutter's `TapRegion` around the panel
        // (`cupertino/menu_anchor.dart:1072-1075`).
        let portal = commands
            .spawn((
                CupertinoControlPart::MenuPortal,
                CupertinoMenuOwner(root),
                // The portal node is the menu scrim (outside taps
                // dismiss): it announces `menuDismissLabel`.
                CupertinoLocalizationLabel::menu_dismiss(),
                OverlayPortal {
                    anchor: None,
                    anchor_placement: None,
                    dismiss_on_scrim: true,
                    // `true` (the context-menu pattern): the foundation
                    // portal handler hides this portal on Escape, and
                    // the menu step/sync translates that hide into the
                    // animated reverse close (re-showing the portal
                    // until the spring settles) instead of snapping.
                    dismiss_on_escape: true,
                    open: false,
                    maintain_state: false,
                },
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(0.0),
                    right: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    left: Val::Px(0.0),
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    display: Display::None,
                    ..Node::default()
                },
                Pickable::default(),
                ChildOf(host),
            ))
            .id();

        commands.entity(portal).observe(on_menu_scrim_click);

        // The panel carries its own anchored portal: foundation
        // positioning places it next to the trigger inside the scrim
        // (the viewport), through Flutter's menu delegate unless the
        // builder pinned an explicit placement.
        let panel = commands
            .spawn((
                CupertinoControlPart::MenuPanel,
                CupertinoMenuOwner(root),
                OverlayPortal {
                    anchor: Some(trigger),
                    anchor_placement: self.placement,
                    dismiss_on_scrim: false,
                    dismiss_on_escape: false,
                    open: false,
                    maintain_state: false,
                },
                Node {
                    width: Val::Px(spawn_width),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(Val::Px(MENU_PANEL_PADDING_DP)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(MENU_PANEL_RADIUS_DP)),
                    overflow: Overflow::clip(),
                    ..Node::default()
                },
                BackgroundColor(theme.resolved_color(&CupertinoColors::TERTIARY_SYSTEM_BACKGROUND)),
                CupertinoBgColor(CupertinoColors::TERTIARY_SYSTEM_BACKGROUND),
                UiTransform::IDENTITY,
                // WP-25-7/F-11: the native popup container. `MenuPopup`
                // requires the modal `TabGroup` and `MenuFocusState`
                // lifecycle that `MenuPlugin` drives (focus acquire on
                // open, arrow/Home/End navigation at the popup hop,
                // focus-loss close); the anchor sync mirrors the open
                // state into `MenuFocusState`.
                MenuPopup::default(),
                // Menu semantics: the panel is the popup container
                // screen readers announce as the menu (the foundation
                // sync publishes this role over the `MenuPopup`
                // required node, exactly like the Md3 panel).
                SemanticsProperties::new(Role::Menu),
                BorderColor::all(theme.resolved_color(&CupertinoColors::SEPARATOR)),
                CupertinoBorderColor(CupertinoColors::SEPARATOR),
                BoxShadow(vec![flutter_box_shadow(
                    Color::srgba_u8(0, 0, 0, 31),
                    Vec2::new(0.0, 8.0),
                    24.0,
                    0.0,
                )]),
                ChildOf(portal),
            ))
            .id();
        if self.placement.is_some() {
            commands
                .entity(panel)
                .insert(OverlayFlipToFit::new(overlay_padding));
        } else {
            commands.entity(panel).insert(OverlayMenuPlacement::new(
                overlay_padding,
                MENU_ATTACHMENT_OFFSET_DP,
            ));
        }

        // WP-25-7/F-11: the `On<MenuEvent>` bridge lives on the panel —
        // native `MenuEvent`s from rows and the popup itself bubble
        // through the panel (the trigger is a root sibling, so its
        // toggle stays the direct `Activate` observer below). Root and
        // trigger are captured because the event's target field is
        // rewritten as it bubbles.
        {
            let menu_root = root;
            let menu_trigger = trigger;
            commands.entity(panel).observe(
                move |event: On<MenuEvent>,
                      parts: Query<&CupertinoControlPart>,
                      owners: Query<&CupertinoMenuOwner>,
                      menus: Query<&mut CupertinoMenuAnchorState>,
                      portals: Query<(&mut OverlayPortal, &mut Node)>,
                      checks: Query<(&CupertinoMenuCheckGlyph, &CupertinoMenuOwner, &mut Text)>,
                      focus: Option<ResMut<InputFocus>>,
                      commands: Commands| {
                    on_menu_event(
                        event,
                        menu_root,
                        menu_trigger,
                        parts,
                        owners,
                        menus,
                        portals,
                        checks,
                        focus,
                        commands,
                    );
                },
            );
        }

        // Item labels are not theme-bound in Flutter: `_resolveDefaultTextStyle`
        // (`cupertino/menu_anchor.dart:1949-1965`) resolves `_DynamicTypeStyle.body`
        // (17 pt forced size, `-0.43` tracking at scale 1.0, regular weight,
        // `_kDefaultTextColor`; `systemGrey` when the item is disabled).
        // Mirror those constants here — the theme's `text` style above must
        // not leak into the items.
        let item_color = if self.disabled {
            CupertinoColors::SYSTEM_GREY
        } else {
            MENU_ITEM_TEXT_COLOR
        };
        let item_font_size = theme.scaled_font_size(MENU_FONT_DP);
        let item_line_height = item_font_size * MENU_ITEM_LINE_HEIGHT;
        // A text node ignores its own `align_items`, so the padding centres
        // the label and fills the row up to the item height, as in Flutter's
        // `_resolvePadding` (`:2185-2188`).
        let item_padding = ((MENU_ITEM_HEIGHT_DP - item_line_height) / 2.0).max(0.0);
        // `_resolveLeadingWidth` (`:2151-2155`): room for the checkmark.
        let leading_width = item_line_height + 10.0;

        // Flutter lays the items out in a `SingleChildScrollView` under
        // the width-tight panel constraints (`cupertino/menu_anchor.dart:
        // 1062-1113`): long menus scroll instead of clipping. The
        // foundation vertical `ScrollView` is the Bevy equivalent; its
        // root shrinks under the panel's viewport-derived max height
        // (applied by the size sync) while the content column keeps
        // its intrinsic height.
        let scroll_labels = self.items.clone();
        let scroll_selected = self.selected_index;
        let scroll_disabled = self.disabled;
        let scroll_theme = theme.clone();
        let mut scroll_view = ScrollView::new(ScrollAxis::Vertical);
        scroll_view.style_mut().width = Val::Percent(100.0);
        scroll_view.style_mut().flex_shrink = 1.0;
        scroll_view.style_mut().min_height = Val::Px(0.0);
        let element = AnyUiElement::from_fn(move |commands, parent| {
            let Some(parent) = parent else {
                return Entity::PLACEHOLDER;
            };
            let content = commands
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        ..Node::default()
                    },
                    ChildOf(parent),
                ))
                .id();
            for (index, label) in scroll_labels.iter().enumerate() {
                let selected = scroll_selected == Some(index);
                // Menu semantics: menuitem role with the selected state and
                // the item label (kept in sync on selection/label change by
                // the sync system).
                let item_a11y = SemanticsProperties::new(Role::MenuItem)
                    .label(label.as_str())
                    .selected(selected);
                // The checkmark is a sibling of the label: Bevy does not
                // measure the text of a node with children.
                let row = commands
                    .spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            ..Node::default()
                        },
                        ChildOf(content),
                    ))
                    .id();
                let item = commands
                    .spawn((
                        CupertinoControlPart::MenuItem(index),
                        CupertinoMenuOwner(root),
                        Text::new(label.clone()),
                        TextFont {
                            font_size: FontSize::Px(item_font_size),
                            // `_DynamicTypeStyle.body` sets no weight: regular.
                            weight: FontWeight::NORMAL,
                            ..TextFont::default()
                        },
                        LetterSpacing::Px(MENU_ITEM_LETTER_SPACING_DP),
                        LineHeight::Px(item_line_height),
                        // Flutter's menu dynamic-type style sets a
                        // height ratio with no leading distribution,
                        // so it is proportional (issue #345).
                        UiProportionalLeading,
                        TextColor(scroll_theme.resolved_color(&item_color)),
                        CupertinoTextColor(item_color),
                        // WP-25-7/F-11: rows carry only the native menu
                        // item (the Md3 pattern). `Button` as well made
                        // both click observers emit `Activate` for one
                        // click; `UiMenuItem` alone gets press/click
                        // activation, Enter/Space activation and the
                        // `MenuEvent` close sequence from `MenuPlugin`.
                        UiMenuItem,
                        PickingInteraction::default(),
                        Pickable::default(),
                        // No focus halo on items (CUP-21): Flutter
                        // menu items paint no keyboard focus ring;
                        // the active item paints its selected fill.
                        item_a11y,
                        Node {
                            padding: UiRect::new(
                                Val::Px(leading_width),
                                Val::Px(16.0),
                                Val::Px(item_padding),
                                Val::Px(item_padding),
                            ),
                            ..Node::default()
                        },
                        ChildOf(row),
                    ))
                    .id();
                let glyph = spawn_text(
                    commands,
                    row,
                    if selected { "\u{2713}" } else { "" },
                    item_font_size,
                    FontWeight::NORMAL,
                    item_color,
                    &scroll_theme,
                );
                commands.entity(glyph).insert((
                    CupertinoMenuCheckGlyph(index),
                    CupertinoMenuOwner(root),
                    Pickable::IGNORE,
                    TextLayout::justify(Justify::Center),
                    LineHeight::Px(item_line_height),
                    UiProportionalLeading,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(item_padding),
                        width: Val::Px(leading_width),
                        ..Node::default()
                    },
                ));
                // Tab stops are owned by the anchor sync (WP-25-7/F-11):
                // while the menu is mounted every enabled row carries
                // `TabIndex(0)` — the value the native modal-group
                // navigation gathers and steps — and no row is a stop
                // while closed or disabled. A disabled menu's items
                // are interaction-disabled from spawn.
                if scroll_disabled {
                    commands.entity(item).insert(InteractionDisabled);
                }
                commands
                    .entity(item)
                    .observe(on_menu_item_activate)
                    .observe(on_menu_item_focused_input)
                    .observe(on_menu_item_press)
                    .observe(on_menu_item_swipe_enter);
            }
            content
        });
        let _scroll_root = scroll_view.child(element).spawn_into(commands, Some(panel));

        if self.disabled {
            commands
                .entity(trigger)
                .insert((InteractionDisabled, UiOpacity(0.5)));
        } else {
            commands
                .entity(trigger)
                .insert((TabIndex(0), CupertinoFocusHalo));
        }
        commands.entity(trigger).observe(on_menu_trigger_activate);

        commands.entity(root).insert(CupertinoMenuAnchorState {
            open: false,
            selected_index: self.selected_index,
            disabled: self.disabled,
            active_index: self.selected_index,
            item_count: self.items.len(),
            type_ahead_buffer: String::new(),
            type_ahead_secs: 0.0,
            portal: Some(portal),
            host: Some(host),
            panel: Some(panel),
            authored_width_dp: authored_width,
            consume_outside_taps: self.consume_outside_taps,
            overlay_padding_dp: overlay_padding,
            progress: SpringScalar::new(0.0)
                .with_params(MENU_ANCHOR_REVERSE_STIFFNESS, MENU_ANCHOR_REVERSE_DAMPING),
            closing: false,
        });
        root
    }
}

impl Default for CupertinoMenuAnchor {
    fn default() -> Self {
        Self::new("Menu")
    }
}
