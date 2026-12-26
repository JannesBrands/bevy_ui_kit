//! Badge, progress indicator, loading indicator, and refresh indicator
//! samples (MD3-C01, MD3-C04, MD3-C05, MD3-C06).

use bevy::ecs::hierarchy::Children;
use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy_ui_foundation::PointerSpace;
use bevy_ui_material::components::communication::{
    Md3Badge, Md3BadgeAlignment, Md3BadgeState, Md3LoadingIndicator, Md3LoadingIndicatorState,
    Md3ProgressIndicator, Md3ProgressKind, Md3ProgressState, Md3RefreshIndicator,
    Md3RefreshIndicatorState, Md3RefreshRequested, badge_count_label,
};
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::{
    Md3ButtonIcon, Md3IconId, SemanticToken, ThemeBackgroundColor, ThemeTextColor,
    material_symbol_glyph,
};

use super::helpers;
use crate::runtime::SampleContext;

/// MD3-C01: badge dot, large labels, counts, alignments, and runtime updates.
pub(super) fn spawn_badge(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Badge",
        "Small dot badges, large badges with labels, numeric counts with overflow, corner alignments, and live count updates.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click Add message to increment the unread badge, or Toggle dot.",
    );

    let variants = helpers::section(cx, page, "Variants");
    let row = helpers::row(cx, variants);
    let dot_anchor = badge_anchor(cx, row, "Dot", Md3IconId::Favorite);
    let dot_badge = Md3Badge::small().spawn(cx.commands, dot_anchor, cx.md3_theme);
    let count_anchor = badge_anchor(cx, row, "Count 3", Md3IconId::Home);
    let count_badge = Md3Badge::count(3).spawn(cx.commands, count_anchor, cx.md3_theme);
    let other_anchor = badge_anchor(cx, row, "Count 12", Md3IconId::Person);
    let _ = Md3Badge::count(12).spawn(cx.commands, other_anchor, cx.md3_theme);
    let overflow_anchor = badge_anchor(cx, row, "Overflow 999+", Md3IconId::Star);
    let _ = Md3Badge::count(1000).spawn(cx.commands, overflow_anchor, cx.md3_theme);
    let label_anchor = badge_anchor(cx, row, "Label", Md3IconId::Settings);
    let _ = Md3Badge::large("New").spawn(cx.commands, label_anchor, cx.md3_theme);
    let custom_anchor = badge_anchor(cx, row, "Custom colour", Md3IconId::Add);
    let scheme = cx.md3_theme.color_scheme();
    let _ = Md3Badge::large("9")
        .with_background_color(scheme.tertiary)
        .with_text_color(scheme.on_tertiary)
        .spawn(cx.commands, custom_anchor, cx.md3_theme);

    let alignments = helpers::section(cx, page, "Corner alignment");
    let row = helpers::row(cx, alignments);
    for (caption, alignment) in [
        ("Top start", Md3BadgeAlignment::TopStart),
        ("Bottom end", Md3BadgeAlignment::BottomEnd),
        ("Bottom start", Md3BadgeAlignment::BottomStart),
    ] {
        let anchor = badge_anchor(cx, row, caption, Md3IconId::Edit);
        let _ = Md3Badge::count(5)
            .alignment(alignment)
            .spawn(cx.commands, anchor, cx.md3_theme);
    }

    cx.commands.entity(page).insert(BadgeDemo {
        count: 3,
        count_badge,
        dot_badge,
    });

    let interactive = helpers::section(cx, page, "Interactive counter");
    let row = helpers::row(cx, interactive);
    let add = helpers::action_button(cx, row, "Add message");
    cx.commands.entity(add).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut BadgeDemo>,
              mut states: Query<&mut Md3BadgeState>,
              children: Query<&Children>,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.get_mut(page) else {
                return;
            };
            demo.count = demo.count.saturating_add(1);
            let label = badge_count_label(demo.count);
            if let Ok(mut state) = states.get_mut(demo.count_badge) {
                *state = Md3BadgeState::large(label.clone());
            }
            if let Ok(kids) = children.get(demo.count_badge)
                && let Some(label_entity) = kids.iter().next()
                && let Ok(mut text) = texts.get_mut(label_entity)
            {
                text.0 = label.clone();
            }
            helpers::update_status(&mut texts, status, format!("Unread count: {label}"));
        },
    );
    let toggle = helpers::action_button(cx, row, "Toggle dot");
    cx.commands.entity(toggle).observe(
        move |_: On<Activate>,
              demos: Query<&BadgeDemo>,
              mut nodes: Query<&mut Node>,
              mut texts: Query<&mut Text>| {
            let Ok(demo) = demos.get(page) else {
                return;
            };
            let Ok(mut node) = nodes.get_mut(demo.dot_badge) else {
                return;
            };
            node.display = if node.display == Display::None {
                Display::Flex
            } else {
                Display::None
            };
            let visible = node.display != Display::None;
            helpers::update_status(
                &mut texts,
                status,
                format!("Dot badge {}", if visible { "visible" } else { "hidden" }),
            );
        },
    );
}

/// Tracks the unread count and the badge entities updated by the badge sample.
#[derive(Component)]
struct BadgeDemo {
    count: u32,
    count_badge: Entity,
    dot_badge: Entity,
}

/// Spawns an icon anchor for a badge, with a caption underneath.
fn badge_anchor(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    caption: &str,
    icon: Md3IconId,
) -> Entity {
    let scheme = cx.md3_theme.color_scheme();
    let item = cx
        .commands
        .spawn((
            Node {
                // Audit C01-1: 72px squeezed "Overflow 999+"/"Custom colour"
                // captions onto two lines; widen so the longest caption fits.
                width: Val::Px(120.0),
                max_width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    let holder = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(48.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(48.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(item),
        ))
        .id();
    let anchor = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(40.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(40.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(20.0)),
                ..default()
            },
            BackgroundColor(scheme.surface_container_high),
            ThemeBackgroundColor::new(SemanticToken::SurfaceContainerHigh),
            ChildOf(holder),
        ))
        .id();
    cx.commands.spawn((
        Md3ButtonIcon { icon: icon.clone() },
        Text::new(material_symbol_glyph(&icon)),
        TextFont {
            font_size: FontSize::Px(cx.md3_theme.scaled_sp(20.0)),
            ..default()
        },
        TextColor(scheme.on_surface_variant),
        ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
        Pickable::IGNORE,
        ChildOf(anchor),
    ));
    helpers::caption(cx, item, caption);
    anchor
}

/// MD3-C04: linear, circular, wavy, indeterminate, and four-colour progress
/// indicators with a live controllable determinate example.
pub(super) fn spawn_progress_indicator(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3ProgressIndicator",
        "Determinate and indeterminate linear and circular progress, with flat and Expressive wavy tracks plus a four-colour spinner.",
    );
    let status = helpers::status(
        cx,
        page,
        "Use the buttons to advance, reset, or toggle the interactive indicator.",
    );

    let interactive = helpers::section(cx, page, "Interactive determinate linear");
    let stack = helpers::column(cx, interactive);
    let stage = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(280.0),
                max_width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                ..default()
            },
            ChildOf(stack),
        ))
        .id();
    let indicator = Md3ProgressIndicator::linear()
        .determinate(0.25)
        .with_track_height(8.0)
        .with_end_stop()
        .spawn(cx.commands, stage, cx.md3_theme);
    let caption = helpers::caption(cx, stage, "Animated linear progress bar");
    let row = helpers::row(cx, stack);

    let advance = helpers::action_button(cx, row, "Advance 10%");
    cx.commands.entity(advance).observe(
        move |_: On<Activate>,
              mut states: Query<&mut Md3ProgressState>,
              mut texts: Query<&mut Text>,
              children: Query<&Children>| {
            let Ok(mut state) = states.get_mut(indicator) else {
                return;
            };
            let next = (state.value().unwrap_or(0.0) + 0.1).min(1.0);
            state.kind = Md3ProgressKind::Determinate(next);
            set_progress_mode_texts(&mut texts, &children, interactive, caption, false);
            helpers::update_status(
                &mut texts,
                status,
                format!("Linear progress: {}%", (next * 100.0).round() as u32),
            );
        },
    );
    let reset = helpers::action_button(cx, row, "Reset");
    cx.commands.entity(reset).observe(
        move |_: On<Activate>,
              mut states: Query<&mut Md3ProgressState>,
              mut texts: Query<&mut Text>,
              children: Query<&Children>| {
            let Ok(mut state) = states.get_mut(indicator) else {
                return;
            };
            state.kind = Md3ProgressKind::Determinate(0.0);
            set_progress_mode_texts(&mut texts, &children, interactive, caption, false);
            helpers::update_status(&mut texts, status, "Linear progress: 0%");
        },
    );
    let toggle = helpers::action_button(cx, row, "Toggle indeterminate");
    cx.commands.entity(toggle).observe(
        move |_: On<Activate>,
              mut states: Query<&mut Md3ProgressState>,
              mut texts: Query<&mut Text>,
              children: Query<&Children>| {
            let Ok(mut state) = states.get_mut(indicator) else {
                return;
            };
            if state.is_indeterminate() {
                state.kind = Md3ProgressKind::Determinate(0.5);
                set_progress_mode_texts(&mut texts, &children, interactive, caption, false);
                helpers::update_status(&mut texts, status, "Linear progress: determinate 50%");
            } else {
                state.kind = Md3ProgressKind::Indeterminate;
                set_progress_mode_texts(&mut texts, &children, interactive, caption, true);
                helpers::update_status(&mut texts, status, "Linear progress: indeterminate");
            }
        },
    );

    let linear = helpers::section(cx, page, "Linear indicators");
    let row = helpers::row(cx, linear);
    spawn_linear_item(
        cx,
        row,
        "Determinate",
        Md3ProgressIndicator::linear()
            .determinate(0.45)
            .with_track_height(6.0)
            .with_end_stop(),
    );
    spawn_linear_item(
        cx,
        row,
        "Indeterminate",
        Md3ProgressIndicator::linear()
            .indeterminate()
            .with_track_height(6.0),
    );
    spawn_linear_item(
        cx,
        row,
        "Wavy determinate",
        Md3ProgressIndicator::linear()
            .determinate(0.65)
            .wavy()
            .with_track_height(6.0)
            .with_end_stop(),
    );
    spawn_linear_item(
        cx,
        row,
        "Wavy indeterminate",
        Md3ProgressIndicator::linear()
            .indeterminate()
            .wavy()
            .with_track_height(6.0),
    );

    let circular = helpers::section(cx, page, "Circular indicators");
    let row = helpers::row(cx, circular);
    spawn_circular_item(
        cx,
        row,
        "Determinate",
        Md3ProgressIndicator::circular()
            .determinate(0.7)
            .with_size(48.0),
    );
    spawn_circular_item(
        cx,
        row,
        "Indeterminate",
        Md3ProgressIndicator::circular()
            .indeterminate()
            .with_size(48.0),
    );
    spawn_circular_item(
        cx,
        row,
        "Four-colour",
        Md3ProgressIndicator::circular()
            .indeterminate()
            .four_color()
            .with_size(48.0),
    );
    spawn_circular_item(
        cx,
        row,
        "Wavy determinate",
        Md3ProgressIndicator::circular()
            .determinate(0.6)
            .wavy()
            .with_size(48.0),
    );
}

/// Audit C04-1: keeps the interactive section heading (first text child of
/// the section column) and its caption in step with the indicator mode.
fn set_progress_mode_texts(
    texts: &mut Query<&mut Text>,
    children: &Query<&Children>,
    section: Entity,
    caption: Entity,
    indeterminate: bool,
) {
    if let Ok(kids) = children.get(section)
        && let Some(heading) = kids.iter().next()
        && let Ok(mut text) = texts.get_mut(heading)
    {
        text.0 = if indeterminate {
            "Interactive indeterminate linear".to_owned()
        } else {
            "Interactive determinate linear".to_owned()
        };
    }
    if let Ok(mut text) = texts.get_mut(caption) {
        text.0 = if indeterminate {
            "Animated linear progress bar (indeterminate)".to_owned()
        } else {
            "Animated linear progress bar".to_owned()
        };
    }
}

/// Spawns one captioned linear progress indicator in a column.
fn spawn_linear_item(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    caption: &str,
    indicator: Md3ProgressIndicator,
) {
    let item = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(190.0),
                max_width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(6.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    let _ = indicator.spawn(cx.commands, item, cx.md3_theme);
    helpers::caption(cx, item, caption);
}

/// Spawns one captioned circular progress indicator in a column.
fn spawn_circular_item(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    caption: &str,
    indicator: Md3ProgressIndicator,
) {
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
            ChildOf(parent),
        ))
        .id();
    let _ = indicator.spawn(cx.commands, item, cx.md3_theme);
    helpers::caption(cx, item, caption);
}

/// MD3-C05: contained and uncontained Expressive loading indicators with
/// pause/resume controls.
pub(super) fn spawn_loading_indicator(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3LoadingIndicator",
        "Contained and uncontained Expressive loading indicators: a filled shape morphing through seven shapes while it rotates, pausable and resumable.",
    );
    let status = helpers::status(
        cx,
        page,
        "The indicators animate continuously; pause or resume them below.",
    );

    let section = helpers::section(cx, page, "Variants");
    let row = helpers::row(cx, section);
    for (caption, indicator) in [
        ("Contained", Md3LoadingIndicator::contained()),
        ("Uncontained", Md3LoadingIndicator::uncontained()),
        (
            "Contained paused",
            Md3LoadingIndicator::contained().inactive(),
        ),
        (
            "Uncontained paused",
            Md3LoadingIndicator::uncontained().inactive(),
        ),
    ] {
        let item = cx
            .commands
            .spawn((
                Node {
                    width: Val::Px(140.0),
                    max_width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(6.0),
                    ..default()
                },
                ChildOf(row),
            ))
            .id();
        let _ = indicator.spawn(cx.commands, item, cx.md3_theme);
        helpers::caption(cx, item, caption);
    }

    let controls = helpers::section(cx, page, "Animation controls");
    let row = helpers::row(cx, controls);
    let pause = helpers::action_button(cx, row, "Pause all");
    cx.commands.entity(pause).observe(
        move |_: On<Activate>,
              mut states: Query<&mut Md3LoadingIndicatorState>,
              mut texts: Query<&mut Text>| {
            for mut state in &mut states {
                state.set_active(false);
            }
            helpers::update_status(&mut texts, status, "Loading indicators paused");
        },
    );
    let resume = helpers::action_button(cx, row, "Resume all");
    cx.commands.entity(resume).observe(
        move |_: On<Activate>,
              mut states: Query<&mut Md3LoadingIndicatorState>,
              mut texts: Query<&mut Text>| {
            for mut state in &mut states {
                state.set_active(true);
            }
            helpers::update_status(&mut texts, status, "Loading indicators animating");
        },
    );
}

/// MD3-C06: live pull-to-refresh indicator state machine controls.
pub(super) fn spawn_refresh_indicator(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3RefreshIndicator",
        "A pull-to-refresh indicator whose drag, arm, snap, refreshing, done, and cancel states are driven by real controls.",
    );
    let status = helpers::status(
        cx,
        page,
        "Drag down inside the stage to pull, or use the buttons below.",
    );

    let section = helpers::section(cx, page, "Refresh indicator");
    let stack = helpers::column(cx, section);
    let visual = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(280.0),
                max_width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(6.0),
                ..default()
            },
            ChildOf(stack),
        ))
        .id();
    let stage = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(160.0),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(cx.md3_theme.color_scheme().surface_container_low),
            Pickable::default(),
            ChildOf(visual),
        ))
        .id();
    // 400 dp extent: the drag extent (25%) is a 100 dp pull.
    let indicator = Md3RefreshIndicator::new()
        .with_container_extent(400.0)
        .spawn(cx.commands, stage, cx.md3_theme);
    helpers::caption(cx, visual, "Drag down in the stage to pull");
    // Dragging in the stage pulls the indicator with the finger; releasing
    // starts the refresh when armed, otherwise cancels. Propagation stops
    // so the page does not scroll while the stage is dragged.
    cx.commands
        .entity(stage)
        .observe(move |mut drag: On<PointerDragStart>| {
            drag.propagate(false);
        });
    cx.commands.entity(stage).observe(
        move |mut drag: On<PointerDrag>,
              space: PointerSpace,
              mut states: Query<&mut Md3RefreshIndicatorState>,
              mut texts: Query<&mut Text>| {
            drag.propagate(false);
            let Ok(mut state) = states.get_mut(indicator) else {
                return;
            };
            let distance = space.to_dp(drag.distance).y.max(0.0);
            state.set_pull_distance(distance);
            let progress = state.pull_progress();
            helpers::update_status(
                &mut texts,
                status,
                if state.is_armed() {
                    "Armed: release to refresh".to_string()
                } else {
                    format!("Pulling: {:.0}% of the threshold", progress * 100.0)
                },
            );
        },
    );
    cx.commands.entity(stage).observe(
        move |mut end: On<PointerDragEnd>,
              mut states: Query<&mut Md3RefreshIndicatorState>,
              mut texts: Query<&mut Text>| {
            end.propagate(false);
            let Ok(mut state) = states.get_mut(indicator) else {
                return;
            };
            if state.is_armed() && state.begin_refresh() {
                helpers::update_status(&mut texts, status, "Released: refreshing");
            } else if state.cancel_pull() {
                helpers::update_status(&mut texts, status, "Pull cancelled");
            }
        },
    );
    cx.commands.entity(indicator).observe(
        move |_: On<Md3RefreshRequested>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                "Refresh requested - run the reload, then press Finish",
            );
        },
    );

    let controls = helpers::section(cx, page, "Controls");
    let row = helpers::row(cx, controls);
    let pull = helpers::action_button(cx, row, "Pull 50%");
    cx.commands.entity(pull).observe(
        move |_: On<Activate>,
              mut states: Query<&mut Md3RefreshIndicatorState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(indicator) else {
                return;
            };
            let distance = state.drag_extent_dp() * 0.5;
            state.set_pull_distance(distance);
            let progress = state.pull_progress();
            helpers::update_status(
                &mut texts,
                status,
                format!("Pulling: {:.0}% of the threshold", progress * 100.0),
            );
        },
    );
    let arm = helpers::action_button(cx, row, "Arm pull");
    cx.commands.entity(arm).observe(
        move |_: On<Activate>,
              mut states: Query<&mut Md3RefreshIndicatorState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(indicator) else {
                return;
            };
            let distance = state.drag_extent_dp();
            state.set_pull_distance(distance);
            helpers::update_status(&mut texts, status, "Armed at the threshold");
        },
    );
    let cancel = helpers::action_button(cx, row, "Cancel pull");
    cx.commands.entity(cancel).observe(
        move |_: On<Activate>,
              mut states: Query<&mut Md3RefreshIndicatorState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(indicator) else {
                return;
            };
            let cancelled = state.cancel_pull();
            helpers::update_status(
                &mut texts,
                status,
                if cancelled {
                    "Pull cancelled"
                } else {
                    "Nothing to cancel"
                },
            );
        },
    );
    let release = helpers::action_button(cx, row, "Release");
    cx.commands.entity(release).observe(
        move |_: On<Activate>,
              mut states: Query<&mut Md3RefreshIndicatorState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(indicator) else {
                return;
            };
            let started = state.begin_refresh();
            helpers::update_status(
                &mut texts,
                status,
                if started {
                    "Released: snapping into refresh"
                } else {
                    "Not armed yet - pull past the threshold first"
                },
            );
        },
    );
    let finish = helpers::action_button(cx, row, "Finish");
    cx.commands.entity(finish).observe(
        move |_: On<Activate>,
              mut states: Query<&mut Md3RefreshIndicatorState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(indicator) else {
                return;
            };
            let was_refreshing = state.is_refreshing();
            state.finish_refresh();
            helpers::update_status(
                &mut texts,
                status,
                if was_refreshing {
                    "Refresh finished: scaling out"
                } else {
                    "No refresh in progress"
                },
            );
        },
    );
}
