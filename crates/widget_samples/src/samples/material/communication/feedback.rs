//! Banner, circle avatar, snackbar, and snackbar queue samples
//! (MD3-C02, MD3-C03, MD3-C07, MD3-C08).

use bevy::ecs::hierarchy::Children;
use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::components::communication::{
    DismissReason, Md3Banner, Md3BannerActionPressed, Md3BannerTransition, Md3CircleAvatar,
    Md3CircleAvatarState, Md3Dismissed, Md3Snackbar, Md3SnackbarEntry, Md3SnackbarQueue,
    Md3SnackbarShown,
};
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::{Md3IconId, Md3Theme, material_symbol_glyph};

use super::helpers;
use crate::runtime::SampleContext;

/// MD3-C02: persistent banners with one action, a leading icon, multiple
/// actions, forced-below actions, and dismiss/restore controls.
pub(super) fn spawn_banner(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Banner",
        "Persistent Material banners with single and multiple actions, leading icons, forced below actions, and show/dismiss transitions.",
    );
    let status = helpers::status(
        cx,
        page,
        "Press a banner action to see its banner action event here.",
    );

    let section = helpers::section(cx, page, "Banners");
    let row = helpers::row(cx, section);
    let cell = banner_cell(cx, row);
    let first = Md3Banner::new("You are offline.")
        .with_action("Retry")
        .spawn(cx.commands, cell, cx.md3_theme);
    let cell = banner_cell(cx, row);
    let second = Md3Banner::new("Your draft is stored locally and will sync when you reconnect.")
        .with_leading(material_symbol_glyph(&Md3IconId::Info))
        .with_action("Dismiss")
        .spawn(cx.commands, cell, cx.md3_theme);
    let cell = banner_cell(cx, row);
    let third = Md3Banner::new("A new version is available.")
        .with_actions(["Later", "Update"])
        .spawn(cx.commands, cell, cx.md3_theme);
    let cell = banner_cell(cx, row);
    let fourth = Md3Banner::new("Your session expires in five minutes.")
        .with_action("Stay signed in")
        .force_actions_below(true)
        .spawn(cx.commands, cell, cx.md3_theme);
    let banners = [
        ("Offline banner", first, "Retry"),
        ("Leading icon banner", second, "Dismiss"),
        ("Two action banner", third, "Later"),
        ("Forced below banner", fourth, "Stay signed in"),
    ];
    for (name, banner, action) in banners {
        cx.commands.entity(banner).observe(
            move |event: On<Md3BannerActionPressed>, mut texts: Query<&mut Text>| {
                helpers::update_status(
                    &mut texts,
                    status,
                    format!(
                        "{name}: action \"{}\" (#{}) pressed (prompt was \"{action}\")",
                        event.label, event.index
                    ),
                );
            },
        );
    }

    let controls = helpers::section(cx, page, "Transitions");
    let row = helpers::row(cx, controls);
    let dismiss = helpers::action_button(cx, row, "Dismiss first banner");
    cx.commands.entity(dismiss).observe(
        move |_: On<Activate>,
              mut transitions: Query<&mut Md3BannerTransition>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut transition) = transitions.get_mut(first) {
                transition.begin_exit();
            }
            helpers::update_status(&mut texts, status, "Dismissing the first banner");
        },
    );
    let restore = helpers::action_button(cx, row, "Restore first banner");
    cx.commands.entity(restore).observe(
        move |_: On<Activate>,
              mut transitions: Query<&mut Md3BannerTransition>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut transition) = transitions.get_mut(first) {
                transition.show();
            }
            helpers::update_status(&mut texts, status, "Restoring the first banner");
        },
    );
}

/// Spawns a half-width column that holds one banner.
fn banner_cell(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    cx.commands
        .spawn((
            Node {
                width: Val::Percent(47.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// MD3-C03: circle avatars in several sizes and colours with an interactive
/// profile avatar that animates diameter and initials.
pub(super) fn spawn_circle_avatar(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3CircleAvatar",
        "Circle avatars with initials in several diameters, custom container colours, and a live profile switcher that animates diameter.",
    );
    let status = helpers::status(cx, page, "Click Switch profile to change the avatar.");

    let variants = helpers::section(cx, page, "Variants");
    let row = helpers::row(cx, variants);
    let scheme = cx.md3_theme.color_scheme();
    for (caption, avatar) in [
        (
            "Small 32",
            Md3CircleAvatar::new()
                .with_radius(16.0)
                .with_initials("AB")
                .with_label("Small avatar"),
        ),
        (
            "Default 40",
            Md3CircleAvatar::new()
                .with_initials("AB")
                .with_label("Default avatar"),
        ),
        (
            "Medium 48",
            Md3CircleAvatar::new()
                .with_radius(24.0)
                .with_initials("CD")
                .with_label("Medium avatar"),
        ),
        (
            "Large 56",
            Md3CircleAvatar::new()
                .with_radius(28.0)
                .with_initials("EF")
                .with_label("Large avatar"),
        ),
        (
            "Custom colours",
            Md3CircleAvatar::new()
                .with_initials("GH")
                .with_label("Custom avatar")
                .with_background_color(scheme.tertiary_container)
                .with_foreground_color(scheme.on_tertiary_container),
        ),
    ] {
        let item = cx
            .commands
            .spawn((
                Node {
                    width: Val::Px(110.0),
                    max_width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(6.0),
                    ..default()
                },
                ChildOf(row),
            ))
            .id();
        let _ = avatar.spawn(cx.commands, item, cx.md3_theme);
        helpers::caption(cx, item, caption);
    }

    let interactive = helpers::section(cx, page, "Interactive profile");
    let row = helpers::row(cx, interactive);
    let avatar = Md3CircleAvatar::new()
        .with_radius(24.0)
        .with_initials("AB")
        .with_label("Ada Byron")
        .spawn(cx.commands, row, cx.md3_theme);
    cx.commands
        .entity(page)
        .insert(AvatarDemo { index: 0, avatar });

    let switch = helpers::action_button(cx, row, "Switch profile");
    cx.commands.entity(switch).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut AvatarDemo>,
              mut states: Query<&mut Md3CircleAvatarState>,
              children: Query<&Children>,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.get_mut(page) else {
                return;
            };
            let profiles = [
                ("AB", "Ada Byron", 48.0),
                ("GH", "Grace Hopper", 56.0),
                ("AT", "Alan Turing", 40.0),
                ("KJ", "Katherine Johnson", 48.0),
            ];
            demo.index = (demo.index + 1) % profiles.len();
            let (initials, name, diameter) = profiles[demo.index];
            if let Ok(mut state) = states.get_mut(demo.avatar) {
                state.initials = Some(String::from(initials));
                state.label = Some(String::from(name));
                state.min_diameter_dp = diameter;
                state.max_diameter_dp = Some(diameter);
            }
            if let Ok(kids) = children.get(demo.avatar)
                && let Some(label_entity) = kids.iter().next()
                && let Ok(mut text) = texts.get_mut(label_entity)
            {
                text.0 = String::from(initials);
            }
            helpers::update_status(
                &mut texts,
                status,
                format!("Profile: {name} ({diameter:.0} dp avatar)"),
            );
        },
    );
    let message = helpers::action_button(cx, row, "Message");
    helpers::observe_activate(cx, message, status, "Message action");
    let call = helpers::action_button(cx, row, "Call");
    helpers::observe_activate(cx, call, status, "Call action");
}

/// Tracks which profile the interactive circle avatar is showing.
#[derive(Component)]
struct AvatarDemo {
    index: usize,
    avatar: Entity,
}

/// MD3-C07: standalone snackbars with fixed or floating placement, actions,
/// close controls, and exit transitions.
pub(super) fn spawn_snackbar(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Snackbar",
        "Fixed and floating snackbars with actions and close controls. Dismiss one from its action or close button to see its exit transition.",
    );
    let status = helpers::status(
        cx,
        page,
        "A floating snackbar with action and close controls is shown below.",
    );

    let host = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                row_gap: Val::Px(8.0),
                margin: UiRect::top(Val::Px(4.0)),
                ..default()
            },
            ChildOf(page),
        ))
        .id();
    let mut showcase = SnackbarShowcase { host, active: None };
    replace_snackbar(
        cx.commands,
        cx.md3_theme,
        &mut showcase,
        page,
        status,
        SnackbarKind::FloatingActionClose,
    );
    cx.commands.entity(page).insert(showcase);

    let triggers = helpers::section(cx, page, "Trigger variants");
    let row = helpers::row(cx, triggers);
    for kind in [
        SnackbarKind::FixedAction,
        SnackbarKind::FixedClose,
        SnackbarKind::FloatingAction,
        SnackbarKind::FloatingActionClose,
    ] {
        let button = helpers::action_button(cx, row, kind.caption());
        cx.commands.entity(button).observe(
            move |_: On<Activate>,
                  mut showcases: Query<&mut SnackbarShowcase>,
                  mut texts: Query<&mut Text>,
                  theme: Res<Md3Theme>,
                  mut commands: Commands| {
                let Ok(mut showcase) = showcases.get_mut(page) else {
                    return;
                };
                replace_snackbar(&mut commands, &theme, &mut showcase, page, status, kind);
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Showing snackbar: {}", kind.caption()),
                );
            },
        );
    }
}

/// Tracks the host container and the currently visible snackbar.
#[derive(Component)]
struct SnackbarShowcase {
    host: Entity,
    active: Option<Entity>,
}

/// The snackbar variants offered by the standalone snackbar sample.
#[derive(Clone, Copy)]
enum SnackbarKind {
    FixedAction,
    FixedClose,
    FloatingAction,
    FloatingActionClose,
}

impl SnackbarKind {
    /// Returns the button caption for this snackbar variant.
    const fn caption(self) -> &'static str {
        match self {
            Self::FixedAction => "Fixed + action",
            Self::FixedClose => "Fixed + close",
            Self::FloatingAction => "Floating + action",
            Self::FloatingActionClose => "Floating + action + close",
        }
    }
}

/// Builds the snackbar for `kind` and returns it with its message.
fn snackbar_builder(kind: SnackbarKind) -> (Md3Snackbar, &'static str) {
    match kind {
        SnackbarKind::FixedAction => (
            Md3Snackbar::new("Draft saved").with_action("Undo"),
            "Draft saved",
        ),
        SnackbarKind::FixedClose => (
            Md3Snackbar::new("Connection restored").with_close_icon(),
            "Connection restored",
        ),
        SnackbarKind::FloatingAction => (
            Md3Snackbar::new("Changes synced")
                .floating()
                .with_action("View"),
            "Changes synced",
        ),
        SnackbarKind::FloatingActionClose => (
            Md3Snackbar::new("Message archived")
                .floating()
                .with_action("Undo")
                .with_close_icon(),
            "Message archived",
        ),
    }
}

/// Returns a short human-readable label for a dismiss reason.
fn reason_label(reason: DismissReason) -> &'static str {
    match reason {
        DismissReason::Action => "action",
        DismissReason::Swipe => "swipe",
        DismissReason::Escape => "escape key",
        DismissReason::OutsideClick => "outside click",
        DismissReason::Back => "back",
        _ => "dismissed",
    }
}

/// Replaces the visible snackbar with one of `kind` and wires its shown and dismissed events.
fn replace_snackbar(
    commands: &mut Commands<'_, '_>,
    theme: &Md3Theme,
    showcase: &mut SnackbarShowcase,
    page: Entity,
    status: Entity,
    kind: SnackbarKind,
) {
    if let Some(active) = showcase.active.take() {
        commands.entity(active).try_despawn();
    }
    let (builder, message) = snackbar_builder(kind);
    let surface = builder.spawn(commands, showcase.host, theme);
    showcase.active = Some(surface);
    commands.entity(surface).observe(
        move |_: On<Md3SnackbarShown>, mut texts: Query<&mut Text>| {
            helpers::update_status(&mut texts, status, format!("Snackbar shown: {message}"));
        },
    );
    commands.entity(surface).observe(
        move |dismissed: On<Md3Dismissed>,
              mut showcases: Query<&mut SnackbarShowcase>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut showcase) = showcases.get_mut(page)
                && showcase.active == Some(dismissed.entity)
            {
                showcase.active = None;
            }
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Dismissed \"{message}\" via {}",
                    reason_label(dismissed.reason)
                ),
            );
        },
    );
}

/// MD3-C08: a real `Md3SnackbarQueue` FIFO with push, timer-expiry, dismiss,
/// and clear controls rendered through sniffed front-entry surfaces.
pub(super) fn spawn_snackbar_queue(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3SnackbarQueue",
        "A Material snackbar queue showing its front entry while new messages wait behind it. Push, expire, dismiss, and clear entries.",
    );
    let status = helpers::status(
        cx,
        page,
        "The queue starts with two entries; use the controls to manage the FIFO.",
    );

    let host = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                row_gap: Val::Px(8.0),
                margin: UiRect::top(Val::Px(4.0)),
                ..default()
            },
            ChildOf(page),
        ))
        .id();

    let mut queue = Md3SnackbarQueue::default();
    let _ = queue.push(
        Md3Snackbar::new("Draft saved")
            .with_action("Undo")
            .persist(false)
            .with_duration(4.0),
    );
    let _ = queue.push(
        Md3Snackbar::new("Changes synced")
            .with_close_icon()
            .persist(false)
            .with_duration(4.0),
    );
    let mut demo = QueueDemo {
        queue,
        host,
        status,
        active: None,
        active_id: None,
    };
    refresh_queue_front(cx.commands, cx.md3_theme, &mut demo, page);
    cx.commands.entity(page).insert(demo);

    let controls = helpers::section(cx, page, "Queue controls");
    let row = helpers::row(cx, controls);
    let push_one = helpers::action_button(cx, row, "Queue message");
    cx.commands.entity(push_one).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut QueueDemo>,
              mut texts: Query<&mut Text>,
              theme: Res<Md3Theme>,
              mut commands: Commands| {
            let Ok(mut demo) = demos.get_mut(page) else {
                return;
            };
            let id = demo.queue.push(
                Md3Snackbar::new("Message queued")
                    .with_action("Dismiss")
                    .persist(false)
                    .with_duration(4.0),
            );
            refresh_queue_front(&mut commands, &theme, &mut demo, page);
            helpers::update_status(
                &mut texts,
                demo.status,
                format!("Queued #{id} · {}", queue_summary(&demo)),
            );
        },
    );
    let push_two = helpers::action_button(cx, row, "Queue second");
    cx.commands.entity(push_two).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut QueueDemo>,
              mut texts: Query<&mut Text>,
              theme: Res<Md3Theme>,
              mut commands: Commands| {
            let Ok(mut demo) = demos.get_mut(page) else {
                return;
            };
            let id = demo.queue.push(
                Md3Snackbar::new("Another update")
                    .with_close_icon()
                    .persist(false)
                    .with_duration(4.0),
            );
            refresh_queue_front(&mut commands, &theme, &mut demo, page);
            helpers::update_status(
                &mut texts,
                demo.status,
                format!("Queued #{id} · {}", queue_summary(&demo)),
            );
        },
    );
    let expire = helpers::action_button(cx, row, "Advance timer 5 s");
    cx.commands.entity(expire).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut QueueDemo>,
              mut texts: Query<&mut Text>,
              theme: Res<Md3Theme>,
              mut commands: Commands| {
            let Ok(mut demo) = demos.get_mut(page) else {
                return;
            };
            let expired = demo.queue.advance_timer(5.0);
            let status = demo.status;
            refresh_queue_front(&mut commands, &theme, &mut demo, page);
            let note = expired.map_or_else(
                || String::from("Current entry still waiting"),
                |entry| format!("Expired #{}: {}", entry.id, entry.message),
            );
            helpers::update_status(
                &mut texts,
                status,
                format!("{note} · {}", queue_summary(&demo)),
            );
        },
    );
    let dismiss = helpers::action_button(cx, row, "Dismiss current");
    cx.commands.entity(dismiss).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut QueueDemo>,
              mut texts: Query<&mut Text>,
              theme: Res<Md3Theme>,
              mut commands: Commands| {
            let Ok(mut demo) = demos.get_mut(page) else {
                return;
            };
            let removed = demo.queue.dismiss_current();
            let status = demo.status;
            refresh_queue_front(&mut commands, &theme, &mut demo, page);
            let note = removed.map_or_else(
                || String::from("Queue was empty"),
                |entry| format!("Dismissed #{}: {}", entry.id, entry.message),
            );
            helpers::update_status(
                &mut texts,
                status,
                format!("{note} · {}", queue_summary(&demo)),
            );
        },
    );
    let clear = helpers::action_button(cx, row, "Clear queue");
    cx.commands.entity(clear).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut QueueDemo>,
              mut texts: Query<&mut Text>,
              theme: Res<Md3Theme>,
              mut commands: Commands| {
            let Ok(mut demo) = demos.get_mut(page) else {
                return;
            };
            demo.queue.clear();
            let status = demo.status;
            refresh_queue_front(&mut commands, &theme, &mut demo, page);
            helpers::update_status(
                &mut texts,
                status,
                format!("Queue cleared · {}", queue_summary(&demo)),
            );
        },
    );
}

/// State for the snackbar queue sample: the queue, its host, and the front surface.
#[derive(Component)]
struct QueueDemo {
    queue: Md3SnackbarQueue,
    host: Entity,
    status: Entity,
    active: Option<Entity>,
    active_id: Option<u64>,
}

/// Formats the front entry, waiting count, and next id of a queue.
fn queue_summary(demo: &QueueDemo) -> String {
    let front = demo.queue.current().map_or_else(
        || String::from("none"),
        |entry| format!("#{} {}", entry.id, entry.message),
    );
    let waiting = demo.queue.len().saturating_sub(1);
    format!(
        "Front: {front} | waiting: {waiting} | next id: {}",
        demo.queue.next_id()
    )
}

/// Rebuilds a snackbar builder from a queued entry's stored settings.
fn snackbar_from_entry(entry: &Md3SnackbarEntry) -> Md3Snackbar {
    let mut builder = Md3Snackbar::new(entry.message.clone())
        .with_behavior(entry.behavior)
        .dismiss_direction(entry.dismiss_direction)
        .show_close_icon(entry.show_close_icon);
    if let Some(action) = &entry.action {
        builder = builder
            .with_action(action.label.clone())
            .action_enabled(action.enabled);
    }
    if entry.persist {
        builder = builder.persistent();
    } else if let Some(duration) = entry.duration_secs {
        builder = builder.with_duration(duration).persist(false);
    }
    builder
}

/// Shows the queue's front entry, replacing the previous surface when the front changes.
fn refresh_queue_front(
    commands: &mut Commands<'_, '_>,
    theme: &Md3Theme,
    demo: &mut QueueDemo,
    page: Entity,
) {
    let front_id = demo.queue.current().map(|entry| entry.id);
    if demo.active_id == front_id {
        return;
    }
    if let Some(active) = demo.active.take() {
        commands.entity(active).try_despawn();
    }
    demo.active_id = front_id;
    let status = demo.status;
    let host = demo.host;
    let Some((id, message, builder)) = demo
        .queue
        .current()
        .map(|entry| (entry.id, entry.message.clone(), snackbar_from_entry(entry)))
    else {
        return;
    };
    let surface = builder.spawn(commands, host, theme);
    demo.active = Some(surface);
    let shown_message = message.clone();
    commands.entity(surface).observe(
        move |_: On<Md3SnackbarShown>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Queue front #{id} shown: {shown_message}"),
            );
        },
    );
    commands.entity(surface).observe(
        move |dismissed: On<Md3Dismissed>,
              mut demos: Query<&mut QueueDemo>,
              mut texts: Query<&mut Text>,
              theme: Res<Md3Theme>,
              mut commands: Commands| {
            let Ok(mut demo) = demos.get_mut(page) else {
                return;
            };
            let removed = demo.queue.dismiss(id);
            if demo.active == Some(dismissed.entity) {
                demo.active = None;
                demo.active_id = None;
            }
            refresh_queue_front(&mut commands, &theme, &mut demo, page);
            let note = removed.map_or_else(
                || format!("Front #{id} dismissed"),
                |entry| format!("Dismissed #{}: {}", entry.id, entry.message),
            );
            helpers::update_status(
                &mut texts,
                demo.status,
                format!(
                    "{note} via {} · {}",
                    reason_label(dismissed.reason),
                    queue_summary(&demo)
                ),
            );
        },
    );
}
