//! Supporting-pane and feed scaffold samples (MD3-F25, F26).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy::ui::RepeatedGridTrack;
use bevy_ui_material::components::actions::{Md3ButtonSize, Md3ButtonVariant, Md3CommonButton};
use bevy_ui_material::components::communication::Md3ProgressIndicator;
use bevy_ui_material::components::containment::{Md3Card, Md3CardVariant};
use bevy_ui_material::components::selection::{Md3Checkbox, Md3Switch};
use bevy_ui_material::core::events::{Activate, Md3CheckboxChanged, Md3CheckboxValue};
use bevy_ui_material::core::layout::Md3SizeMode;
use bevy_ui_material::foundations::breakpoints::Md3ViewportContext;
use bevy_ui_material::{FeedScaffold, SemanticToken, SupportingPaneScaffold, ThemeBackgroundColor};

use super::adaptive::{stage_shell, stage_shell_with_token, visual_width};
use super::helpers;
use crate::runtime::SampleContext;

// ---------------------------------------------------------------------------
// MD3-F25: Supporting-Pane Scaffold
// ---------------------------------------------------------------------------

/// Live state of the supporting-pane sample: the simulated viewport width, whether the
/// supporting pane was requested, and the entities it re-lays out.
#[derive(Component)]
struct SupportingDemo {
    width: f32,
    open: bool,
    stage: Entity,
    main_pane: Entity,
    support_pane: Entity,
    readout: Entity,
}

/// Resolves the supporting-pane layout for the demo width and applies pane widths,
/// visibility, and the readout text.
fn refresh_supporting(
    demo: &SupportingDemo,
    texts: &mut Query<&mut Text>,
    nodes: &mut Query<&mut Node>,
) {
    let context = Md3ViewportContext::new(demo.width, 800.0);
    let layout = SupportingPaneScaffold::with_supporting_open(demo.open).resolve(&context);
    let visible = layout.supporting_visible || layout.supporting_as_sheet;
    if let Ok(mut node) = nodes.get_mut(demo.stage) {
        node.width = Val::Px(visual_width(demo.width));
        node.flex_direction = if layout.supporting_as_sheet {
            FlexDirection::Column
        } else {
            FlexDirection::Row
        };
    }
    if let Ok(mut node) = nodes.get_mut(demo.main_pane) {
        node.display = Display::Flex;
        node.width = Val::Percent(if layout.supporting_as_sheet || !visible {
            100.0
        } else {
            56.0
        });
        node.flex_grow = if layout.supporting_as_sheet { 1.0 } else { 0.0 };
    }
    if let Ok(mut node) = nodes.get_mut(demo.support_pane) {
        node.display = if visible {
            Display::Flex
        } else {
            Display::None
        };
        if layout.supporting_as_sheet {
            node.width = Val::Percent(100.0);
            node.height = Val::Px(94.0);
            node.flex_grow = 0.0;
            node.border_radius = BorderRadius::px(16.0, 16.0, 4.0, 4.0);
        } else {
            node.width = Val::Percent(44.0);
            node.height = Val::Auto;
            node.flex_grow = 1.0;
            node.border_radius = BorderRadius::all(Val::Px(12.0));
        }
    }
    helpers::update_status(
        texts,
        demo.readout,
        format!(
            "viewport {:.0} dp · {:?} · panes {} · main_visible {} · supporting_visible {} · supporting_as_sheet {} · supporting_open {}",
            context.width_dp,
            layout.breakpoint,
            layout.panes.count(),
            layout.main_visible,
            layout.supporting_visible,
            layout.supporting_as_sheet,
            demo.open,
        ),
    );
}

/// MD3-F25: Supporting-Pane Scaffold.
pub(super) fn spawn_supporting_pane(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Supporting-Pane Scaffold",
        "Toggle supporting content and change viewport width: compact windows request a sheet, while medium+ docks the supporting pane beside the main content.",
    );
    let status = helpers::status(
        cx,
        page,
        "Open the supporting pane, then widen past 600 dp to dock the same pane beside the main content.",
    );
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();
    let initial_layout =
        SupportingPaneScaffold::new().resolve(&Md3ViewportContext::new(480.0, 800.0));
    let readout = helpers::spawn_text(
        cx,
        page,
        format!(
            "viewport 480 dp · {:?} · panes {} · main_visible {} · supporting_visible {} · supporting_as_sheet {} · supporting_open false",
            initial_layout.breakpoint,
            initial_layout.panes.count(),
            initial_layout.main_visible,
            initial_layout.supporting_visible,
            initial_layout.supporting_as_sheet,
        ),
        12.0,
        scheme.on_surface_variant,
    );

    let section = helpers::section(cx, page, "Supporting-pane preview");
    let stage = stage_shell(cx, section, 480.0, 280.0);
    let main_pane = cx
        .commands
        .spawn((
            Node {
                max_width: Val::Percent(100.0),
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                min_width: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(8.0),
                padding: UiRect::all(Val::Px(12.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(scheme.surface_container_low),
            ThemeBackgroundColor::new(SemanticToken::SurfaceContainerLow),
            ChildOf(stage),
        ))
        .id();
    helpers::bound_text(
        cx,
        main_pane,
        "Main content pane",
        14.0,
        SemanticToken::OnSurface,
    );
    helpers::bound_text(
        cx,
        main_pane,
        "Interactive controls live in the primary pane.",
        11.0,
        SemanticToken::OnSurfaceVariant,
    );
    let _ = Md3Switch::new(true)
        .semantic_label("Sync")
        .spawn(cx.commands, main_pane, theme);
    let pin = Md3Checkbox::new()
        .label("Pin supporting pane")
        .spawn(cx.commands, main_pane, theme);
    cx.commands.entity(pin).observe(
        move |event: On<Md3CheckboxChanged>,
              mut demos: Query<&mut SupportingDemo>,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.open = matches!(event.state, Md3CheckboxValue::Checked);
            refresh_supporting(&demo, &mut texts, &mut nodes);
            helpers::update_status(
                &mut texts,
                status,
                if demo.open {
                    "Supporting pane pinned open"
                } else {
                    "Supporting pane unpinned"
                },
            );
        },
    );
    let main_action = Md3CommonButton::new("Primary action")
        .variant(Md3ButtonVariant::Filled)
        .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp())
        .spawn(cx.commands, main_pane, theme);
    helpers::set_no_shrink(cx, main_action);
    helpers::observe_activate(cx, main_action, status, "Primary action");

    let support_pane = cx
        .commands
        .spawn((
            Node {
                display: Display::None,
                width: Val::Percent(44.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                row_gap: Val::Px(6.0),
                padding: UiRect::all(Val::Px(12.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(scheme.tertiary_container),
            ThemeBackgroundColor::new(SemanticToken::TertiaryContainer),
            ChildOf(stage),
        ))
        .id();
    helpers::bound_text(
        cx,
        support_pane,
        "Supporting content",
        14.0,
        SemanticToken::OnTertiaryContainer,
    );
    helpers::bound_text(
        cx,
        support_pane,
        "Docked on medium+ · sheet on compact",
        11.0,
        SemanticToken::OnTertiaryContainer,
    );
    let _ = Md3ProgressIndicator::linear()
        .determinate(0.6)
        .with_track_height(6.0)
        .spawn(cx.commands, support_pane, theme);
    let support_action = Md3CommonButton::new("Apply suggestion")
        .variant(Md3ButtonVariant::Tonal)
        .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp())
        .spawn(cx.commands, support_pane, theme);
    helpers::observe_activate(cx, support_action, status, "Supporting action");

    let controls = helpers::section(cx, page, "Viewport and supporting pane controls");
    let row = helpers::row(cx, controls);
    for (name, width) in [
        ("Compact 480", 480.0_f32),
        ("Medium 720", 720.0),
        ("Expanded 1000", 1000.0),
    ] {
        let button = helpers::action_button(cx, row, name);
        cx.commands.entity(button).observe(
            move |_: On<Activate>,
                  mut demos: Query<&mut SupportingDemo>,
                  mut texts: Query<&mut Text>,
                  mut nodes: Query<&mut Node>| {
                let Ok(mut demo) = demos.single_mut() else {
                    return;
                };
                demo.width = width;
                refresh_supporting(&demo, &mut texts, &mut nodes);
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Viewport width: {width:.0} dp"),
                );
            },
        );
    }
    let toggle = helpers::action_button(cx, row, "Toggle supporting pane");
    cx.commands.entity(toggle).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut SupportingDemo>,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.open = !demo.open;
            refresh_supporting(&demo, &mut texts, &mut nodes);
            helpers::update_status(
                &mut texts,
                status,
                if demo.open {
                    "Supporting pane requested"
                } else {
                    "Supporting pane closed"
                },
            );
        },
    );
    let demo = SupportingDemo {
        width: 480.0,
        open: false,
        stage,
        main_pane,
        support_pane,
        readout,
    };
    cx.commands.entity(page).insert(demo);
}

// ---------------------------------------------------------------------------
// MD3-F26: Feed Scaffold
// ---------------------------------------------------------------------------

/// Live state of the feed sample: the simulated width, spacing, column-width limits, and
/// the stage, grid, and readout entities.
#[derive(Component)]
struct FeedDemo {
    width: f32,
    spacing: f32,
    min_width: f32,
    max_width: f32,
    stage: Entity,
    grid: Entity,
    readout: Entity,
}

/// Resolves the feed layout for the demo settings and writes the grid template, gaps, and
/// readout text.
fn refresh_feed(demo: &FeedDemo, texts: &mut Query<&mut Text>, nodes: &mut Query<&mut Node>) {
    let context = Md3ViewportContext::new(demo.width, 900.0);
    let layout = FeedScaffold::with_min_column_width(demo.min_width)
        .with_spacing(demo.spacing)
        .with_max_column_width(demo.max_width)
        .resolve(&context);
    if let Ok(mut node) = nodes.get_mut(demo.stage) {
        node.width = Val::Px(visual_width(demo.width));
    }
    if let Ok(mut node) = nodes.get_mut(demo.grid) {
        node.display = Display::Grid;
        node.grid_template_columns =
            vec![RepeatedGridTrack::flex(layout.columns.max(1) as u16, 1.0)];
        node.column_gap = Val::Px(demo.spacing);
        node.row_gap = Val::Px(demo.spacing);
    }
    helpers::update_status(
        texts,
        demo.readout,
        format!(
            "viewport {:.0} dp · {:?} · columns {} · column_width {:.1} dp · spacing {:.0} · min {:.0} · max {:.0}",
            context.width_dp,
            layout.breakpoint,
            layout.columns,
            layout.column_width_dp,
            demo.spacing,
            demo.min_width,
            demo.max_width,
        ),
    );
}

/// MD3-F26: Feed Scaffold.
pub(super) fn spawn_feed(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Feed Scaffold",
        "Resize the simulated viewport, change spacing, and set min/max column widths while the card feed reflows from one to three columns without respawning cards.",
    );
    let status = helpers::status(
        cx,
        page,
        "Change width, spacing, or column-width constraints and watch the grid template update.",
    );
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();
    let initial_layout = FeedScaffold::new()
        .with_spacing(12.0)
        .resolve(&Md3ViewportContext::new(1300.0, 900.0));
    let readout = helpers::spawn_text(
        cx,
        page,
        format!(
            "viewport 1300 dp · {:?} · columns {} · column_width {:.1} dp · spacing 12 · min 0 · max 0",
            initial_layout.breakpoint, initial_layout.columns, initial_layout.column_width_dp,
        ),
        12.0,
        scheme.on_surface_variant,
    );

    let section = helpers::section(cx, page, "Responsive card feed");
    // Surface ground keeps the Filled card (SurfaceContainerHighest)
    // readable as a card instead of blending into the stage.
    let stage = stage_shell_with_token(cx, section, 1300.0, 280.0, SemanticToken::Surface);
    let grid = cx
        .commands
        .spawn((
            Node {
                display: Display::Grid,
                width: Val::Percent(100.0),
                grid_template_columns: vec![RepeatedGridTrack::flex(3_u16, 1.0)],
                column_gap: Val::Px(12.0),
                row_gap: Val::Px(12.0),
                padding: UiRect::all(Val::Px(8.0)),
                ..default()
            },
            ChildOf(stage),
        ))
        .id();
    let cards = [
        (
            "Design tokens",
            "Seed-driven color roles",
            Md3CardVariant::Elevated,
        ),
        (
            "Motion study",
            "Easing curves and springs",
            Md3CardVariant::Filled,
        ),
        (
            "Color audit",
            "WCAG contrast pair checks",
            Md3CardVariant::Outlined,
        ),
        (
            "Accessibility",
            "Semantics and focus ring",
            Md3CardVariant::Elevated,
        ),
    ];
    cx.commands.entity(grid).with_children(|spawner| {
        for (title, supporting, variant) in cards {
            let _ = Md3Card::<()>::new()
                .variant(variant)
                .width(Md3SizeMode::Percent(100.0))
                .padding(bevy_ui_material::core::layout::Md3EdgeInsets::all(12.0))
                .gap(4.0)
                .title(title)
                .supporting_text(supporting)
                .spawn(spawner, theme);
        }
    });

    let controls = helpers::section(cx, page, "Feed controls");
    let row = helpers::row(cx, controls);
    for (name, width) in [
        ("Compact 480", 480.0_f32),
        ("Medium 720", 720.0),
        ("Expanded 1000", 1000.0),
        ("Large 1300", 1300.0),
        ("ExtraLarge 1700", 1700.0),
    ] {
        let button = helpers::action_button(cx, row, name);
        cx.commands.entity(button).observe(
            move |_: On<Activate>,
                  mut demos: Query<&mut FeedDemo>,
                  mut texts: Query<&mut Text>,
                  mut nodes: Query<&mut Node>| {
                let Ok(mut demo) = demos.single_mut() else {
                    return;
                };
                demo.width = width;
                refresh_feed(&demo, &mut texts, &mut nodes);
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Viewport width: {width:.0} dp"),
                );
            },
        );
    }
    let spacing_row = helpers::row(cx, controls);
    let spacing = helpers::action_button(cx, spacing_row, "Cycle spacing");
    cx.commands.entity(spacing).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut FeedDemo>,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.spacing = match demo.spacing {
                s if s < 4.0 => 8.0,
                s if s < 12.0 => 16.0,
                s if s < 20.0 => 24.0,
                _ => 0.0,
            };
            refresh_feed(&demo, &mut texts, &mut nodes);
            helpers::update_status(
                &mut texts,
                status,
                format!("Spacing: {:.0} dp", demo.spacing),
            );
        },
    );
    let min_width = helpers::action_button(cx, spacing_row, "Cycle min column width");
    cx.commands.entity(min_width).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut FeedDemo>,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.min_width = match demo.min_width {
                w if w < 10.0 => 180.0,
                w if w < 220.0 => 260.0,
                w if w < 320.0 => 360.0,
                _ => 0.0,
            };
            refresh_feed(&demo, &mut texts, &mut nodes);
            helpers::update_status(
                &mut texts,
                status,
                format!("Minimum column width: {:.0} dp", demo.min_width),
            );
        },
    );
    let max_width = helpers::action_button(cx, spacing_row, "Cycle max column width");
    cx.commands.entity(max_width).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut FeedDemo>,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.max_width = match demo.max_width {
                w if w < 10.0 => 280.0,
                w if w < 320.0 => 360.0,
                w if w < 420.0 => 480.0,
                _ => 0.0,
            };
            refresh_feed(&demo, &mut texts, &mut nodes);
            helpers::update_status(
                &mut texts,
                status,
                format!("Maximum column width cap: {:.0} dp", demo.max_width),
            );
        },
    );
    helpers::caption(
        cx,
        controls,
        "The grid host uses equal flexible tracks; max_column_width caps the reported metric rather than constraining individual tracks.",
    );
    let demo = FeedDemo {
        width: 1300.0,
        spacing: 12.0,
        min_width: 0.0,
        max_width: 0.0,
        stage,
        grid,
        readout,
    };
    cx.commands.entity(page).insert(demo);
}
