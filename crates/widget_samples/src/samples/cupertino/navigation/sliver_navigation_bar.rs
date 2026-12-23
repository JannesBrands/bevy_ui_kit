//! `CUP-N02`: CupertinoSliverNavigationBar
//! (`cupertino-cupertinoslivernavigationbar`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoColors, CupertinoIcon, CupertinoNavBarSearchToggled,
    CupertinoSearchTextField, CupertinoSliverNavigationBar,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    SampleStatus, ensure_icon_font, spawn_caption, spawn_card, spawn_icon_button,
    spawn_scroll_body, spawn_scroll_raw, spawn_stage, spawn_status_panel, spawn_text_raw,
    spawn_text_weighted,
};

/// Holds the static label recorded when a sliver-bar action button is activated.
#[derive(Component)]
struct SliverActionLabel(&'static str);

/// Builds expanded, collapsed, and searchable sliver navigation bar previews.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoSliverNavigationBar",
        "Large-title bar with a 44 dp toolbar and 52 dp large-title section. bevy_ui has no sliver protocol, so the header is a static layout node and .collapsed() selects the 44 dp presentation explicitly.",
    );
    ensure_icon_font(cx);
    let _ = cx.commands.add_observer(on_search_toggled);
    let body = spawn_scroll_body(cx, page);

    let controls = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        controls,
        "Static header limitation & presentations",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "Expanded renders the full 96 dp header; .collapsed() shows the same title in the centred middle slot at 44 dp. Linking a foundation scroll view with .scroll_entity(view) drives the background fade, large-title transfer, and search morph as an approximation.",
    );

    let expanded_card = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        expanded_card,
        "Expanded header · scroll linked",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let stage = spawn_stage(cx, expanded_card, 260.0);
    let (scroll, scroll_body) = spawn_scroll_raw(cx.commands, None, 0.0);
    for index in 1..=18 {
        spawn_message_row(cx, scroll_body, index);
    }
    let person = spawn_action_button(cx, stage, CupertinoIcon::Person, "Profile");
    let compose = spawn_action_button(cx, stage, CupertinoIcon::Plus, "Compose");
    let bar = CupertinoSliverNavigationBar::new("Inbox")
        .leading(person)
        .trailing(compose)
        .scroll_entity(scroll)
        .spawn(cx.commands, stage, cx.cupertino_theme);
    cx.commands
        .entity(bar)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.flex_shrink = 0.0;
        });
    // Attach the scroll view after the header so the bar lays out above it.
    cx.commands.entity(scroll).insert(ChildOf(stage));
    spawn_caption(
        cx,
        expanded_card,
        "Scroll the message list: the large title transfers into the middle slot, the bar fades in its background and hairline, and the outgoing parallax is approximated by the scroll-link system.",
    );

    let collapsed_card = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        collapsed_card,
        "Collapsed header · 44 dp",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let stage = spawn_stage(cx, collapsed_card, 190.0);
    let person = spawn_action_button(cx, stage, CupertinoIcon::Person, "Account");
    let add = spawn_action_button(cx, stage, CupertinoIcon::Plus, "New message");
    let bar = CupertinoSliverNavigationBar::new("Inbox")
        .collapsed()
        .leading(person)
        .trailing(add)
        .spawn(cx.commands, stage, cx.cupertino_theme);
    cx.commands
        .entity(bar)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.flex_shrink = 0.0;
        });
    for index in 1..=3 {
        spawn_message_row(cx, stage, index);
    }
    spawn_caption(
        cx,
        collapsed_card,
        "The collapsed bar keeps only the 44 dp row; the large title moves into the centred middle slot and the 52 dp extension disappears.",
    );

    let search_card = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        search_card,
        "Searchable header · CupertinoSliverNavigationBar::search",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let stage = spawn_stage(cx, search_card, 240.0);
    let bar = CupertinoSliverNavigationBar::search(
        "Inbox",
        CupertinoSearchTextField::new().placeholder("Search messages"),
    )
    .back_button(false)
    .spawn(cx.commands, stage, cx.cupertino_theme);
    cx.commands
        .entity(bar)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.flex_shrink = 0.0;
        });
    for index in 1..=3 {
        spawn_message_row(cx, stage, index + 10);
    }
    spawn_caption(
        cx,
        search_card,
        "Tap the search field: the toolbar row, slots, and large title collapse and the Cancel button slides in over 300 ms. Tap Cancel to reverse and emit another CupertinoNavBarSearchToggled.",
    );

    spawn_status_panel(
        cx,
        controls,
        SampleStatus::new(
            "Expanded height: 96 dp · Collapsed height: 44 dp · Search adds a 36 dp field + 8 dp padding",
        ),
    );
}

/// Spawns an icon action button and tags it with `label` for the status log.
fn spawn_action_button(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    icon: CupertinoIcon,
    label: &'static str,
) -> Entity {
    let button = spawn_icon_button(cx.commands, parent, cx.cupertino_theme, icon, label);
    cx.commands
        .entity(button)
        .insert(SliverActionLabel(label))
        .observe(on_action);
    button
}

/// Spawns one fixed-height placeholder row labelled `Message {index}` under `parent`.
fn spawn_message_row(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, index: usize) {
    let row = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(32.0),
                flex_shrink: 0.0,
                align_items: AlignItems::Center,
                padding: UiRect {
                    left: Val::Px(16.0),
                    right: Val::Px(16.0),
                    ..default()
                },
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    let _ = spawn_text_raw(
        cx.commands,
        row,
        cx.cupertino_theme,
        format!("Message {index}"),
        14.0,
        400,
        CupertinoColors::LABEL,
    );
}

/// Records a sliver-bar action button activation in the status panel.
fn on_action(
    activated: On<CupertinoActivated>,
    labels: Query<&SliverActionLabel>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let Ok(label) = labels.get(activated.entity) else {
        return;
    };
    for (mut status, mut text) in &mut statuses {
        status.record(format!("{} activated", label.0));
        text.0 = status.render();
    }
}

/// Records a `CupertinoNavBarSearchToggled` event and its active flag in the status panel.
fn on_search_toggled(
    event: On<CupertinoNavBarSearchToggled>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    for (mut status, mut text) in &mut statuses {
        status.record(format!(
            "CupertinoNavBarSearchToggled · active: {}",
            event.active
        ));
        text.0 = status.render();
    }
}
