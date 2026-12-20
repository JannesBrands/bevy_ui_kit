//! WP-31 MOT-01: the remaining Material custom timelines obey the
//! `TickerGate` muted-accrual contract (ANIM-15 rest).
//!
//! Flutter reference: `widgets/ticker_provider.dart:42-44,601-604` and
//! `scheduler/ticker.dart:62-64,104-105,134-136` — a disabled
//! `TickerMode` mutes ticker callbacks while wall time keeps accruing;
//! no property is written and no transition completes while muted, and
//! re-enabling jumps straight to the accrued wall-clock position.
//!
//! Covered here: the stepper cross-fade, data-table sort-arrow
//! fade/rotation, list-item text colour transition, and the tab
//! indicator slide + tab label colour blend. Each test starts its
//! transition on an unmuted zero-length frame (installing the
//! transition and painting its start state), snapshots the painted
//! fields, mutes the widget root with
//! `TickerModeNode { enabled: false }`, ticks wall time, and asserts
//! nothing painted moved; re-enabling and ticking `Duration::ZERO`
//! must then jump the painted fields to the accrued position.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::too_many_lines
)]

use std::time::Duration;

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::prelude::Node;
use bevy::text::TextColor;
use bevy::ui::{UiTransform, Val};
use bevy::ui_widgets::ValueChange;
use bevy_ui_foundation::TickerModeNode;

use bevy_ui_material::ThemeColorAlpha;
use bevy_ui_material::components::containment::{
    Md3DataTable, Md3DataTableSortArrow, Md3DataTableState, Md3List, Md3ListItemIndex,
    Md3ListItemTextColorTransition, Md3Step, Md3StepContent, Md3Stepper, Md3StepperState,
    Md3StepperTransition,
};
use bevy_ui_material::components::navigation::{Md3TabIndicatorSize, Md3Tabs};
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::{Md3Theme, SemanticToken};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use common::{
    children_of, color_close, find_text, indicator_left_px, indicator_of, settle, spawn_ui,
    tab_items, test_app, test_app_containment, test_app_with_keyboard, tick,
};

/// Mutes (`enabled == false`) or resumes the subtree rooted at `entity`.
fn set_ticker(app: &mut App, entity: Entity, enabled: bool) {
    app.world_mut()
        .entity_mut(entity)
        .insert(TickerModeNode { enabled });
}

/// Collects `root` and all of its descendants in breadth-first order.
fn subtree(app: &App, root: Entity) -> Vec<Entity> {
    let mut out = Vec::new();
    let mut queue = std::collections::VecDeque::from([root]);
    while let Some(entity) = queue.pop_front() {
        out.push(entity);
        queue.extend(children_of(app, entity));
    }
    out
}

/// Returns the rendered text colour of `entity`.
fn text_color(app: &App, entity: Entity) -> Color {
    app.world()
        .entity(entity)
        .get::<TextColor>()
        .expect("text colour")
        .0
}

#[test]
fn stepper_cross_fade_accrues_while_muted_and_jumps_on_resume() {
    let mut app = test_app_containment(Duration::ZERO);
    let stepper = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .step(Md3Step::new("One").content("First").active(true))
            .step(Md3Step::new("Two").content("Alpha\nBeta\nGamma"))
            .spawn(parent, theme)
    });
    tick(&mut app, Duration::ZERO);

    let body_of = |app: &App, step: usize| {
        subtree(app, stepper)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<Md3StepContent>(*entity)
                    .is_some_and(|content| content.0 == step)
            })
            .expect("step body stays mounted")
    };
    let entering = body_of(&app, 1);
    let exiting = body_of(&app, 0);

    // Start the cross-fade and paint its progress-zero start frame.
    app.world_mut()
        .get_mut::<Md3StepperState>(stepper)
        .expect("stepper state")
        .current_step = 1;
    tick(&mut app, Duration::ZERO);
    let transition = app
        .world()
        .get::<Md3StepperTransition>(stepper)
        .expect("stepper transition")
        .clone();
    assert!(transition.is_transitioning(), "cross-fade is running");
    assert_eq!(transition.displayed_step(), 0);

    let painted = |app: &App| {
        (
            app.world()
                .get::<Node>(entering)
                .expect("entering node")
                .height,
            app.world()
                .get::<ThemeColorAlpha>(entering)
                .expect("entering alpha")
                .0,
            app.world()
                .get::<Node>(exiting)
                .expect("exiting node")
                .height,
            app.world()
                .get::<ThemeColorAlpha>(exiting)
                .expect("exiting alpha")
                .0,
        )
    };
    let start = painted(&app);

    // 100 ms of wall time (half the 200 ms cross-fade) passes muted:
    // the clock accrues but neither body is repainted or settled.
    set_ticker(&mut app, stepper, false);
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        painted(&app),
        start,
        "no body height/alpha write while muted"
    );
    let transition = app
        .world()
        .get::<Md3StepperTransition>(stepper)
        .expect("stepper transition")
        .clone();
    assert!(
        transition.is_transitioning(),
        "the cross-fade does not settle while muted"
    );
    assert_eq!(transition.displayed_step(), 0);

    // Resume: the zero-length frame paints the accrued halfway position.
    set_ticker(&mut app, stepper, true);
    tick(&mut app, Duration::ZERO);
    let transition = app
        .world()
        .get::<Md3StepperTransition>(stepper)
        .expect("stepper transition")
        .clone();
    assert!(
        (transition.progress() - 0.5).abs() < 0.02,
        "the accrued 100 ms of the 200 ms cross-fade is the resume position, got {}",
        transition.progress()
    );
    let (entering_height, entering_alpha, _, exiting_alpha) = painted(&app);
    assert_ne!(
        (entering_height, entering_alpha),
        (start.0, start.1),
        "the resume frame paints the accrued cross-fade position"
    );
    let Val::Px(height) = entering_height else {
        panic!("entering body carries an explicit px height mid-transition");
    };
    assert!(
        height > 0.0 && height < 148.0,
        "entering body height jumped to its accrued mid-lerp, got {height}"
    );
    assert!(
        entering_alpha > 0.0 && entering_alpha < 1.0,
        "entering body alpha jumped to the accrued incoming opacity, got {entering_alpha}"
    );
    assert!(
        exiting_alpha < start.3,
        "exiting body faded to its accrued outgoing opacity, got {exiting_alpha}"
    );

    // The remainder of the timeline finishes normally after resume.
    tick(&mut app, Duration::from_millis(100));
    let transition = app
        .world()
        .get::<Md3StepperTransition>(stepper)
        .expect("stepper transition")
        .clone();
    assert!(!transition.is_transitioning());
    assert_eq!(transition.displayed_step(), 1);
    assert_eq!(
        app.world()
            .get::<Node>(entering)
            .expect("entering node")
            .height,
        Val::Auto,
        "the entering body settles expanded"
    );
}

#[test]
fn data_table_sort_arrow_accrues_while_muted_and_jumps_on_resume() {
    let mut app = test_app();
    let table = spawn_ui(&mut app, |parent, theme| {
        Md3DataTable::new()
            .column("Dish")
            .numeric_column("Calories")
            .row(["Yoghurt", "159"])
            .row(["Cupcake", "305"])
            .sort(0, true)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let arrow_of = |app: &App, column: usize| {
        subtree(app, table)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<Md3DataTableSortArrow>(*entity)
                    .is_some_and(|arrow| arrow.column == column)
            })
            .expect("every heading pre-spawns a sort arrow")
    };
    let painted = |app: &App, arrow: Entity| {
        (
            app.world()
                .get::<UiTransform>(arrow)
                .expect("arrow transform")
                .rotation
                .as_radians(),
            text_color(app, arrow),
        )
    };
    let arrow = arrow_of(&app, 0);
    let (start_angle, start_color) = painted(&app, arrow);
    assert!(start_angle.abs() < 1e-3, "ascending rests at angle 0");

    // Flip the sort direction and paint the rotation's start frame.
    app.world_mut()
        .get_mut::<Md3DataTableState>(table)
        .expect("table state")
        .sort_ascending = false;
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        painted(&app, arrow),
        (start_angle, start_color),
        "the rotation starts at its resting paint"
    );

    // 75 ms (half the 150 ms rotation) passes muted beneath the table
    // root: neither the glyph rotation nor its colour is written.
    set_ticker(&mut app, table, false);
    tick(&mut app, Duration::from_millis(75));
    assert_eq!(
        painted(&app, arrow),
        (start_angle, start_color),
        "no transform/text-colour write while muted"
    );

    // Resume jumps to the accrued EaseIn midpoint (≈0.99 rad, alpha
    // dipped to one half through the rotation).
    set_ticker(&mut app, table, true);
    tick(&mut app, Duration::ZERO);
    let (mid_angle, mid_color) = painted(&app, arrow);
    assert!(
        (0.5..1.5).contains(&mid_angle),
        "the resume frame paints the accrued rotation midpoint, got {mid_angle}"
    );
    let mid_alpha = mid_color.to_srgba().alpha;
    let start_alpha = start_color.to_srgba().alpha;
    assert!(
        mid_alpha > start_alpha * 0.3 && mid_alpha < start_alpha * 0.7,
        "the resume frame paints the accrued opacity dip, got {mid_alpha} from {start_alpha}"
    );

    // Settle the rotation, then exercise the sortedness fade clock the
    // same way: move the sort to column 1, mute at the fade's start
    // frame, accrue 75 ms, and resume.
    tick(&mut app, Duration::from_millis(75));
    let (settled_angle, _) = painted(&app, arrow);
    assert!(
        (settled_angle.abs() - std::f32::consts::PI).abs() < 1e-3,
        "descending settles at π after resume, got {settled_angle}"
    );
    let other = arrow_of(&app, 1);
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3DataTableState>(table)
            .expect("table state");
        state.sort_column = Some(1);
        state.sort_ascending = true;
    }
    tick(&mut app, Duration::ZERO);
    let fade_start = (painted(&app, arrow), painted(&app, other));
    set_ticker(&mut app, table, false);
    tick(&mut app, Duration::from_millis(75));
    assert_eq!(
        (painted(&app, arrow), painted(&app, other)),
        fade_start,
        "no fade paint on either arrow while muted"
    );
    set_ticker(&mut app, table, true);
    tick(&mut app, Duration::ZERO);
    let (_, lost_color) = painted(&app, arrow);
    let (_, gained_color) = painted(&app, other);
    let gained_alpha = gained_color.to_srgba().alpha;
    let lost_alpha = lost_color.to_srgba().alpha;
    assert!(
        gained_alpha > 0.5 && gained_alpha < 1.0,
        "the resumed fade-in is part-way through its 150 ms at 75 ms, got {gained_alpha}"
    );
    assert!(
        lost_alpha > 0.0 && lost_alpha < 0.4,
        "the resumed fade-out is part-way through its 150 ms at 75 ms, got {lost_alpha}"
    );
}

#[test]
fn list_item_text_color_accrues_while_muted_and_jumps_on_resume() {
    let mut app = test_app();
    let scheme = Md3Theme::default().color_scheme();
    let primary = scheme.color(SemanticToken::Primary);
    let on_surface = scheme.color(SemanticToken::OnSurface);
    let list = spawn_ui(&mut app, |parent, theme| {
        Md3List::new()
            .items(2)
            .selected_index(0)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let items: Vec<Entity> = children_of(&app, list)
        .into_iter()
        .filter(|child| app.world().get::<Md3ListItemIndex>(*child).is_some())
        .collect();
    assert_eq!(items.len(), 2);
    let headline = find_text(&app, items[1], "Item 1").expect("second headline");
    assert!(color_close(text_color(&app, headline), on_surface));

    // Select item 1 and paint the colour transition's start frame.
    app.world_mut().trigger(Activate { entity: items[1] });
    app.world_mut().flush();
    tick(&mut app, Duration::ZERO);
    assert!(
        app.world()
            .get::<Md3ListItemTextColorTransition>(headline)
            .is_some(),
        "the selection plants a colour transition"
    );
    let start = text_color(&app, headline);
    assert!(color_close(start, on_surface));

    // 100 ms (half the 200 ms lerp) passes muted beneath the list
    // root: the `TextColor` is not rewritten and the transition is
    // not removed, even though its target is `primary`.
    set_ticker(&mut app, list, false);
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        text_color(&app, headline),
        start,
        "no TextColor write while muted"
    );
    assert!(
        app.world()
            .get::<Md3ListItemTextColorTransition>(headline)
            .is_some(),
        "the transition survives the muted frames"
    );

    // Resume paints the accrued halfway colour on the zero-length frame.
    set_ticker(&mut app, list, true);
    tick(&mut app, Duration::ZERO);
    let mid = text_color(&app, headline);
    assert_ne!(mid, start, "the resume frame paints the accrued lerp");
    assert!(
        !color_close(mid, primary),
        "the resumed halfway colour has not reached the target"
    );
    let transition = app
        .world()
        .get::<Md3ListItemTextColorTransition>(headline)
        .expect("transition still running after resume");
    assert!(
        (transition.progress() - 0.5).abs() < 0.02,
        "the accrued 100 ms of the 200 ms lerp is the resume position, got {}",
        transition.progress()
    );

    // The remainder of the lerp settles and removes the transition.
    tick(&mut app, Duration::from_millis(100));
    assert!(
        color_close(text_color(&app, headline), primary),
        "the headline settles on primary"
    );
    assert!(
        app.world()
            .get::<Md3ListItemTextColorTransition>(headline)
            .is_none(),
        "the settled transition is removed"
    );
}

#[test]
fn tab_indicator_and_label_accrue_while_muted_and_jump_on_resume() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    // Explicit tab size: Flutter's size-based default keeps this strip
    // on the linear effect with the centred 24 dp bar.
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Projects", "Planning"])
            .indicator_size(Md3TabIndicatorSize::Tab)
            .spawn(parent, theme)
    });
    app.update();
    let items = tab_items(&mut app);
    let indicator = indicator_of(&app, items[2].0).expect("tab 2 indicator");
    let old_label = find_text(&app, tabs, "Overview").expect("outgoing label");
    let new_label = find_text(&app, tabs, "Planning").expect("incoming label");
    assert_eq!(text_color(&app, old_label), scheme.primary);
    assert_eq!(text_color(&app, new_label), scheme.on_surface_variant);

    // Select tab 2 and capture the slide's painted from-rect over
    // bounded zero-length frames (the geometry installs on the first
    // frames after the selection, like the existing slide tests).
    app.world_mut().trigger(ValueChange::<Option<Entity>> {
        source: tabs,
        value: Some(items[2].0),
        is_final: true,
    });
    settle(&mut app);
    let mut start_left = None;
    for _ in 0..5 {
        app.update();
        start_left = indicator_left_px(&app, indicator);
        if start_left.is_some() {
            break;
        }
    }
    let start_left = start_left.expect("sliding indicator starts in pixels");
    assert!(
        start_left < 0.0,
        "the bar starts on the outgoing tab's side, got {start_left}"
    );
    let start_node = app
        .world()
        .get::<Node>(indicator)
        .expect("indicator node")
        .clone();
    let start_old = text_color(&app, old_label);
    let start_new = text_color(&app, new_label);
    assert_eq!(start_new, scheme.on_surface_variant);

    // 100 ms of the 300 ms controller passes muted beneath the strip:
    // the indicator rect and both label colours stay painted at the
    // slide's start.
    set_ticker(&mut app, tabs, false);
    tick(&mut app, Duration::from_millis(100));
    let muted_node = app.world().get::<Node>(indicator).expect("indicator node");
    assert_eq!(
        muted_node.left, start_node.left,
        "no slide write while muted"
    );
    assert_eq!(muted_node.width, start_node.width);
    assert_eq!(
        text_color(&app, old_label),
        start_old,
        "no outgoing label blend write while muted"
    );
    assert_eq!(
        text_color(&app, new_label),
        start_new,
        "no incoming label blend write while muted"
    );

    // Resume paints the accrued position: the bar has moved toward
    // tab 2 (still in pixels, not settled) and both labels sit
    // mid-blend.
    set_ticker(&mut app, tabs, true);
    tick(&mut app, Duration::ZERO);
    let mid_left = indicator_left_px(&app, indicator).expect("resumed slide stays in pixels");
    assert!(
        mid_left > start_left && mid_left < 0.0,
        "the bar jumps to its accrued 100 ms position, start {start_left} resumed {mid_left}"
    );
    assert_ne!(
        text_color(&app, old_label),
        start_old,
        "the outgoing label jumps to its accrued blend"
    );
    assert_ne!(
        text_color(&app, new_label),
        start_new,
        "the incoming label jumps to its accrued blend"
    );
    assert_ne!(
        text_color(&app, new_label),
        scheme.primary,
        "100 ms accrued of 300 ms has not settled the label"
    );

    // The rest of the controller settles the bar and the labels.
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(
        app.world()
            .get::<Node>(indicator)
            .expect("settled indicator")
            .left,
        Val::Percent(50.0),
        "the settled bar returns to the tab centre"
    );
    assert_eq!(text_color(&app, old_label), scheme.on_surface_variant);
    assert_eq!(text_color(&app, new_label), scheme.primary);
}
