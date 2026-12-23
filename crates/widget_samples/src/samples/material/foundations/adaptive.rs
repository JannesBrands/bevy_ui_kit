//! Adaptive scaffold samples: navigation, list-detail, supporting pane, feed
//! (MD3-F23 through MD3-F26).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy::ui::RepeatedGridTrack;
use bevy_ui_material::components::actions::{Md3ButtonSize, Md3ButtonVariant, Md3CommonButton};
use bevy_ui_material::components::communication::Md3ProgressIndicator;
use bevy_ui_material::components::containment::{
    Md3Card, Md3CardVariant, Md3List, Md3ListItemLines,
};
use bevy_ui_material::components::navigation::{
    Md3NavigationBar, Md3NavigationDestination, Md3NavigationRail, Md3NavigationState,
};
use bevy_ui_material::components::selection::{Md3Checkbox, Md3Switch};
use bevy_ui_material::core::events::{Activate, Md3SelectionChanged};
use bevy_ui_material::core::layout::Md3SizeMode;
use bevy_ui_material::foundations::breakpoints::Md3ViewportContext;
use bevy_ui_material::{
    AdaptiveNavigationScaffold, FeedScaffold, ListDetailScaffold, Md3DetailArguments, Md3IconId,
    Md3ListState, Md3NavigationPattern, Md3Theme, SemanticToken, SupportingPaneScaffold,
    ThemeBackgroundColor,
};

use super::helpers;
use crate::runtime::SampleContext;

/// Returns the three sample navigation destinations.
fn destinations() -> Vec<Md3NavigationDestination> {
    vec![
        Md3NavigationDestination::new(0, "Home", Md3IconId::Home),
        Md3NavigationDestination::new(1, "Plan", Md3IconId::CalendarToday),
        Md3NavigationDestination::new(2, "Settings", Md3IconId::Settings),
    ]
}

/// Returns the display label for a destination `index`.
fn destination_label(index: usize) -> &'static str {
    match index {
        0 => "Home",
        1 => "Plan",
        _ => "Settings",
    }
}

/// Scales a simulated viewport `width` into the preview's visual width in pixels.
pub(super) fn visual_width(width: f32) -> f32 {
    (width * 0.62).clamp(300.0, 820.0)
}

/// Spawns a rounded preview stage with the default surface token and returns it.
pub(super) fn stage_shell(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    width: f32,
    height: f32,
) -> Entity {
    stage_shell_with_token(
        cx,
        parent,
        width,
        height,
        SemanticToken::SurfaceContainerHigh,
    )
}

/// Spawns a rounded preview stage tinted by `token` and returns it.
pub(super) fn stage_shell_with_token(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    width: f32,
    height: f32,
    token: SemanticToken,
) -> Entity {
    let scheme = cx.md3_theme.color_scheme();
    cx.commands
        .spawn((
            Node {
                width: Val::Px(visual_width(width)),
                max_width: Val::Percent(100.0),
                height: Val::Px(height),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(scheme.color(token)),
            ThemeBackgroundColor::new(token),
            ChildOf(parent),
        ))
        .id()
}

// ---------------------------------------------------------------------------
// MD3-F23: Adaptive Navigation Scaffold
// ---------------------------------------------------------------------------

/// State for the adaptive navigation sample, including the entities it refreshes.
#[derive(Component)]
struct AdaptiveNavDemo {
    width: f32,
    height: f32,
    selected: usize,
    stage: Entity,
    bar_host: Entity,
    rail_host: Entity,
    bar: Entity,
    rail: Entity,
    content_text: Entity,
    readout: Entity,
}

/// Resolves the navigation pattern for the demo viewport and updates its widgets and readouts.
fn refresh_adaptive_nav(
    demo: &AdaptiveNavDemo,
    texts: &mut Query<&mut Text>,
    nodes: &mut Query<&mut Node>,
    states: &mut Query<&mut Md3NavigationState>,
) {
    let context = Md3ViewportContext::new(demo.width, demo.height);
    let layout = AdaptiveNavigationScaffold::new(3)
        .with_selected_index(demo.selected)
        .resolve(&context);
    let pattern = layout.pattern;
    if let Ok(mut node) = nodes.get_mut(demo.stage) {
        node.width = Val::Px(visual_width(demo.width));
    }
    if let Ok(mut node) = nodes.get_mut(demo.bar_host) {
        node.display = if matches!(pattern, Md3NavigationPattern::Bar) {
            Display::Flex
        } else {
            Display::None
        };
    }
    if let Ok(mut node) = nodes.get_mut(demo.rail_host) {
        node.display = if pattern.is_rail() {
            Display::Flex
        } else {
            Display::None
        };
    }
    for nav in [demo.bar, demo.rail] {
        if let Ok(mut state) = states.get_mut(nav) {
            state.selected_index = demo.selected;
            state.rail_expanded = pattern.is_expanded_rail();
        }
    }
    helpers::update_status(
        texts,
        demo.content_text,
        format!(
            "Destination: {} (#{})\nPattern: {:?}\nLabels: {}\nExtent: {:.0} dp",
            destination_label(demo.selected),
            demo.selected,
            pattern,
            if layout.labels_visible {
                "visible"
            } else {
                "hidden"
            },
            layout.navigation_extent_dp,
        ),
    );
    helpers::update_status(
        texts,
        demo.readout,
        format!(
            "viewport {:.0}×{:.0} dp · {:?} · {:?} · labels {} · panes {} · extent {:.0} dp · selected #{}",
            context.width_dp,
            context.height_dp,
            layout.breakpoint,
            pattern,
            layout.labels_visible,
            layout.pane_count,
            layout.navigation_extent_dp,
            layout.selected_index,
        ),
    );
}

/// MD3-F23: Adaptive Navigation Scaffold.
pub(super) fn spawn_adaptive_navigation(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Adaptive Navigation Scaffold",
        "Resize the simulated viewport to swap between bottom bar, collapsed rail, and expanded rail while preserving the selected destination.",
    );
    let status = helpers::status(
        cx,
        page,
        "Change the viewport width/height or select a destination; selection survives pattern swaps.",
    );
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();
    let initial_layout = AdaptiveNavigationScaffold::new(3)
        .with_selected_index(0)
        .resolve(&Md3ViewportContext::new(720.0, 900.0));
    let readout = helpers::spawn_text(
        cx,
        page,
        format!(
            "viewport 720×900 dp · {:?} · {:?} · labels {} · panes {} · extent {:.0} dp · selected #{}",
            initial_layout.breakpoint,
            initial_layout.pattern,
            initial_layout.labels_visible,
            initial_layout.pane_count,
            initial_layout.navigation_extent_dp,
            initial_layout.selected_index,
        ),
        12.0,
        scheme.on_surface_variant,
    );

    let section = helpers::section(cx, page, "Adaptive navigation preview");
    let stage = stage_shell(cx, section, 720.0, 280.0);
    let top_row = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                min_height: Val::Px(0.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Stretch,
                ..default()
            },
            ChildOf(stage),
        ))
        .id();
    let rail_host = cx
        .commands
        .spawn((
            Node {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                ..default()
            },
            ChildOf(top_row),
        ))
        .id();
    let content = cx
        .commands
        .spawn((
            Node {
                flex_grow: 1.0,
                min_width: Val::Px(0.0),
                max_width: Val::Percent(100.0),
                padding: UiRect::all(Val::Px(12.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                ..default()
            },
            BackgroundColor(scheme.surface_container_low),
            ThemeBackgroundColor::new(SemanticToken::SurfaceContainerLow),
            ChildOf(top_row),
        ))
        .id();
    let content_text = helpers::bound_text(
        cx,
        content,
        "Destination: Home (#0)",
        13.0,
        SemanticToken::OnSurface,
    );
    helpers::bound_text(
        cx,
        content,
        "Content pane · AdaptiveNavigationScaffold",
        11.0,
        SemanticToken::OnSurfaceVariant,
    );
    let bar_host = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                display: Display::None,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                ..default()
            },
            ChildOf(stage),
        ))
        .id();

    let mut bar = Entity::PLACEHOLDER;
    cx.commands.entity(bar_host).with_children(|spawner| {
        bar = Md3NavigationBar::new(destinations())
            .selected_index(0)
            .spawn(spawner, theme);
    });
    let mut rail = Entity::PLACEHOLDER;
    cx.commands.entity(rail_host).with_children(|spawner| {
        rail = Md3NavigationRail::new(destinations())
            .selected_index(0)
            .expanded(false)
            .spawn(spawner, theme);
    });
    cx.commands.entity(bar).observe(
        move |event: On<Md3SelectionChanged>,
              mut demos: Query<&mut AdaptiveNavDemo>,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>,
              mut states: Query<&mut Md3NavigationState>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.selected = event.index;
            refresh_adaptive_nav(&demo, &mut texts, &mut nodes, &mut states);
            helpers::update_status(
                &mut texts,
                status,
                format!("Navigation bar selected destination #{}", event.index),
            );
        },
    );
    cx.commands.entity(rail).observe(
        move |event: On<Md3SelectionChanged>,
              mut demos: Query<&mut AdaptiveNavDemo>,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>,
              mut states: Query<&mut Md3NavigationState>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.selected = event.index;
            refresh_adaptive_nav(&demo, &mut texts, &mut nodes, &mut states);
            helpers::update_status(
                &mut texts,
                status,
                format!("Navigation rail selected destination #{}", event.index),
            );
        },
    );

    let controls = helpers::section(cx, page, "Viewport presets and selection");
    let row = helpers::row(cx, controls);
    for (name, width) in [
        ("Compact 480", 480.0_f32),
        ("Medium 720", 720.0),
        ("Expanded 1000", 1000.0),
        ("ExtraLarge 1500", 1500.0),
    ] {
        let button = helpers::action_button(cx, row, name);
        cx.commands.entity(button).observe(
            move |_: On<Activate>,
                  mut demos: Query<&mut AdaptiveNavDemo>,
                  mut texts: Query<&mut Text>,
                  mut nodes: Query<&mut Node>,
                  mut states: Query<&mut Md3NavigationState>| {
                let Ok(mut demo) = demos.single_mut() else {
                    return;
                };
                demo.width = width;
                refresh_adaptive_nav(&demo, &mut texts, &mut nodes, &mut states);
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Viewport width: {width:.0} dp"),
                );
            },
        );
    }
    let height_row = helpers::row(cx, controls);
    let compact_height = helpers::action_button(cx, height_row, "Toggle compact height 420");
    cx.commands.entity(compact_height).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut AdaptiveNavDemo>,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>,
              mut states: Query<&mut Md3NavigationState>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.height = if demo.height < 480.0 { 900.0 } else { 420.0 };
            refresh_adaptive_nav(&demo, &mut texts, &mut nodes, &mut states);
            helpers::update_status(
                &mut texts,
                status,
                format!("Viewport height: {:.0} dp", demo.height),
            );
        },
    );
    let next = helpers::action_button(cx, height_row, "Select next destination");
    cx.commands.entity(next).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut AdaptiveNavDemo>,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>,
              mut states: Query<&mut Md3NavigationState>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.selected = (demo.selected + 1) % 3;
            refresh_adaptive_nav(&demo, &mut texts, &mut nodes, &mut states);
            helpers::update_status(
                &mut texts,
                status,
                format!("Selected destination #{}", demo.selected),
            );
        },
    );
    let demo = AdaptiveNavDemo {
        width: 720.0,
        height: 900.0,
        selected: 0,
        stage,
        bar_host,
        rail_host,
        bar,
        rail,
        content_text,
        readout,
    };
    let _ = theme;
    cx.commands.entity(page).insert(demo);
}

// ---------------------------------------------------------------------------
// MD3-F24: List-Detail Scaffold
// ---------------------------------------------------------------------------

/// State for the list-detail sample, including the entities it refreshes.
#[derive(Component)]
struct ListDetailDemo {
    width: f32,
    selected_item: Option<usize>,
    detail_selected: bool,
    stage: Entity,
    list_pane: Entity,
    detail_pane: Entity,
    back_host: Entity,
    detail_title: Entity,
    detail_body: Entity,
    readout: Entity,
    list: Entity,
}

const DETAIL_TITLES: [&str; 5] = [
    "Design review",
    "API proposal",
    "Weekly sync",
    "Release notes",
    "User research",
];

/// Resolves the list-detail layout for the demo viewport and updates its panes and readouts.
fn refresh_list_detail(
    demo: &ListDetailDemo,
    texts: &mut Query<&mut Text>,
    nodes: &mut Query<&mut Node>,
) {
    let context = Md3ViewportContext::new(demo.width, 800.0);
    let scaffold = ListDetailScaffold::with_detail(demo.detail_selected);
    let layout = scaffold.resolve(&context);
    let two_pane = layout.panes.count() >= 2;
    if let Ok(mut node) = nodes.get_mut(demo.stage) {
        node.width = Val::Px(visual_width(demo.width));
        node.flex_direction = FlexDirection::Row;
    }
    if let Ok(mut node) = nodes.get_mut(demo.list_pane) {
        node.display = if layout.list_visible {
            Display::Flex
        } else {
            Display::None
        };
        node.width = Val::Percent(if two_pane { 42.0 } else { 100.0 });
    }
    if let Ok(mut node) = nodes.get_mut(demo.detail_pane) {
        node.display = if layout.detail_visible {
            Display::Flex
        } else {
            Display::None
        };
        node.width = Val::Percent(if two_pane { 58.0 } else { 100.0 });
    }
    if let Ok(mut node) = nodes.get_mut(demo.back_host) {
        node.display = if layout.show_back {
            Display::Flex
        } else {
            Display::None
        };
    }
    let (title, body) = if demo.detail_selected {
        let index = demo.selected_item.unwrap_or(0);
        (
            DETAIL_TITLES
                .get(index)
                .copied()
                .unwrap_or("Detail")
                .to_owned(),
            format!(
                "Detail for item #{index}. Md3DetailArguments::new({index}) keeps the payload across compact → lateral relayouts."
            ),
        )
    } else if layout.detail_empty {
        (
            "No item selected".to_owned(),
            "Choose an item from the list; the detail pane is empty in lateral mode.".to_owned(),
        )
    } else {
        (
            "Detail".to_owned(),
            "Select a list item to open detail.".to_owned(),
        )
    };
    helpers::update_status(texts, demo.detail_title, title);
    helpers::update_status(texts, demo.detail_body, body);
    helpers::update_status(
        texts,
        demo.readout,
        format!(
            "viewport {:.0} dp · {:?} · panes {} · list_visible {} · detail_visible {} · show_back {} · detail_empty {} · mode {}",
            context.width_dp,
            layout.breakpoint,
            layout.panes.count(),
            layout.list_visible,
            layout.detail_visible,
            layout.show_back,
            layout.detail_empty,
            if two_pane { "Lateral" } else { "Nested" },
        ),
    );
}

/// MD3-F24: List-Detail Scaffold.
pub(super) fn spawn_list_detail(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "List-Detail Scaffold",
        "Select list items, open and back out of detail on compact width, and widen past 600 dp to dock the two panes laterally without losing selection or arguments.",
    );
    let status = helpers::status(
        cx,
        page,
        "Pick a list item; on compact width use Back to return, or widen the viewport to see both panes.",
    );
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();
    let initial_layout = ListDetailScaffold::new().resolve(&Md3ViewportContext::new(480.0, 800.0));
    let readout = helpers::spawn_text(
        cx,
        page,
        format!(
            "viewport 480 dp · {:?} · panes {} · list_visible {} · detail_visible {} · show_back {} · detail_empty {} · mode Nested",
            initial_layout.breakpoint,
            initial_layout.panes.count(),
            initial_layout.list_visible,
            initial_layout.detail_visible,
            initial_layout.show_back,
            initial_layout.detail_empty,
        ),
        12.0,
        scheme.on_surface_variant,
    );

    let section = helpers::section(cx, page, "List-detail preview");
    let stage = stage_shell(cx, section, 480.0, 280.0);
    let list_pane = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                row_gap: Val::Px(4.0),
                padding: UiRect::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(scheme.surface_container_low),
            ThemeBackgroundColor::new(SemanticToken::SurfaceContainerLow),
            ChildOf(stage),
        ))
        .id();
    helpers::bound_text(
        cx,
        list_pane,
        "Inbox · selectable Md3List",
        12.0,
        SemanticToken::OnSurface,
    );
    let mut list = Entity::PLACEHOLDER;
    cx.commands.entity(list_pane).with_children(|spawner| {
        list = Md3List::new()
            .lines(Md3ListItemLines::OneLine)
            .items(DETAIL_TITLES.len())
            .viewport_height(224.0)
            .spawn(spawner, theme);
    });
    let detail_pane = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(58.0),
                display: Display::None,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                row_gap: Val::Px(6.0),
                padding: UiRect::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(scheme.surface_container),
            ThemeBackgroundColor::new(SemanticToken::SurfaceContainer),
            ChildOf(stage),
        ))
        .id();
    let back_host = cx
        .commands
        .spawn((
            Node {
                display: Display::None,
                flex_direction: FlexDirection::Row,
                ..default()
            },
            ChildOf(detail_pane),
        ))
        .id();
    let back = Md3CommonButton::new("Back")
        .variant(Md3ButtonVariant::Text)
        .icon(Md3IconId::ArrowBack)
        .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp())
        .spawn(cx.commands, back_host, theme);
    let detail_title = helpers::bound_text(
        cx,
        detail_pane,
        "No item selected",
        15.0,
        SemanticToken::OnSurface,
    );
    let detail_body = helpers::bound_text(
        cx,
        detail_pane,
        "Choose an item from the list.",
        12.0,
        SemanticToken::OnSurfaceVariant,
    );
    let detail_action = Md3CommonButton::new("Mark complete")
        .variant(Md3ButtonVariant::Tonal)
        .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp())
        .spawn(cx.commands, detail_pane, theme);
    helpers::observe_activate(cx, detail_action, status, "Detail action");

    cx.commands.entity(list).observe(
        move |event: On<Md3SelectionChanged>,
              mut demos: Query<&mut ListDetailDemo>,
              mut commands: Commands,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.selected_item = Some(event.index);
            demo.detail_selected = true;
            commands
                .entity(demo.stage)
                .insert(Md3DetailArguments::new(event.index));
            refresh_list_detail(&demo, &mut texts, &mut nodes);
            helpers::update_status(
                &mut texts,
                status,
                format!("Opened detail for item #{}", event.index),
            );
        },
    );
    cx.commands.entity(back).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut ListDetailDemo>,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.detail_selected = false;
            refresh_list_detail(&demo, &mut texts, &mut nodes);
            helpers::update_status(&mut texts, status, "Back cleared detail selection");
        },
    );

    let controls = helpers::section(cx, page, "Viewport and selection controls");
    let row = helpers::row(cx, controls);
    for (name, width) in [
        ("Compact 480", 480.0_f32),
        ("Medium 720", 720.0),
        ("Expanded 1000", 1000.0),
    ] {
        let button = helpers::action_button(cx, row, name);
        cx.commands.entity(button).observe(
            move |_: On<Activate>,
                  mut demos: Query<&mut ListDetailDemo>,
                  mut texts: Query<&mut Text>,
                  mut nodes: Query<&mut Node>| {
                let Ok(mut demo) = demos.single_mut() else {
                    return;
                };
                demo.width = width;
                refresh_list_detail(&demo, &mut texts, &mut nodes);
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Viewport width: {width:.0} dp"),
                );
            },
        );
    }
    let next = helpers::action_button(cx, row, "Select next item");
    cx.commands.entity(next).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut ListDetailDemo>,
              mut lists: Query<&mut Md3ListState>,
              mut commands: Commands,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            let next = demo
                .selected_item
                .map_or(0, |index| (index + 1) % DETAIL_TITLES.len());
            demo.selected_item = Some(next);
            demo.detail_selected = true;
            if let Ok(mut state) = lists.get_mut(demo.list) {
                state.selected_index = Some(next);
            }
            commands
                .entity(demo.stage)
                .insert(Md3DetailArguments::new(next));
            refresh_list_detail(&demo, &mut texts, &mut nodes);
            helpers::update_status(
                &mut texts,
                status,
                format!("Programmatically selected item #{next}"),
            );
        },
    );
    let clear = helpers::action_button(cx, row, "Clear detail");
    cx.commands.entity(clear).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut ListDetailDemo>,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.detail_selected = false;
            refresh_list_detail(&demo, &mut texts, &mut nodes);
            helpers::update_status(&mut texts, status, "Detail selection cleared");
        },
    );
    let demo = ListDetailDemo {
        width: 480.0,
        selected_item: None,
        detail_selected: false,
        stage,
        list_pane,
        detail_pane,
        back_host,
        detail_title,
        detail_body,
        readout,
        list,
    };
    cx.commands.entity(page).insert(demo);
}
