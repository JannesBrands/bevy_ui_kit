//! WP-6 regressions: per-state state-layer tints, FAB overlay colours,
//! and icon-button constraints.
//!
//! Flutter resolves the overlay colour from its single state
//! (`ink_well.dart:1352-1372` › `getHighlightColorForType`), so one
//! surface can wash hover in one role and pressed in another: an
//! unselected outlined icon button washes hover/focus in
//! `onSurfaceVariant` but pressed in `onSurface`, both outlined states
//! wash focus at `0.08` (`icon_button.dart:1498-1520` ›
//! `_OutlinedIconButtonDefaultsM3.overlayColor`), and a FAB's
//! `hoverColor`/`focusColor`/`splashColor`
//! (`floating_action_button.dart:506-511,590-592`) tint their layers
//! directly. These tests drive real hover/press/focus frames and read
//! the ripple material uniforms the shader consumes.

use super::common::{current_theme, painted_of, root, test_app, tick};
use super::{click_pointer, hover, press_pointer};

use std::time::Duration;

use bevy::app::App;
use bevy::asset::Assets;
use bevy::color::{LinearRgba, Srgba};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::{Color, Node, Val};
use bevy::ui::BackgroundColor;
use bevy::ui_render::prelude::MaterialNode;

use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::actions::{
    Fab, Md3ExtendedFab, Md3Fab, Md3IconButton, Md3IconButtonConstraints, Md3IconButtonVariant,
    Md3TapTargetSize,
};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::effects::{Md3RippleMaterial, Md3StackedHighlights, Md3StateLayerFade};
use bevy_ui_material::foundations::theme::Md3Theme;

/// A test app whose ripple materials actually attach (the production
/// plugin only feeds uniforms when the asset store exists).
fn annotated_app() -> App {
    let mut app = test_app();
    app.init_resource::<Assets<Md3RippleMaterial>>();
    app
}

/// The `(state_layer_color, state_alpha, splash_alpha)` uniforms of the
/// painted surface's ripple material.
fn ripple_uniform(app: &App, entity: Entity) -> (LinearRgba, f32, f32) {
    let painted = painted_of(app, entity);
    let handle = app
        .world()
        .get::<MaterialNode<Md3RippleMaterial>>(painted)
        .expect("painted surface carries the ripple material")
        .0
        .id();
    let material = app
        .world()
        .resource::<Assets<Md3RippleMaterial>>()
        .get(handle)
        .expect("fed material");
    (
        material.state_layer_color,
        material.state_alpha,
        material.splash_alpha,
    )
}

/// Asserts the uniform RGB matches `want` (linear) within tolerance.
fn assert_rgb_close(got: LinearRgba, want: Color, what: &str) {
    let want = want.to_linear();
    assert!(
        (got.red - want.red).abs() < 1.0e-3
            && (got.green - want.green).abs() < 1.0e-3
            && (got.blue - want.blue).abs() < 1.0e-3,
        "{what}: uniform rgb ({}, {}, {}) vs want ({}, {}, {})",
        got.red,
        got.green,
        got.blue,
        want.red,
        want.green,
        want.blue
    );
}

/// The source-over stack of a settled hover layer under a settled
/// pressed layer (a pointer press is always hovered, so the two
/// `InkHighlight`s stack to `1 - (1 - hover) * (1 - pressed)`,
/// `ink_well.dart:842-850`), as an opaque sRGB colour.
fn stacked_pair_rgb(bottom: Color, bottom_alpha: f32, top: Color, top_alpha: f32) -> Color {
    let bottom = bottom.to_srgba();
    let top = top.to_srgba();
    let alpha = (1.0 - bottom_alpha).mul_add(-(1.0 - top_alpha), 1.0);
    let mix = |bottom_channel: f32, top_channel: f32| {
        (top_channel.mul_add(top_alpha, bottom_channel * bottom_alpha * (1.0 - top_alpha))) / alpha
    };
    Color::Srgba(Srgba::new(
        mix(bottom.red, top.red),
        mix(bottom.green, top.green),
        mix(bottom.blue, top.blue),
        1.0,
    ))
}

/// Asserts an alpha uniform within tolerance.
fn assert_alpha_close(got: f32, want: f32, what: &str) {
    assert!((got - want).abs() < 1.0e-5, "{what}: alpha {got} vs {want}");
}

/// Spawns an unselected outlined toggle icon button in a fresh app.
fn outlined_toggle_app() -> (App, Entity, Md3Theme) {
    let mut app = annotated_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Star)
            .variant(Md3IconButtonVariant::Outlined)
            .toggle(false)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    (app, button, theme)
}

#[test]
fn outlined_icon_button_paints_per_state_washes() {
    // Unselected outlined (`icon_button.dart:1498-1520`): hover/focus
    // `onSurfaceVariant`, pressed `onSurface`, focus alpha `0.08`.
    let (mut app, button, theme) = outlined_toggle_app();
    let scheme = theme.color_scheme();
    let fade = app.world().get::<Md3StateLayerFade>(button).expect("fade");
    assert_eq!(fade.hover_token, Some(SemanticToken::OnSurfaceVariant));
    assert_eq!(fade.pressed_token, Some(SemanticToken::OnSurface));
    assert_eq!(fade.focus_token, Some(SemanticToken::OnSurfaceVariant));
    assert!(
        (fade.focus_alpha - 0.08).abs() < 1e-6,
        "outlined focus alpha"
    );
    let stacked = app
        .world()
        .get::<Md3StackedHighlights>(button)
        .expect("stacked");
    assert_eq!(stacked.hover_token, Some(SemanticToken::OnSurfaceVariant));
    assert_eq!(stacked.pressed_token, Some(SemanticToken::OnSurface));
    assert!((stacked.focus_alpha - 0.08).abs() < 1e-6);

    // Hover settles at onSurfaceVariant @ 0.08.
    hover(&mut app, button, true);
    tick(&mut app, Duration::from_secs_f32(0.05));
    let (rgb, alpha, _) = ripple_uniform(&app, button);
    assert_alpha_close(alpha, 0.08, "hover wash");
    assert_rgb_close(
        rgb,
        scheme.color(SemanticToken::OnSurfaceVariant),
        "hover wash role",
    );

    // A pointer press is hovered+pressed: the hover wash
    // (`onSurfaceVariant` @ 0.08) stacks under the pressed wash
    // (`onSurface` @ 0.10) to 0.172, each layer in its own role.
    let (mut app, button, theme) = outlined_toggle_app();
    let scheme = theme.color_scheme();
    press_pointer(&mut app, button);
    tick(&mut app, Duration::from_secs_f32(0.2));
    let (rgb, alpha, _) = ripple_uniform(&app, button);
    assert_alpha_close(alpha, 0.172, "hovered+pressed stacked wash");
    assert_rgb_close(
        rgb,
        stacked_pair_rgb(
            scheme.color(SemanticToken::OnSurfaceVariant),
            0.08,
            scheme.color(SemanticToken::OnSurface),
            0.10,
        ),
        "pressed layer keeps the onSurface role over the hover role",
    );

    // Focused alone settles at onSurfaceVariant @ 0.08 (the outlined
    // focus alpha, not the 0.10 token).
    let (mut app, button, theme) = outlined_toggle_app();
    let scheme = theme.color_scheme();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(button, FocusCause::Navigated);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_secs_f32(0.05));
    let (rgb, alpha, _) = ripple_uniform(&app, button);
    assert_alpha_close(alpha, 0.08, "outlined focus wash");
    assert_rgb_close(
        rgb,
        scheme.color(SemanticToken::OnSurfaceVariant),
        "focus wash role",
    );
}

#[test]
fn toggling_an_outlined_icon_button_swaps_its_wash_roles() {
    // Selected outlined washes every state in `onInverseSurface`
    // (`icon_button.dart:1500-1510`); the toggle repaint must move the
    // per-state tokens with the palette, not leave the unselected row.
    let (mut app, button, theme) = outlined_toggle_app();
    let scheme = theme.color_scheme();
    click_pointer(&mut app, button);

    let fade = app.world().get::<Md3StateLayerFade>(button).expect("fade");
    assert_eq!(fade.hover_token, Some(SemanticToken::InverseOnSurface));
    assert_eq!(fade.pressed_token, Some(SemanticToken::InverseOnSurface));
    assert_eq!(fade.focus_token, Some(SemanticToken::InverseOnSurface));
    assert!(
        (fade.focus_alpha - 0.08).abs() < 1e-6,
        "focus alpha stays 0.08"
    );
    let stacked = app
        .world()
        .get::<Md3StackedHighlights>(button)
        .expect("stacked");
    assert_eq!(stacked.hover_token, Some(SemanticToken::InverseOnSurface));

    // The click leaves the pointer hovering: the hover wash is the
    // selected role now.
    tick(&mut app, Duration::from_secs_f32(0.05));
    let (rgb, alpha, _) = ripple_uniform(&app, button);
    assert_alpha_close(alpha, 0.08, "selected hover wash");
    assert_rgb_close(
        rgb,
        scheme.color(SemanticToken::InverseOnSurface),
        "selected hover wash role",
    );
}

/// Spawns a FAB with the three overlay colours set, in a fresh app.
fn coloured_fab_app() -> (App, Entity) {
    let mut app = annotated_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .hover_color(Color::srgb(1.0, 0.0, 0.0))
            .focus_color(Color::srgb(0.0, 1.0, 0.0))
            .splash_color(Color::srgb(0.0, 0.0, 1.0))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    (app, fab)
}

/// The splash-disc colour uniform of the painted surface's ripple
/// material.
fn ripple_disc_color(app: &App, entity: Entity) -> LinearRgba {
    let painted = painted_of(app, entity);
    let handle = app
        .world()
        .get::<MaterialNode<Md3RippleMaterial>>(painted)
        .expect("painted surface carries the ripple material")
        .0
        .id();
    app.world()
        .resource::<Assets<Md3RippleMaterial>>()
        .get(handle)
        .expect("fed material")
        .splash_color
}

#[test]
fn fab_overlay_colours_reach_the_material_uniforms() {
    // `floating_action_button.dart:590-592` forwards focus/hover/splash
    // colours into the ink feature: hover tints the hover layer, focus
    // the focus layer, and splash paints the disc, while the pressed
    // layer keeps the plain `highlightColor` grey — the FAB passes no
    // `highlightColor` (`button.dart:400-403`; M3 hover/focus/disc
    // defaults wash `onPrimaryContainer` at 0.08/0.10/0.10,
    // `_FABDefaultsM3`).
    let (mut app, fab) = coloured_fab_app();
    let fade = app.world().get::<Md3StateLayerFade>(fab).expect("fade");
    assert_eq!(fade.hover_tint, Some(Color::srgb(1.0, 0.0, 0.0)));
    assert_eq!(fade.focus_tint, Some(Color::srgb(0.0, 1.0, 0.0)));
    assert_eq!(fade.pressed_tint, Some(Color::srgb(0.0, 0.0, 1.0)));
    let stacked = app
        .world()
        .get::<Md3StackedHighlights>(fab)
        .expect("stacked");
    assert_eq!(stacked.hover_tint, Some(Color::srgb(1.0, 0.0, 0.0)));
    assert_eq!(stacked.splash_tint, Some(Color::srgb(0.0, 0.0, 1.0)));
    assert!(stacked.pressed_plain_highlight);

    hover(&mut app, fab, true);
    tick(&mut app, Duration::from_secs_f32(0.05));
    let (rgb, alpha, _) = ripple_uniform(&app, fab);
    assert_alpha_close(alpha, 0.08, "FAB hover wash");
    assert_rgb_close(rgb, Color::srgb(1.0, 0.0, 0.0), "hoverColor wash");

    // Focus washes the focus colour at the 0.10 token.
    let (mut app, fab) = coloured_fab_app();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(fab, FocusCause::Navigated);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_secs_f32(0.05));
    let (rgb, alpha, _) = ripple_uniform(&app, fab);
    assert_alpha_close(alpha, 0.10, "FAB focus wash");
    assert_rgb_close(rgb, Color::srgb(0.0, 1.0, 0.0), "focusColor wash");

    // A pointer press stacks the hover colour (red @ 0.08) under the
    // plain pressed highlight (theme grey 0xBC @ 0x66 settled) to
    // 1-(1-0.08)*(1-0.4) = 0.448; the splash disc itself still paints
    // the splash colour (blue), and the splash alpha snapshot stays
    // the pressed token (plan WP-6 step 4).
    let (mut app, fab) = coloured_fab_app();
    press_pointer(&mut app, fab);
    tick(&mut app, Duration::from_secs_f32(0.2));
    let (rgb, alpha, splash_alpha) = ripple_uniform(&app, fab);
    assert_alpha_close(alpha, 0.448, "FAB hovered+pressed stacked wash");
    assert_rgb_close(
        rgb,
        stacked_pair_rgb(
            Color::srgb(1.0, 0.0, 0.0),
            0.08,
            Color::srgb_u8(0xBC, 0xBC, 0xBC),
            102.0_f32 / 255.0,
        ),
        "highlight grey layer over the hoverColor layer",
    );
    assert_rgb_close(
        ripple_disc_color(&app, fab),
        Color::srgb(0.0, 0.0, 1.0),
        "splashColor disc independent of the pressed layer",
    );
    assert_alpha_close(splash_alpha, 0.10, "splash alpha snapshot unchanged");

    // The extended FAB carries the same three colours to its layers.
    let mut app = annotated_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let extended = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Add")
            .hover_color(Color::srgb(1.0, 0.0, 0.0))
            .focus_color(Color::srgb(0.0, 1.0, 0.0))
            .splash_color(Color::srgb(0.0, 0.0, 1.0))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let fade = app
        .world()
        .get::<Md3StateLayerFade>(extended)
        .expect("fade");
    assert_eq!(fade.hover_tint, Some(Color::srgb(1.0, 0.0, 0.0)));
    assert_eq!(fade.focus_tint, Some(Color::srgb(0.0, 1.0, 0.0)));
    assert_eq!(fade.pressed_tint, Some(Color::srgb(0.0, 0.0, 1.0)));
}

#[test]
fn fab_hover_color_mutation_repaints_through_changed_sync() {
    // The standard-FAB `Changed` sync repaints the palette like a fresh
    // spawn (WP-1), overlay colours included.
    let mut app = annotated_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let mutated = Color::srgb(0.2, 0.4, 0.6);
    app.world_mut()
        .get_mut::<Fab>(fab)
        .expect("fab spec")
        .hover_color = Some(mutated);
    app.update();

    let fade = app.world().get::<Md3StateLayerFade>(fab).expect("fade");
    assert_eq!(fade.hover_tint, Some(mutated));
    let stacked = app
        .world()
        .get::<Md3StackedHighlights>(fab)
        .expect("stacked");
    assert_eq!(stacked.hover_tint, Some(mutated));

    hover(&mut app, fab, true);
    tick(&mut app, Duration::from_secs_f32(0.05));
    let (rgb, alpha, _) = ripple_uniform(&app, fab);
    assert_alpha_close(alpha, 0.08, "mutated hover wash");
    assert_rgb_close(rgb, mutated, "mutated hoverColor wash");
}

#[test]
fn icon_button_constraints_set_painted_bounds_and_keep_the_footprint_floor() {
    // `IconButton.constraints` maps onto `minimumSize`/`maximumSize`
    // (`icon_button.dart:721-726`): the painted node carries the bounds,
    // while a padded tap target still floors the outer footprint at
    // 48 dp around a smaller painted surface.
    let mut app = annotated_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let small = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Star)
            .constraints(
                Md3IconButtonConstraints::new(32.0, 32.0)
                    .with_max_width_dp(64.0)
                    .with_max_height_dp(48.0),
            )
            .spawn(&mut commands, parent, &theme)
    };
    let large = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Star)
            .constraints(Md3IconButtonConstraints::new(56.0, 56.0))
            .spawn(&mut commands, parent, &theme)
    };
    let shrink_wrapped = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Star)
            .tap_target_size(Md3TapTargetSize::ShrinkWrap)
            .constraints(Md3IconButtonConstraints::new(32.0, 32.0))
            .spawn(&mut commands, parent, &theme)
    };
    let raised_max = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Star)
            .constraints(Md3IconButtonConstraints::new(48.0, 48.0).with_max_width_dp(32.0))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let painted = |entity: Entity| {
        app.world()
            .get::<Node>(painted_of(&app, entity))
            .expect("painted node")
            .clone()
    };
    let outer_min = |entity: Entity| {
        let outer = app.world().get::<Node>(entity).expect("root node");
        (outer.min_width, outer.min_height)
    };

    let node = painted(small);
    assert_eq!(node.min_width, Val::Px(32.0), "constraints min width");
    assert_eq!(node.min_height, Val::Px(32.0), "constraints min height");
    assert_eq!(node.max_width, Val::Px(64.0), "constraints max width");
    assert_eq!(node.max_height, Val::Px(48.0), "constraints max height");
    assert_eq!(
        node.width,
        Val::Auto,
        "a width minimum drops the tight tier width"
    );
    assert_eq!(
        outer_min(small),
        (Val::Px(48.0), Val::Px(48.0)),
        "padded footprint still floors at 48 dp"
    );

    let node = painted(large);
    assert_eq!(node.min_width, Val::Px(56.0));
    assert_eq!(node.min_height, Val::Px(56.0));
    assert_eq!(
        outer_min(large),
        (Val::Px(56.0), Val::Px(56.0)),
        "a minimum above 48 dp raises the footprint"
    );

    assert_eq!(
        outer_min(shrink_wrapped),
        (Val::Px(32.0), Val::Px(32.0)),
        "shrink-wrap lets the footprint follow the constraints down"
    );

    let node = painted(raised_max);
    assert_eq!(
        node.max_width,
        Val::Px(48.0),
        "a maximum below its minimum is raised to the minimum"
    );
}

/// The shader blends against the colour behind the surface. A container
/// between the button and the page, like a snack bar, decides it.
#[test]
fn the_ripple_backdrop_is_the_nearest_opaque_background() {
    let (mut app, button, theme) = outlined_toggle_app();
    let backdrop = |app: &App| {
        let handle = app
            .world()
            .get::<MaterialNode<Md3RippleMaterial>>(painted_of(app, button))
            .expect("ripple material")
            .0
            .id();
        app.world()
            .resource::<Assets<Md3RippleMaterial>>()
            .get(handle)
            .expect("fed material")
            .backdrop_color
    };
    tick(&mut app, Duration::ZERO);
    assert_rgb_close(
        backdrop(&app),
        theme.color_scheme().color(SemanticToken::Surface),
        "no container",
    );

    let parent = app.world().get::<ChildOf>(button).expect("parent").parent();
    let dark = Color::srgb(0.2, 0.18, 0.21);
    app.world_mut()
        .entity_mut(parent)
        .insert(BackgroundColor(dark));
    tick(&mut app, Duration::ZERO);
    assert_rgb_close(backdrop(&app), dark, "opaque container");

    // A translucent background does not hide what is behind it.
    app.world_mut()
        .entity_mut(parent)
        .insert(BackgroundColor(Color::srgba(0.0, 1.0, 0.0, 0.5)));
    tick(&mut app, Duration::ZERO);
    assert_rgb_close(
        backdrop(&app),
        theme.color_scheme().color(SemanticToken::Surface),
        "translucent container",
    );
}
