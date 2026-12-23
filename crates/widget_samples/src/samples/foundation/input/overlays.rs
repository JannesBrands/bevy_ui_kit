//! OverlayPortal, OverlayHost/OverlayEntry, PopScope, and LayerLink samples.

use bevy::ecs::observer::On;
use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use bevy::ui::{AlignItems, JustifyContent, PositionType, UiRect, Val, ZIndex};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    FollowerLink, GestureActivated, GestureDragUpdated, LeaderLink, OverlayEntry, OverlayHost,
    OverlayOccludedNode, OverlayPortalBuilder, PopInvoked, PopScope, request_pop,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Demonstrates `OverlayPortal`: an anchored menu that closes on selection, scrim click or Escape.
pub(super) fn sample_overlayportal(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "OverlayPortal",
        "Open the anchored menu; choose an item, click outside the menu, or press Escape to close the portal.",
    );
    let holder = panel(cx, page, 360.0, 250.0);
    let status_label = status(cx, holder, "Portal closed. Click Open menu.");
    let anchor = button(cx, holder, "Open menu");
    let portal = OverlayPortalBuilder::new()
        .open(false)
        // The root is the fullscreen scrim; the 220px card below is the
        // inner anchored panel, so clicks outside the card dismiss.
        .fullscreen_scrim(true)
        .anchor(anchor)
        .anchor_below()
        .dismiss_on_scrim(true)
        .dismiss_on_escape(true)
        .w_px(220.0)
        .padding(8.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(holder));
    let menu = Column::new()
        .w_full()
        .gap(6.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(cx.commands, Some(portal));

    for label in ["Item A", "Item B"] {
        let item = InkWell::new()
            .w_full()
            .padding_xy(12.0, 8.0)
            .rounded(8.0)
            .bg(PANEL)
            .child(UiText::new(label).size(13.0).color(WHITE))
            .spawn_into(cx.commands, Some(menu));
        cx.commands.entity(item).observe(
            move |_: On<GestureActivated>,
                  mut portals: Query<&mut OverlayPortal>,
                  mut texts: Query<&mut Text>| {
                if let Ok(mut portal) = portals.get_mut(portal) {
                    portal.open = false;
                }
                set_text(
                    &mut texts,
                    status_label,
                    format!("Selected {label} — portal closed."),
                );
            },
        );
    }

    cx.commands.entity(anchor).observe(
        move |_: On<GestureActivated>,
              mut portals: Query<&mut OverlayPortal>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut portal) = portals.get_mut(portal) {
                portal.toggle();
                let message = if portal.open {
                    "Portal opened — pick an item or press Escape."
                } else {
                    "Portal closed."
                };
                set_text(&mut texts, status_label, message);
            }
        },
    );
    cx.commands.entity(portal).observe(
        move |click: On<PointerClick>,
              portals: Query<&OverlayPortal>,
              mut texts: Query<&mut Text>| {
            if click.original_event_target() == click.entity
                && portals.get(click.entity).is_ok_and(|portal| !portal.open)
            {
                set_text(&mut texts, status_label, "Portal closed by scrim click.");
            }
        },
    );
}

/// Summarizes how many entries are mounted and which of `a` or `b` is on top.
fn host_summary(host: &OverlayHost, a: Entity, b: Entity) -> String {
    let top = match host.top_entry() {
        Some(entity) if entity == a => "A",
        Some(entity) if entity == b => "B",
        Some(_) => "other",
        None => "none",
    };
    format!("Entries mounted: {} · top: {top}", host.entries().len())
}

/// Demonstrates `OverlayHost` and `OverlayEntry`, including opaque occlusion and bringing one
/// entry to the front.
pub(super) fn sample_overlayhost(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "OverlayHost + OverlayEntry",
        "Mount two overlay entries in a full-viewport host; opaque B occludes A until A is brought to front.",
    );
    let holder = panel(cx, page, 520.0, 230.0);
    let status_label = status(cx, holder, "Overlay host is empty. Click Show both.");
    let actions = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let show = button(cx, actions, "Show both");
    let front = button(cx, actions, "Bring A to front");
    let remove_b = button(cx, actions, "Remove B");
    let remove_a = button(cx, actions, "Remove A");

    let host = OverlayHost::spawn(cx.commands, Some(page));
    let entry_a = cx
        .commands
        .spawn((
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::Percent(8.0),
                top: Val::Px(140.0),
                width: Val::Px(260.0),
                max_width: Val::Percent(80.0),
                height: Val::Px(112.0),
                padding: UiRect::all(Val::Px(12.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(PURPLE),
            OverlayEntry::new(),
            ChildOf(host),
        ))
        .id();
    let entry_a_button = InkWell::new()
        .padding_xy(14.0, 8.0)
        .rounded(8.0)
        .bg(Color::srgb(0.38, 0.26, 0.56))
        .child(UiText::new("Entry A · click me").size(13.0).color(WHITE))
        .spawn_into(cx.commands, Some(entry_a));
    let entry_b = cx
        .commands
        .spawn((
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::Percent(16.0),
                top: Val::Px(190.0),
                width: Val::Px(250.0),
                max_width: Val::Percent(80.0),
                height: Val::Px(104.0),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(ACCENT3),
            OverlayEntry::new().opaque(true),
            ChildOf(host),
        ))
        .id();
    UiText::new("Entry B (opaque)")
        .size(13.0)
        .color(WHITE)
        .spawn_into(cx.commands, Some(entry_b));

    cx.commands.entity(entry_a_button).observe(
        move |_: On<GestureActivated>, mut texts: Query<&mut Text>| {
            set_text(
                &mut texts,
                status_label,
                "Entry A received a click inside the overlay host.",
            );
        },
    );
    cx.commands.entity(show).observe(
        move |_: On<GestureActivated>,
              mut hosts: Query<&mut OverlayHost>,
              mut nodes: Query<&mut Node>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut host) = hosts.get_mut(host) {
                host.remove_entry(entry_a);
                host.remove_entry(entry_b);
                if let Ok(mut node) = nodes.get_mut(entry_a) {
                    node.display = Display::Flex;
                }
                if let Ok(mut node) = nodes.get_mut(entry_b) {
                    node.display = Display::Flex;
                }
                host.insert_entry(entry_a);
                host.insert_entry(entry_b);
                let summary = host_summary(&host, entry_a, entry_b);
                set_text(
                    &mut texts,
                    status_label,
                    format!("Mounted A then B (opaque B hides A). {summary}"),
                );
            }
        },
    );
    cx.commands.entity(front).observe(
        move |_: On<GestureActivated>,
              mut hosts: Query<&mut OverlayHost>,
              mut nodes: Query<&mut Node>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut host) = hosts.get_mut(host) {
                if !host.is_mounted(entry_a) {
                    set_text(
                        &mut texts,
                        status_label,
                        "Entry A is not mounted — click Show both first.",
                    );
                    return;
                }
                host.bring_to_front(entry_a);
                let summary = host_summary(&host, entry_a, entry_b);
                set_text(
                    &mut texts,
                    status_label,
                    format!("Brought A to front — A paints above B. {summary}"),
                );
            }
        },
    );
    cx.commands.entity(remove_b).observe(
        move |_: On<GestureActivated>,
              mut hosts: Query<&mut OverlayHost>,
              mut nodes: Query<&mut Node>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut host) = hosts.get_mut(host) {
                if !host.is_mounted(entry_b) {
                    set_text(
                        &mut texts,
                        status_label,
                        "Entry B is not mounted — nothing to remove.",
                    );
                    return;
                }
                host.remove_entry(entry_b);
                if let Ok(mut node) = nodes.get_mut(entry_b) {
                    node.display = Display::None;
                }
                let summary = host_summary(&host, entry_a, entry_b);
                set_text(
                    &mut texts,
                    status_label,
                    format!("Removed B — A is onstage. {summary}"),
                );
            }
        },
    );
    cx.commands.entity(remove_a).observe(
        move |_: On<GestureActivated>,
              mut hosts: Query<&mut OverlayHost>,
              mut nodes: Query<&mut Node>,
              occluded: Query<&OverlayOccludedNode>,
              mut texts: Query<&mut Text>| {
            if let Ok(host) = hosts.get(host)
                && !host.is_mounted(entry_a)
            {
                set_text(
                    &mut texts,
                    status_label,
                    "Entry A is not mounted — nothing to remove.",
                );
                return;
            }
            if occluded.get(entry_a).is_ok() {
                set_text(
                    &mut texts,
                    status_label,
                    "Entry A is occluded below opaque B — bring A to front before removing it.",
                );
                return;
            }
            if let Ok(mut host) = hosts.get_mut(host) {
                host.remove_entry(entry_a);
                if let Ok(mut node) = nodes.get_mut(entry_a) {
                    node.display = Display::None;
                }
                let summary = host_summary(&host, entry_a, entry_b);
                set_text(&mut texts, status_label, format!("Removed A. {summary}"));
            }
        },
    );
}

/// Writes the same message into the page and dialog status labels.
fn update_pop_status(
    texts: &mut Query<&mut Text>,
    page_status: Entity,
    dialog_status: Entity,
    message: &str,
) {
    set_text(texts, page_status, message);
    set_text(texts, dialog_status, message);
}

/// Demonstrates `PopScope`: a guarded modal that vetoes Escape and scrim dismissal until unlocked.
pub(super) fn sample_popscope(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "PopScope",
        "A guarded modal: PopScope(can_pop: false) vetoes Escape and scrim clicks until it is unlocked.",
    );
    let holder = panel(cx, page, 380.0, 160.0);
    let page_status = status(
        cx,
        holder,
        "Modal open: Escape and scrim clicks are vetoed by PopScope(can_pop: false).",
    );
    let reopen = button(cx, holder, "Reopen guarded dialog");

    let mut builder = OverlayPortalBuilder::new()
        .open(true)
        .dismiss_on_scrim(true)
        .dismiss_on_escape(true)
        .can_pop(false);
    {
        let style = builder.style_mut();
        style.position_type = PositionType::Absolute;
        style.left = Val::Px(0.0);
        style.top = Val::Px(0.0);
        style.width = Val::Percent(100.0);
        style.height = Val::Percent(100.0);
        style.align_items = AlignItems::Center;
        style.justify_content = JustifyContent::Center;
        style.background = Some(Color::srgba(0.0, 0.0, 0.0, 0.5));
        style.z_index = Some(ZIndex(900));
    }
    let portal = builder.spawn_into(cx.commands, Some(cx.parent));
    let dialog = Column::new()
        .main_axis_size(MainAxisSize::Min)
        .fluid_w(380.0)
        .padding(20.0)
        .gap(10.0)
        .rounded(14.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(cx.commands, Some(portal));
    UiText::new("Guarded modal")
        .size(17.0)
        .color(WHITE)
        .spawn_into(cx.commands, Some(dialog));
    caption(
        cx,
        dialog,
        "Try Escape, click the scrim, or press Try pop. The PopScope guard vetoes dismissal.",
    );
    let dialog_status = status(
        cx,
        dialog,
        "Open: PopScope(can_pop: false) vetoes Escape and scrim clicks.",
    );
    let buttons = Row::new()
        .spacing(10.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(dialog));
    let try_pop = button(cx, buttons, "Try pop");
    let unlock = button(cx, buttons, "Unlock & close");

    cx.commands
        .entity(try_pop)
        .observe(move |_: On<GestureActivated>, mut commands: Commands| {
            request_pop(&mut commands, portal);
        });
    cx.commands.entity(unlock).observe(
        move |_: On<GestureActivated>, mut commands: Commands, mut scopes: Query<&mut PopScope>| {
            if let Ok(mut scope) = scopes.get_mut(portal) {
                scope.can_pop = true;
            }
            request_pop(&mut commands, portal);
        },
    );
    cx.commands.entity(portal).observe(
        move |event: On<PopInvoked>, mut texts: Query<&mut Text>| {
            let message = if event.did_pop {
                "Pop allowed — modal closed. Use Reopen guarded dialog to restore it."
            } else {
                "Pop vetoed by PopScope(can_pop: false) — modal stays open."
            };
            update_pop_status(&mut texts, page_status, dialog_status, message);
        },
    );
    cx.commands.entity(reopen).observe(
        move |_: On<GestureActivated>,
              mut portals: Query<&mut OverlayPortal>,
              mut scopes: Query<&mut PopScope>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut portal) = portals.get_mut(portal) {
                portal.open = true;
            }
            if let Ok(mut scope) = scopes.get_mut(portal) {
                scope.can_pop = false;
            }
            update_pop_status(
                &mut texts,
                page_status,
                dialog_status,
                "Modal reopened: PopScope(can_pop: false) vetoes dismissal again.",
            );
        },
    );
}

/// Demonstrates `LeaderLink` and `FollowerLink`: a draggable leader whose follower tracks its
/// anchor.
pub(super) fn sample_leaderlink(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "LeaderLink / FollowerLink",
        "Drag the purple leader; the orange follower keeps the shared link's anchor alignment every frame.",
    );
    let holder = panel(cx, page, 360.0, 310.0);
    let status_label = status(
        cx,
        holder,
        "Drag the leader — the follower tracks its linked anchor.",
    );
    let stage = Container::new()
        .fluid_w(340.0)
        .h_px(200.0)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .clip(true)
        .spawn_into(cx.commands, Some(holder));

    let mut leader_builder = GestureDetector::new()
        .w_px(118.0)
        .h_px(44.0)
        .rounded(10.0)
        .bg(PURPLE)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .on_drag_update(|_, _| {})
        .child(UiText::new("Drag leader").size(13.0).color(WHITE));
    {
        let style = leader_builder.style_mut();
        style.position_type = PositionType::Absolute;
        style.left = Val::Px(24.0);
        style.top = Val::Px(24.0);
    }
    let leader = leader_builder.spawn_into(cx.commands, Some(stage));
    cx.commands.entity(leader).insert(LeaderLink::new(42));

    let follower = Container::new()
        .w_px(104.0)
        .h_px(32.0)
        .rounded(8.0)
        .bg(ACCENT2)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("Follower").size(12.0).color(WHITE))
        .spawn_into(cx.commands, Some(stage));
    cx.commands.entity(follower).insert(
        FollowerLink::new(42)
            .target_anchor(Vec2::new(0.5, 0.5))
            .follower_anchor(Vec2::new(0.5, 0.0))
            .offset(Vec2::new(0.0, 18.0)),
    );

    let reset = button(cx, holder, "Reset leader position");
    cx.commands.entity(leader).observe(
        move |event: On<GestureDragUpdated>,
              mut nodes: Query<&mut Node>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut node) = nodes.get_mut(leader) {
                let left = match node.left {
                    Val::Px(value) => value,
                    _ => 24.0,
                } + event.delta.x;
                let top = match node.top {
                    Val::Px(value) => value,
                    _ => 24.0,
                } + event.delta.y;
                let left = left.clamp(8.0, 214.0);
                // Follower bottom = top + 22 (leader centre) + 18 (offset)
                // + 32 (height); cap at 120 keeps it inside the 200px stage.
                let top = top.clamp(8.0, 120.0);
                node.left = Val::Px(left);
                node.top = Val::Px(top);
                set_text(
                    &mut texts,
                    status_label,
                    format!(
                        "Leader at ({left:.0}, {top:.0}); follower aligns to leader anchor (0.5, 0.5)."
                    ),
                );
            }
        },
    );
    cx.commands.entity(reset).observe(
        move |_: On<GestureActivated>, mut nodes: Query<&mut Node>, mut texts: Query<&mut Text>| {
            if let Ok(mut node) = nodes.get_mut(leader) {
                node.left = Val::Px(24.0);
                node.top = Val::Px(24.0);
            }
            set_text(
                &mut texts,
                status_label,
                "Leader reset — follower re-anchors beneath it.",
            );
        },
    );
}
