//! Leading-slot widgets of the navigation bar: the implied back and Cancel
//! buttons, and the observers that turn their activation into a back request
//! or a search toggle.

use super::nav_bar::{
    CupertinoNavBarBackButton, CupertinoNavBarBackLabel, CupertinoNavBarCancelButton,
    CupertinoNavBarLeadingButtonKind, CupertinoNavigationBarMarker,
};
use super::nav_bar_scroll::CupertinoNavBarSearchState;
use super::{
    AlignItems, BackgroundColor, ChildOf, Color, Commands, CupertinoBackRequested, CupertinoIcon,
    CupertinoNavBarLeadingKind, CupertinoThemeData, Entity, FlexDirection, JustifyContent,
    NAV_BAR_BACK_BUTTON_LEADING_INSET_DP, NAV_BAR_BACK_BUTTON_WIDTH_DP, NAV_BAR_BACK_ICON_SIZE_DP,
    Node, On, Query, TabIndex, UiButton, UiRect, Val, nav_scaled_font_size,
};
use crate::components::actions::button_semantics;
use crate::components::shared::{
    mirror_ui_rect, rtl_row_direction, spawn_icon_text, spawn_text_styled_with_size,
};
use crate::foundations::localization::CupertinoLocalizations;
use bevy::picking::events::PointerPress;
use bevy::ui_widgets::Activate;

/// Resolves the back-button label for a previous page title:
/// titles longer than 12 characters fall back to "Back"
/// (`_BackLabel`, `cupertino/nav_bar.dart:2370-2390`).
#[must_use]
pub fn nav_back_label(previous_page_title: &str) -> String {
    if previous_page_title.chars().count() > 12 {
        // Flutter falls back to the localized `backButtonLabel`
        // (`cupertino/nav_bar.dart:2380-2382`); spawn-time code has no
        // localization resource, so the English default applies.
        CupertinoLocalizations::default().back_button_label
    } else {
        previous_page_title.to_owned()
    }
}

/// Spawns the implied leading back button with its chevron glyph
/// (flipped in RTL, `cupertino/nav_bar.dart:2284-2356`) and, when a
/// previous page title is configured, its label after the chevron.
pub(super) fn spawn_back_button(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
    previous_page_title: Option<&str>,
) -> Entity {
    let button = commands
        .spawn((
            CupertinoNavBarBackButton,
            CupertinoNavBarLeadingButtonKind {
                kind: CupertinoNavBarLeadingKind::Back,
            },
            UiButton,
            TabIndex(0),
            // Flutter labels the assembled back button with the
            // localized `backButtonLabel` (`nav_bar.dart:2286-2290`);
            // spawn-time code uses the English default.
            button_semantics(
                Some(CupertinoLocalizations::default().back_button_label.as_str()),
                false,
            ),
            Node {
                min_width: Val::Px(NAV_BAR_BACK_BUTTON_WIDTH_DP),
                height: Val::Percent(100.0),
                // RTL reverses the row so the (flipped) chevron hugs
                // the start edge and the label trails it
                // (`cupertino/nav_bar.dart:2295-2305`).
                flex_direction: rtl_row_direction(theme.direction),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::FlexStart,
                padding: mirror_ui_rect(
                    UiRect::left(Val::Px(NAV_BAR_BACK_BUTTON_LEADING_INSET_DP)),
                    theme.direction,
                ),
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            ChildOf(parent),
        ))
        .id();
    commands.entity(button).observe(on_nav_leading_activated);
    // Flutter spawns `CupertinoIcons.back` (`nav_bar.dart:2336`); its
    // `matchTextDirection` flip is applied at runtime by the icon sync,
    // so a direction change after spawn mirrors it without a respawn
    // (WP-4/C-05). The spawn glyph `U+F3CF` is pixel-identical to the
    // former `ChevronBack` spawn in LTR.
    let chevron = spawn_icon_text(
        commands,
        button,
        CupertinoIcon::Back,
        NAV_BAR_BACK_ICON_SIZE_DP,
        theme.primary_color,
        theme,
    );
    // Flutter's `_BackChevron` is a tight text box with 6 dp start /
    // 2 dp end padding (`cupertino/nav_bar.dart:2363-2380`): the
    // glyph's own advance sets the width, so the back label lands
    // right after it. A fixed 30 dp centred node would push both the
    // ink and the label right by half the slack. The 30 dp height
    // stays (the glyph's line box at 30 pt). The margins are 0.5 dp
    // narrower than Flutter's on each side: Bevy's shaping advances
    // this glyph about 1 dp wider than Flutter's measured advance
    // (ink at +1px, back label at +2px in the parity pictures), and
    // the narrower margins put both back at the measured position.
    commands.entity(chevron).insert(Node {
        height: Val::Px(NAV_BAR_BACK_ICON_SIZE_DP),
        margin: mirror_ui_rect(
            UiRect::new(Val::Px(5.5), Val::Px(1.5), Val::ZERO, Val::ZERO),
            theme.direction,
        ),
        flex_shrink: 0.0,
        ..Node::default()
    });

    if let Some(title) = previous_page_title {
        let label = nav_back_label(title);
        // WP-26-5/CUP-F01: styled spawn at the nav-clamped size —
        // `navActionTextStyle` tracking (-0.41,
        // `cupertino/nav_bar.dart:2276,2291-2292` +
        // `cupertino/text_theme.dart:38` via the action delegation
        // at `text_theme.dart:422-423`) and all other facets ride it.
        let label_entity = spawn_text_styled_with_size(
            commands,
            button,
            &label,
            &theme.text_theme.nav_action,
            theme,
            nav_scaled_font_size(&theme.text_theme.nav_action, theme),
        );
        commands.entity(label_entity).insert((
            CupertinoNavBarBackLabel,
            // Flutter pads 6 dp before the back label
            // (`cupertino/nav_bar.dart:2268-2272`), directional.
            Node {
                margin: mirror_ui_rect(UiRect::left(Val::Px(6.0)), theme.direction),
                flex_shrink: 0.0,
                ..Node::default()
            },
        ));
    }
    button
}

/// Spawns the implied leading Cancel button (fullscreen-dialog
/// routes): a plain text button labelled with the localized
/// `cancelButtonLabel` (English default at spawn),
/// `cupertino/nav_bar.dart:2003-2009`.
pub(super) fn spawn_cancel_button(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
) {
    let label = CupertinoLocalizations::default().cancel_button_label;
    let button = commands
        .spawn((
            CupertinoNavBarCancelButton,
            CupertinoNavBarLeadingButtonKind {
                kind: CupertinoNavBarLeadingKind::Cancel,
            },
            UiButton,
            TabIndex(0),
            button_semantics(Some(label.as_str()), false),
            Node {
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            ChildOf(parent),
        ))
        .id();
    commands.entity(button).observe(on_nav_leading_activated);
    let _text = spawn_text_styled_with_size(
        commands,
        button,
        label.as_str(),
        &theme.text_theme.nav_action,
        theme,
        nav_scaled_font_size(&theme.text_theme.nav_action, theme),
    );
}

/// Spawns the search section's Cancel button into its animated-width
/// container (Flutter's `_CancelButton`, `nav_bar.dart:2408-2429`):
/// unscaled `navAction` text ("Cancel"), padding 0.
pub(super) fn spawn_search_cancel_button(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
) {
    let label = CupertinoLocalizations::default().cancel_button_label;
    let button = commands
        .spawn((
            UiButton,
            TabIndex(0),
            button_semantics(Some(label.as_str()), false),
            Node {
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                padding: mirror_ui_rect(UiRect::left(Val::Px(12.0)), theme.direction),
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            ChildOf(parent),
        ))
        .id();
    // Attached to the button itself (the tab-item pattern): Bevy's
    // button observers stop pointer propagation, so an ancestor
    // observer cannot rely on bubbling from the button.
    commands
        .entity(button)
        .observe(on_nav_search_cancel_activate);
    let _text = spawn_text_styled_with_size(
        commands,
        button,
        label.as_str(),
        &theme.text_theme.nav_action,
        theme,
        // `_CancelButton` wraps `MediaQuery.withNoTextScaling`
        // (`cupertino/nav_bar.dart:2417`): the authored size stands.
        theme.text_theme.nav_action.font_size.max(0.0),
    );
}

/// Nearest ancestor (or self) matching `has`, walking `ChildOf` links.
fn nearest_ancestor(
    entity: Entity,
    parents: &Query<&ChildOf>,
    mut has: impl FnMut(Entity) -> bool,
) -> Option<Entity> {
    let mut current = Some(entity);
    while let Some(candidate) = current {
        if has(candidate) {
            return Some(candidate);
        }
        current = parents.get(candidate).ok().map(ChildOf::parent);
    }
    None
}

/// Back/Cancel activation → [`CupertinoBackRequested`] (the host owns
/// the route stack and pops; Flutter's `Navigator.maybePop` at
/// `cupertino/nav_bar.dart:2315`).
fn on_nav_leading_activated(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    bars: Query<&CupertinoNavigationBarMarker>,
    kinds: Query<&CupertinoNavBarLeadingButtonKind>,
    mut commands: Commands,
) {
    let kind = kinds
        .get(activate.entity)
        .map_or(CupertinoNavBarLeadingKind::Back, |button_kind| {
            button_kind.kind
        });
    let bar = nearest_ancestor(activate.entity, &parents, |candidate| {
        bars.get(candidate).is_ok()
    })
    .unwrap_or(activate.entity);
    commands.trigger(CupertinoBackRequested {
        entity: activate.entity,
        bar,
        kind,
    });
}

/// Search-section press → activate the search morph (Flutter's
/// `GestureDetector(onTap: _onSearchFieldTap)` absorbing the field
/// while inactive, `cupertino/nav_bar.dart:2454-2468`). While active,
/// presses belong to the field/cancel and this stands down.
pub(super) fn on_nav_search_section_press(
    press: On<PointerPress>,
    parents: Query<&ChildOf>,
    mut states: Query<&mut CupertinoNavBarSearchState>,
    mut commands: Commands,
) {
    let Some(bar) = nearest_ancestor(press.entity, &parents, |candidate| {
        states.get(candidate).is_ok()
    }) else {
        return;
    };
    if let Ok(mut state) = states.get_mut(bar)
        && !state.active
    {
        super::nav_bar_scroll::toggle_search(&mut commands, bar, &mut state, true);
    }
}

/// Cancel activation → deactivate the search morph (Flutter's
/// `_CancelButton(onPressed: _onSearchFieldTap)`,
/// `cupertino/nav_bar.dart:2535`).
fn on_nav_search_cancel_activate(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    mut states: Query<&mut CupertinoNavBarSearchState>,
    mut commands: Commands,
) {
    let Some(bar) = nearest_ancestor(activate.entity, &parents, |candidate| {
        states.get(candidate).is_ok()
    }) else {
        return;
    };
    if let Ok(mut state) = states.get_mut(bar) {
        super::nav_bar_scroll::toggle_search(&mut commands, bar, &mut state, false);
    }
}
