use super::common::{
    assert_close, current_theme, pump, px, spawn_widget, test_app, test_app_with_raised_clamp,
};

use super::{EPS, click_pointer, text_with_token};

use bevy::app::App;
use bevy::color::Color;
use std::sync::{Arc, Mutex};

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};

use bevy::ecs::observer::On;

use bevy::prelude::{BackgroundColor, Node, Text, Val, Vec2};
use bevy::text::{FontSize, LetterSpacing, LineHeight, TextFont};

use bevy::ui::{AlignItems, ComputedNode, FlexDirection, Overflow, UiRect, UiTransform};

use bevy::ui_widgets::Button as UiWidgetButton;

use bevy_ui_foundation::{
    MainAxisAlignment, OverflowBarAlignment, OverflowBarNode, TextDirection as BarTextDirection,
    VerticalDirection,
};

use bevy_ui_material::components::actions::Md3ActionPaintedSurface;
use bevy_ui_material::components::communication::{
    BANNER_ACTION_GAP_DP, BANNER_MAX_CONTENT_TEXT_SCALE, BANNER_MIN_ACTION_BAR_HEIGHT_DP,
    BANNER_TRANSITION_DURATION_SECS, Md3Banner, Md3BannerActionButton, Md3BannerActionPressed,
    Md3BannerState, Md3BannerTransition,
};
use bevy_ui_material::core::layout::Md3EdgeInsets;

use bevy_ui_material::{
    ElevationLevel, Md3Theme, SemanticToken, ThemeBackgroundColor, ThemeElevation,
    ThemeTextScaleClamp,
};

/// Counts every stock button in the world.
fn button_count(app: &mut App) -> usize {
    let world = app.world_mut();
    let mut query = world.query::<&UiWidgetButton>();
    query.iter(world).count()
}

/// Returns the first descendant of `root` carrying an [`OverflowBarNode`].
fn find_overflow_bar(app: &App, root: Entity) -> Option<Entity> {
    let mut stack = app
        .world()
        .get::<Children>(root)
        .map_or_else(Vec::new, |children| children.iter().copied().collect());
    while let Some(entity) = stack.pop() {
        if app.world().get::<OverflowBarNode>(entity).is_some() {
            return Some(entity);
        }
        if let Some(children) = app.world().get::<Children>(entity) {
            stack.extend(children.iter().copied());
        }
    }
    None
}

/// Returns the divider overlay entity of `banner` (the 1dp absolute
/// line on the surface's bottom edge).
fn divider_of(app: &App, banner: Entity) -> Entity {
    let mut stack = vec![banner];
    while let Some(entity) = stack.pop() {
        if let Some(node) = app.world().get::<Node>(entity)
            && node.height == Val::Px(1.0)
            && node.position_type == bevy::ui::PositionType::Absolute
        {
            return entity;
        }
        if let Some(children) = app.world().get::<Children>(entity) {
            stack.extend(children.iter().copied());
        }
    }
    panic!("banner divider overlay");
}

/// Returns the first descendant of `root` whose [`Text`] equals `needle`.
fn find_banner_text(app: &App, root: Entity, needle: &str) -> Option<Entity> {
    let mut stack = app
        .world()
        .get::<Children>(root)
        .map_or_else(Vec::new, |children| children.iter().copied().collect());
    while let Some(entity) = stack.pop() {
        if app
            .world()
            .get::<Text>(entity)
            .is_some_and(|text| text.0 == needle)
        {
            return Some(entity);
        }
        if let Some(children) = app.world().get::<Children>(entity) {
            stack.extend(children.iter().copied());
        }
    }
    None
}

/// Returns the painted font size of `entity` in px.
fn font_size_px(app: &App, entity: Entity) -> f32 {
    match app
        .world()
        .get::<TextFont>(entity)
        .expect("text font")
        .font_size
    {
        FontSize::Px(px) => px,
        other => panic!("expected pixel font size, got {other:?}"),
    }
}

#[test]
fn banner_layout_actions_and_divider() {
    let mut app = test_app_with_raised_clamp();
    let banner = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Banner::new("An update is available")
            .with_action("Later")
            .with_action("Update")
            .spawn(commands, parent, theme)
    });

    // Two actions move below the content, matching
    // `actions.length == 1 && !forceActionsBelow`.
    let state = app
        .world()
        .entity(banner)
        .get::<Md3BannerState>()
        .expect("banner state")
        .clone();
    assert!(!state.is_single_row());
    assert_eq!(state.action_labels(), vec!["Later", "Update"]);

    let scheme = current_theme(&app).color_scheme();
    assert_eq!(
        app.world()
            .entity(banner)
            .get::<BackgroundColor>()
            .map(|color| color.0),
        Some(scheme.surface_container_low),
        "M3 banner surface"
    );
    // Flutter's code default is elevation 0 (`banner.dart:375`); the M3
    // token elevation of 1.0 (`banner.dart:500-502`) is never consulted.
    assert_eq!(
        app.world()
            .entity(banner)
            .get::<ThemeElevation>()
            .map(|elevation| elevation.level),
        Some(ElevationLevel::Level0),
        "Flutter banner elevation default"
    );
    assert_eq!(button_count(&mut app), 2, "one button per action");
    let message = text_with_token(&mut app, SemanticToken::OnSurface);
    assert_eq!(
        app.world()
            .entity(message)
            .get::<Text>()
            .map(|text| text.0.as_str()),
        Some("An update is available")
    );
    let action = find_banner_text(&app, banner, "Later").expect("banner action label");
    assert_eq!(
        app.world()
            .entity(action)
            .get::<Text>()
            .map(|text| text.0.as_str()),
        Some("Later")
    );
    // At the default elevation zero the banner closes with the
    // outline-variant divider instead of a shadow (`banner.dart:425`):
    // a 1dp overlay line inside the surface's last layout row, with no
    // border-box growth.
    let divider = divider_of(&app, banner);
    assert_eq!(
        app.world()
            .entity(banner)
            .get::<Node>()
            .map(|node| node.border),
        Some(UiRect::ZERO),
        "a default (flat) banner has no border-box divider"
    );
    assert_eq!(
        app.world()
            .entity(divider)
            .get::<BackgroundColor>()
            .map(|color| color.0),
        Some(scheme.outline_variant)
    );
    assert_eq!(
        app.world()
            .entity(divider)
            .get::<ThemeBackgroundColor>()
            .map(|marker| marker.0),
        Some(SemanticToken::OutlineVariant)
    );
    let banner_node = app
        .world()
        .entity(banner)
        .get::<Node>()
        .expect("banner node")
        .clone();
    assert_close(
        px(banner_node.margin.bottom),
        0.0,
        EPS,
        "no elevated bottom margin at elevation zero",
    );

    // One action shares the message row and keeps the 52 dp action bar.
    let mut single_app = test_app_with_raised_clamp();
    let single = spawn_widget(&mut single_app, |commands, parent, theme| {
        Md3Banner::new("An action")
            .with_action("OK")
            .spawn(commands, parent, theme)
    });
    let state = single_app
        .world()
        .entity(single)
        .get::<Md3BannerState>()
        .expect("banner state")
        .clone();
    assert!(state.is_single_row());
    assert_eq!(button_count(&mut single_app), 1);

    // The zero-elevation variant paints the outline-variant divider instead.
    let mut flat_app = test_app_with_raised_clamp();
    let flat = spawn_widget(&mut flat_app, |commands, parent, theme| {
        Md3Banner::new("Flat")
            .with_action("OK")
            .with_elevation(ElevationLevel::Level0)
            .spawn(commands, parent, theme)
    });
    let node = flat_app
        .world()
        .entity(flat)
        .get::<Node>()
        .expect("banner node")
        .clone();
    assert_eq!(
        node.border,
        UiRect::ZERO,
        "divider is an overlay, not a border"
    );
    assert_close(px(node.margin.bottom), 0.0, EPS, "no elevated margin");
    let scheme = current_theme(&flat_app).color_scheme();
    let divider = divider_of(&flat_app, flat);
    assert_eq!(
        flat_app
            .world()
            .entity(divider)
            .get::<BackgroundColor>()
            .map(|color| color.0),
        Some(scheme.outline_variant)
    );
    assert_eq!(
        flat_app
            .world()
            .entity(divider)
            .get::<ThemeBackgroundColor>()
            .map(|marker| marker.0),
        Some(SemanticToken::OutlineVariant)
    );
}

#[test]
fn banner_transition_height_slide_and_reduced_motion() {
    // Direct mapping: height is fastOutSlowIn(parent) over 250 ms
    // (`material/banner.dart:24-25`), slide-out is -exit × height on exit.
    let mut transition = Md3BannerTransition::default();
    transition.advance(0.125, false);
    assert_close(transition.progress(), 0.5, EPS, "banner parent at 125 ms");
    assert_close(
        transition.height_factor(),
        0.7756,
        0.005,
        "fastOutSlowIn(0.5) banner height at 125 ms",
    );
    assert_close(
        transition.slide_offset_fraction(),
        0.0,
        EPS,
        "no slide while showing",
    );
    transition.advance(0.125, false);
    assert_close(
        transition.height_factor(),
        1.0,
        EPS,
        "banner fully shown at 250 ms",
    );
    transition.begin_exit();
    transition.advance(0.125, false);
    assert_close(
        transition.progress(),
        0.5,
        EPS,
        "banner parent at exit midpoint",
    );
    assert_close(
        transition.height_factor(),
        0.7756,
        0.005,
        "height curve applies to the reversing parent",
    );
    assert_close(
        transition.slide_offset_fraction(),
        -0.5,
        EPS,
        "slide-out is -height × (1 - progress) at the exit midpoint",
    );
    assert!(transition.is_mounted(), "still mounted during the exit");
    transition.advance(0.125, false);
    assert_close(
        transition.height_factor(),
        0.0,
        EPS,
        "height gone at exit end",
    );
    assert_close(
        transition.slide_offset_fraction(),
        -1.0,
        EPS,
        "fully slid out",
    );
    assert!(
        !transition.is_mounted(),
        "unmounted once the exit completes"
    );

    // Spawned banner: the transition component drives the painted transform.
    let mut app = test_app_with_raised_clamp();
    let banner = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Banner::new("Notice")
            .with_action("OK")
            .spawn(commands, parent, theme)
    });
    pump(&mut app, BANNER_TRANSITION_DURATION_SECS / 2.0);
    let transition = app
        .world()
        .entity(banner)
        .get::<Md3BannerTransition>()
        .copied()
        .expect("banner transition");
    assert_close(
        transition.height_factor(),
        0.7756,
        0.005,
        "spawned banner mid-height at 125 ms",
    );
    // The height reveal clips instead of squashing: scale stays 1.0, the
    // surface carries `Overflow::clip()`, and its explicit height is
    // `natural height × height_factor`. Seed the content wrapper with a
    // fake 100 dp layout (headless has no measurement) and re-run one
    // zero-delta frame.
    let scale_y = app
        .world()
        .entity(banner)
        .get::<UiTransform>()
        .expect("banner transform")
        .scale
        .y;
    assert_close(scale_y, 1.0, EPS, "no Y squash while clipping");
    let content = app
        .world()
        .entity(banner)
        .get::<Children>()
        .expect("banner children")[0];
    app.world_mut().entity_mut(content).insert(ComputedNode {
        size: Vec2::new(400.0, 100.0),
        ..ComputedNode::default()
    });
    pump(&mut app, 0.0);
    let node = app
        .world()
        .entity(banner)
        .get::<Node>()
        .expect("banner node")
        .clone();
    assert_eq!(node.overflow, Overflow::clip(), "surface clips its content");
    assert_close(
        px(node.height),
        100.0 * transition.height_factor(),
        0.01,
        "clipped banner surface height",
    );

    // Reduced Motion snaps the entrance (and a later exit) instantly.
    let mut reduced = Md3BannerTransition::default();
    reduced.advance(0.001, true);
    assert_close(
        reduced.height_factor(),
        1.0,
        EPS,
        "RM entrance snaps to full height",
    );
    reduced.begin_exit();
    reduced.advance(0.001, true);
    assert_close(
        reduced.height_factor(),
        0.0,
        EPS,
        "RM exit snaps to zero height",
    );
    assert!(!reduced.is_mounted());
}

// ---------------------------------------------------------------------------
// Circle avatar
// ---------------------------------------------------------------------------

#[test]
fn banner_actions_report_index_and_label() {
    let mut app = test_app_with_raised_clamp();
    let banner = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Banner::new("Update available")
            .with_action("Install")
            .with_action("Later")
            .spawn(commands, parent, theme)
    });
    let pressed = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&pressed);
    app.world_mut()
        .entity_mut(banner)
        .observe(move |event: On<Md3BannerActionPressed>| {
            sink.lock()
                .expect("action log")
                .push((event.index, event.label.clone()));
        });

    let buttons: Vec<Entity> = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Md3BannerActionButton)>();
        let mut buttons: Vec<(usize, Entity)> = query
            .iter(world)
            .map(|(entity, button)| (button.index, entity))
            .collect();
        buttons.sort_by_key(|(index, _)| *index);
        buttons.into_iter().map(|(_, entity)| entity).collect()
    };
    assert_eq!(buttons.len(), 2, "one button per banner action");

    for button in buttons {
        click_pointer(&mut app, button);
    }
    assert_eq!(
        *pressed.lock().expect("action log"),
        vec![(0, String::from("Install")), (1, String::from("Later"))],
        "each action reports its own index and label"
    );
}

/// Banner actions are stock `TextButton`s, whose M3 `minimumSize` is
/// 64x40 dp (`material/text_button.dart:554-555`): even a short label such
/// as "OK" paints and hit-tests 64 dp wide inside the 12 dp padding.
#[test]
fn banner_action_buttons_carry_text_button_minimum_width() {
    let mut app = test_app_with_raised_clamp();
    let _banner = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Banner::new("Update available")
            .with_action("OK")
            .spawn(commands, parent, theme)
    });
    let buttons: Vec<Entity> = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Md3BannerActionButton)>();
        query.iter(world).map(|(entity, _)| entity).collect()
    };
    assert_eq!(buttons.len(), 1, "one banner action button");
    // The common-button root floors at the 48dp tap target; the painted
    // text-button surface inside carries the 64x40 minimum.
    let node = app.world().get::<Node>(buttons[0]).expect("action node");
    assert_eq!(node.min_width, Val::Px(64.0));
    assert_eq!(node.min_height, Val::Px(48.0), "48dp tap-target floor");
    let painted = {
        let world = app.world_mut();
        let mut stack = vec![buttons[0]];
        let mut found = None;
        while let Some(entity) = stack.pop() {
            if world.get::<Md3ActionPaintedSurface>(entity).is_some() {
                found = Some(entity);
                break;
            }
            if let Some(children) = world.get::<Children>(entity) {
                stack.extend(children.iter().copied());
            }
        }
        found.expect("painted action surface")
    };
    let painted_node = app.world().get::<Node>(painted).expect("painted node");
    assert_eq!(painted_node.min_width, Val::Px(64.0));
    // The painted 40dp height is the common text button's own minimum
    // (covered by the button suites); the banner only forwards it.
}

#[test]
fn banner_color_overrides_replace_theme_bindings() {
    let mut app = test_app_with_raised_clamp();
    let background = Color::srgb(0.2, 0.3, 0.4);
    let divider = Color::srgb(0.7, 0.6, 0.5);
    let banner = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Banner::new("Notice")
            .with_action("OK")
            .with_elevation(ElevationLevel::Level0)
            .with_background_color(background)
            .with_divider_color(divider)
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        app.world()
            .entity(banner)
            .get::<BackgroundColor>()
            .map(|color| color.0),
        Some(background)
    );
    assert!(
        app.world()
            .entity(banner)
            .get::<ThemeBackgroundColor>()
            .is_none(),
        "an explicit banner colour detaches the theme binding"
    );
    let divider_entity = divider_of(&app, banner);
    assert_eq!(
        app.world()
            .entity(divider_entity)
            .get::<BackgroundColor>()
            .map(|color| color.0),
        Some(divider)
    );
    assert!(
        app.world()
            .entity(divider_entity)
            .get::<ThemeBackgroundColor>()
            .is_none(),
        "an explicit divider colour detaches the theme binding"
    );
}

/// Exiting mid-entrance keeps the painted height continuous: `begin_exit`
/// seeds the exit from the current entrance progress, so the clipped
/// surface height does not jump to full (or zero) on the dismissal frame.
#[test]
fn banner_exit_during_entrance_keeps_height_continuous() {
    let mut app = test_app_with_raised_clamp();
    let banner = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Banner::new("Notice")
            .with_action("OK")
            .spawn(commands, parent, theme)
    });
    // Seed a fake 100 dp content layout (headless has no measurement), as
    // in `banner_transition_height_slide_and_reduced_motion`.
    let content = app
        .world()
        .entity(banner)
        .get::<Children>()
        .expect("banner children")[0];
    app.world_mut().entity_mut(content).insert(ComputedNode {
        size: Vec2::new(400.0, 100.0),
        ..ComputedNode::default()
    });

    // Half-way through the 250 ms entrance: height factor ~0.7756.
    pump(&mut app, BANNER_TRANSITION_DURATION_SECS / 2.0);
    pump(&mut app, 0.0);
    let node = app
        .world()
        .entity(banner)
        .get::<Node>()
        .expect("banner node")
        .clone();
    let mid_height = px(node.height);
    assert_close(
        mid_height,
        100.0 * 0.7756,
        0.05,
        "mid-entrance painted height",
    );

    // Begin the exit right here and repaint one zero-delta frame: the
    // painted height must stay where the entrance left it.
    app.world_mut()
        .get_mut::<Md3BannerTransition>(banner)
        .expect("banner transition")
        .begin_exit();
    pump(&mut app, 0.0);
    let transition = app
        .world()
        .entity(banner)
        .get::<Md3BannerTransition>()
        .copied()
        .expect("banner transition");
    assert_close(
        transition.height_factor(),
        0.7756,
        0.005,
        "height factor is continuous across begin_exit",
    );
    let node = app
        .world()
        .entity(banner)
        .get::<Node>()
        .expect("banner node")
        .clone();
    assert_close(
        px(node.height),
        mid_height,
        0.05,
        "painted height does not jump when exiting mid-entrance",
    );

    // The remaining exit runs the parent to zero over the seeded half.
    pump(&mut app, BANNER_TRANSITION_DURATION_SECS / 2.0);
    let transition = app
        .world()
        .entity(banner)
        .get::<Md3BannerTransition>()
        .copied()
        .expect("banner transition");
    assert_close(
        transition.height_factor(),
        0.0,
        EPS,
        "exit completes at zero height",
    );
    assert!(!transition.is_mounted());
}

/// Flutter clamps the content and action text scales to
/// `_kMaxContentTextScaleFactor = 1.5` (`material/banner.dart:26,404-420`)
/// and paints the message with the `bodyMedium` token line box
/// (14 sp / 20 sp, `banner.dart:518`). At a theme scale of 2.0 the banner
/// must therefore keep 21 px fonts and a 30 px line box — including after
/// a frame, because the typography sync owns the action labels.
#[test]
fn banner_text_scale_is_clamped_at_one_point_five() {
    assert_close(
        BANNER_MAX_CONTENT_TEXT_SCALE,
        1.5,
        EPS,
        "_kMaxContentTextScaleFactor (banner.dart:26)",
    );
    let mut app = test_app_with_raised_clamp();
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_text_scale(2.0);
    let banner = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Banner::new("An update is available")
            .with_action("Later")
            .with_action("Update")
            .spawn(commands, parent, theme)
    });
    // One frame lets the typography sync run over the action labels; the
    // pinned clamp must stop it regrowing them at the theme scale.
    pump(&mut app, 0.0);

    let message = text_with_token(&mut app, SemanticToken::OnSurface);
    assert_close(
        font_size_px(&app, message),
        14.0 * 1.5,
        EPS,
        "bodyMedium 14 sp at the clamped 1.5 scale",
    );
    match app.world().get::<LineHeight>(message) {
        Some(LineHeight::Px(px)) => assert_close(
            *px,
            20.0 * 1.5,
            EPS,
            "bodyMedium token line height 20 sp at the clamped 1.5 scale",
        ),
        other => panic!("banner line height is {other:?}"),
    }
    // bodyMedium tracking (0.25 dp) rides along at the clamped scale:
    // without it the message ends several dp short of Flutter's.
    match app.world().get::<LetterSpacing>(message) {
        Some(LetterSpacing::Px(px)) => assert_close(
            *px,
            0.25 * 1.5,
            EPS,
            "bodyMedium letter spacing 0.25 sp at the clamped 1.5 scale",
        ),
        other => panic!("banner message letter spacing is {other:?}"),
    }

    // The common-button label carries no ThemeTextColor binding of its
    // own (the painted surface does), so find it by its text.
    let action = find_banner_text(&app, banner, "Later").expect("banner action label");
    assert_close(
        font_size_px(&app, action),
        14.0 * 1.5,
        EPS,
        "labelLarge 14 sp at the clamped 1.5 scale",
    );
    let clamp = app
        .world()
        .entity(action)
        .get::<ThemeTextScaleClamp>()
        .copied()
        .expect("action label carries the 1.5 clamp");
    assert_close(clamp.max, 1.5, EPS, "clamp ceiling");
    assert!(clamp.enabled, "clamp is enabled");
    let _ = banner;
}

/// Both action bars are foundation `OverflowBar`s (`banner.dart:366-370`:
/// `spacing: 8`, `overflowAlignment: end`), so on a narrow surface the
/// actions stack end-aligned instead of overflowing the banner.
#[test]
fn banner_action_bars_flip_to_a_column_on_overflow() {
    let mut app = test_app();
    app.add_systems(
        bevy::app::Update,
        bevy_ui_foundation::layout::update_overflow_bars_system,
    );
    let banner = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Banner::new("An update is available")
            .with_action("Later")
            .with_action("Update")
            .spawn(commands, parent, theme)
    });

    let bar = find_overflow_bar(&app, banner).expect("below-content overflow bar");
    let spec = app
        .world()
        .entity(bar)
        .get::<OverflowBarNode>()
        .copied()
        .expect("overflow bar state");
    assert_close(spec.spacing, BANNER_ACTION_GAP_DP, EPS, "spacing 8");
    assert_eq!(spec.alignment, Some(MainAxisAlignment::End));
    assert_eq!(spec.overflow_alignment, OverflowBarAlignment::End);
    assert_eq!(spec.overflow_direction, VerticalDirection::Down);
    assert_eq!(spec.text_direction, BarTextDirection::Ltr);
    assert!(spec.horizontal, "bar starts horizontal");
    let bar_node = app
        .world()
        .entity(bar)
        .get::<Node>()
        .expect("bar node")
        .clone();
    assert_eq!(
        bar_node.min_height,
        Val::Px(BANNER_MIN_ACTION_BAR_HEIGHT_DP),
        "52 dp minimum action-bar height"
    );
    assert_eq!(bar_node.padding.left, Val::Px(8.0));
    assert_eq!(bar_node.padding.right, Val::Px(8.0));
    assert_eq!(bar_node.flex_direction, FlexDirection::Row);

    // Seed a narrow layout: the clip-content parent offers 120 dp while
    // the two 100 dp buttons plus the 8 dp gap need 208 dp.
    let clip_content = app
        .world()
        .entity(banner)
        .get::<Children>()
        .expect("banner children")[0];
    app.world_mut()
        .entity_mut(clip_content)
        .insert(ComputedNode {
            size: Vec2::new(120.0, 100.0),
            ..ComputedNode::default()
        });
    let buttons: Vec<Entity> = app
        .world()
        .entity(bar)
        .get::<Children>()
        .map_or_else(Vec::new, |children| children.iter().copied().collect());
    assert_eq!(buttons.len(), 2, "both actions spawn inside the bar");
    for button in &buttons {
        app.world_mut().entity_mut(*button).insert(ComputedNode {
            size: Vec2::new(100.0, 40.0),
            ..ComputedNode::default()
        });
    }
    pump(&mut app, 0.0);

    let spec = app
        .world()
        .entity(bar)
        .get::<OverflowBarNode>()
        .copied()
        .expect("overflow bar state after flip");
    assert!(!spec.horizontal, "bar flipped to the overflow column");
    let bar_node = app
        .world()
        .entity(bar)
        .get::<Node>()
        .expect("bar node after flip")
        .clone();
    assert_eq!(bar_node.flex_direction, FlexDirection::Column);
    assert_eq!(
        bar_node.align_items,
        AlignItems::FlexEnd,
        "overflow column is end-aligned (banner.dart:120,366-370)"
    );
    for button in &buttons {
        assert_eq!(
            app.world()
                .entity(*button)
                .get::<Node>()
                .expect("button node")
                .flex_shrink,
            0.0,
            "overflow-bar children never shrink (overflow_bar.dart:501)"
        );
    }

    // The single-row bar (one action beside the message) carries the
    // same overflow state.
    let mut single_app = test_app_with_raised_clamp();
    let single = spawn_widget(&mut single_app, |commands, parent, theme| {
        Md3Banner::new("An action")
            .with_action("OK")
            .spawn(commands, parent, theme)
    });
    let single_bar = find_overflow_bar(&single_app, single).expect("single-row overflow bar");
    let single_spec = single_app
        .world()
        .entity(single_bar)
        .get::<OverflowBarNode>()
        .copied()
        .expect("single-row overflow bar state");
    assert_close(single_spec.spacing, 8.0, EPS, "single-row spacing 8");
    assert_eq!(single_spec.overflow_alignment, OverflowBarAlignment::End);
    assert!(single_spec.horizontal);
    assert_eq!(
        single_app
            .world()
            .entity(single_bar)
            .get::<Node>()
            .expect("single-row bar node")
            .min_height,
        Val::Px(BANNER_MIN_ACTION_BAR_HEIGHT_DP)
    );
}

/// Flutter's `padding` / `leadingPadding` (`banner.dart:194-212,349-358`)
/// override the directional defaults; the builder accepts them as
/// physical [`Md3EdgeInsets`].
#[test]
fn banner_padding_overrides_replace_the_directional_defaults() {
    let mut app = test_app_with_raised_clamp();
    let banner = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Banner::new("Notice")
            .with_leading("!")
            .with_action("OK")
            .with_padding(Md3EdgeInsets::new(30.0, 20.0, 10.0, 5.0))
            .with_leading_padding(Md3EdgeInsets::new(1.0, 2.0, 3.0, 4.0))
            .spawn(commands, parent, theme)
    });

    let message = find_banner_text(&app, banner, "Notice").expect("message");
    let row = app
        .world()
        .entity(message)
        .get::<ChildOf>()
        .expect("message parent")
        .parent();
    assert_eq!(
        app.world()
            .entity(row)
            .get::<Node>()
            .expect("row node")
            .padding,
        UiRect::new(Val::Px(5.0), Val::Px(20.0), Val::Px(30.0), Val::Px(10.0)),
        "content padding override (left, right, top, bottom)"
    );
    let leading = find_banner_text(&app, banner, "!").expect("leading glyph");
    assert_eq!(
        app.world()
            .entity(leading)
            .get::<Node>()
            .expect("leading node")
            .padding,
        UiRect::new(Val::Px(4.0), Val::Px(2.0), Val::Px(1.0), Val::Px(3.0)),
        "leading padding override (left, right, top, bottom)"
    );

    // Without overrides the multi-row defaults apply: content
    // `(start: 16, top: 24, end: 16, bottom: 4)` and leading `end: 16`
    // (`banner.dart:349-358`), physical in LTR.
    let mut default_app = test_app_with_raised_clamp();
    let default_banner = spawn_widget(&mut default_app, |commands, parent, theme| {
        Md3Banner::new("Notice")
            .with_leading("!")
            .with_action("A")
            .with_action("B")
            .spawn(commands, parent, theme)
    });
    let message = find_banner_text(&default_app, default_banner, "Notice").expect("message");
    let row = default_app
        .world()
        .entity(message)
        .get::<ChildOf>()
        .expect("message parent")
        .parent();
    assert_eq!(
        default_app
            .world()
            .entity(row)
            .get::<Node>()
            .expect("row node")
            .padding,
        UiRect::new(Val::Px(16.0), Val::Px(16.0), Val::Px(24.0), Val::Px(4.0)),
        "default multi-row content padding"
    );
    let leading = find_banner_text(&default_app, default_banner, "!").expect("leading");
    assert_eq!(
        default_app
            .world()
            .entity(leading)
            .get::<Node>()
            .expect("leading node")
            .padding,
        UiRect::new(Val::Px(0.0), Val::Px(16.0), Val::Px(0.0), Val::Px(0.0)),
        "default leading padding is end: 16 (right in LTR)"
    );
}
