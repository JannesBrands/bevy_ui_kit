//! State layer, ripple, splash, and highlight samples (MD3-F09, F10).

use bevy::color::Alpha;
use bevy::ecs::observer::On;
use bevy::ecs::schedule::Schedules;
use bevy::ecs::system::Query;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::*;
use bevy::ui_widgets::Button as UiWidgetButton;
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::effects::{
    HOVER_STATE_FADE_SECS, PRESSED_STATE_FADE_SECS, RIPPLE_FADE_OUT_CANCEL_SECS,
};
use bevy_ui_material::foundations::state_layer::StateLayerTokens;
use bevy_ui_material::{
    Md3MaxSplashes, Md3RippleState, Md3ShapeMorphState, Md3SplashFactory, Md3StackedHighlights,
    Md3StateLayerFade, Md3Theme, MorphShapeId, SemanticToken,
};

use super::helpers;
use crate::runtime::SampleContext;

/// Entities and interaction flags for the state-layer preview on the page.
#[derive(Component)]
struct StateLayerDemo {
    state: Md3InteractionState,
    surface: Entity,
    overlay: Entity,
    label: Entity,
    readout: Entity,
    flag_buttons: Vec<Entity>,
}

/// Returns the name of the most significant active flag, in precedence order.
fn active_state_name(state: &Md3InteractionState) -> &'static str {
    if state.disabled {
        "disabled"
    } else if state.dragged {
        "dragged"
    } else if state.pressed {
        "pressed"
    } else if state.hovered {
        "hovered"
    } else if state.focused {
        "focused"
    } else if state.selected {
        "selected"
    } else if state.error {
        "error"
    } else {
        "enabled"
    }
}

/// Formats the active state, the layer/content/container alphas, and the fade duration.
fn state_layer_summary(theme: &Md3Theme, state: &Md3InteractionState, duration: f32) -> String {
    format!(
        "active {} · layer {:.2} · content {:.2} · container {:.2} · fade target {:.2} over {:.3}s{}",
        active_state_name(state),
        state.state_layer_alpha(),
        state.content_alpha(),
        state.container_alpha(),
        state.state_layer_alpha(),
        duration,
        if theme.reduced_motion {
            " (reduced motion)"
        } else {
            ""
        },
    )
}

/// Repaints the preview for a new interaction state and retargets its fade.
///
/// Returns the formatted summary that was written to the readout.
#[allow(clippy::too_many_arguments)]
fn refresh_state_layer(
    theme: &Md3Theme,
    state: Md3InteractionState,
    surface: Entity,
    overlay: Entity,
    label: Entity,
    readout: Entity,
    backgrounds: &mut Query<&mut BackgroundColor>,
    text_colors: &mut Query<&mut TextColor>,
    fades: &mut Query<&mut Md3StateLayerFade>,
    texts: &mut Query<&mut Text>,
) -> String {
    let scheme = theme.color_scheme();
    let base = if state.disabled {
        scheme
            .on_surface
            .with_alpha(StateLayerTokens::DISABLED_CONTAINER)
    } else {
        scheme.primary
    };
    if let Ok(mut bg) = backgrounds.get_mut(surface) {
        bg.0 = base;
    }
    // The overlay must follow the driven fade, not jump to the target: after
    // the retarget below the fade still reports its starting alpha, and
    // `advance_state_layer_fade_system` interpolates from there.
    let start_alpha = fades
        .get(surface)
        .map_or_else(|_| state.state_layer_alpha(), |fade| fade.alpha());
    if let Ok(mut bg) = backgrounds.get_mut(overlay) {
        bg.0 = scheme.on_surface.with_alpha(start_alpha);
    }
    if let Ok(mut color) = text_colors.get_mut(label) {
        color.0 = if state.disabled {
            scheme
                .on_surface
                .with_alpha(StateLayerTokens::DISABLED_CONTENT)
        } else {
            scheme.on_primary
        };
    }
    let pressed_like = state.pressed || state.dragged;
    let base_duration = if pressed_like {
        PRESSED_STATE_FADE_SECS
    } else {
        HOVER_STATE_FADE_SECS
    };
    let duration = if theme.reduced_motion {
        base_duration * bevy_ui_material::REDUCED_MOTION_SCALE
    } else {
        base_duration
    };
    if let Ok(mut fade) = fades.get_mut(surface) {
        let current = fade.alpha();
        fade.retarget(current, state.state_layer_alpha(), pressed_like, duration);
    }
    let summary = state_layer_summary(theme, &state, duration);
    helpers::update_status(texts, readout, summary.clone());
    summary
}

/// Sample-owned driver for the plain-node state-layer fade: the shared
/// fade system only advances ripple entities, so this preview advances its
/// own `Md3StateLayerFade` and paints the interpolated overlay alpha.
fn advance_state_layer_fade_system(
    time: Res<Time>,
    theme: Res<Md3Theme>,
    demos: Query<&StateLayerDemo>,
    mut fades: Query<&mut Md3StateLayerFade>,
    mut backgrounds: Query<&mut BackgroundColor>,
) {
    let Ok(demo) = demos.single() else {
        return;
    };
    let Ok(mut fade) = fades.get_mut(demo.surface) else {
        return;
    };
    let alpha = fade.advance(time.delta_secs());
    if let Ok(mut bg) = backgrounds.get_mut(demo.overlay) {
        bg.0 = theme
            .color_scheme()
            .on_surface
            .with_alpha(alpha.clamp(0.0, 1.0));
    }
}

/// Links a flag button to the label entity that shows its on/off state.
#[derive(Component)]
struct FlagButtonLabel {
    label: Entity,
    name: &'static str,
}

/// Returns whether the named interaction flag is set on `state`.
fn flag_is_on(state: &Md3InteractionState, name: &str) -> bool {
    match name {
        "Hovered" => state.hovered,
        "Focused" => state.focused,
        "Pressed" => state.pressed,
        "Dragged" => state.dragged,
        "Selected" => state.selected,
        "Disabled" => state.disabled,
        "Error" => state.error,
        _ => false,
    }
}

/// Finds the first descendant of `entity` whose `Text` equals `text`.
fn find_descendant_text(world: &World, entity: Entity, text: &str) -> Option<Entity> {
    if let Some(found) = world
        .get::<Text>(entity)
        .and_then(|found| (found.0 == text).then_some(entity))
    {
        return Some(found);
    }
    let children = world.get::<Children>(entity)?;
    for child in children.iter() {
        if let Some(found) = find_descendant_text(world, child, text) {
            return Some(found);
        }
    }
    None
}

/// MD3-F09: State Layers & Interaction States.
pub(super) fn spawn_state_layers(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "State Layers & Interaction States",
        "Toggle independent interaction flags and inspect state-layer precedence, disabled alphas, and fade timing.",
    );
    let status = helpers::status(
        cx,
        page,
        "Toggle hovered, focused, pressed, dragged, selected, disabled, or error in any combination.",
    );
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();
    let readout = helpers::spawn_text(
        cx,
        page,
        state_layer_summary(theme, &Md3InteractionState::new(), HOVER_STATE_FADE_SECS),
        12.0,
        scheme.on_surface_variant,
    );

    let preview = helpers::section(cx, page, "Interactive preview");
    let surface = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(280.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(112.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(16.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(scheme.primary),
            Md3StateLayerFade::default(),
            ChildOf(preview),
        ))
        .id();
    let overlay = cx
        .commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                border_radius: BorderRadius::all(Val::Px(16.0)),
                ..default()
            },
            BackgroundColor(scheme.on_surface.with_alpha(0.0)),
            Pickable::IGNORE,
            ChildOf(surface),
        ))
        .id();
    let label = cx
        .commands
        .spawn((
            Text::new("State layer surface"),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(15.0)),
                ..default()
            },
            TextColor(scheme.on_primary),
            Pickable::IGNORE,
            ChildOf(surface),
        ))
        .id();

    let controls = helpers::section(cx, page, "Interaction flags");
    let row = helpers::row(cx, controls);
    let flags: [(&str, fn(&mut Md3InteractionState)); 7] = [
        ("Hovered", |state| state.hovered = !state.hovered),
        ("Focused", |state| state.focused = !state.focused),
        ("Pressed", |state| state.pressed = !state.pressed),
        ("Dragged", |state| state.dragged = !state.dragged),
        ("Selected", |state| state.selected = !state.selected),
        ("Disabled", |state| state.disabled = !state.disabled),
        ("Error", |state| state.error = !state.error),
    ];
    let mut flag_buttons = Vec::new();
    for (name, toggle) in flags {
        let button = helpers::action_button(cx, row, name);
        flag_buttons.push(button);
        // Capture the button's label entity so observers can show state.
        cx.commands.queue(move |world: &mut World| {
            if let Some(label) = find_descendant_text(world, button, name) {
                world
                    .entity_mut(button)
                    .insert(FlagButtonLabel { label, name });
            }
        });
        cx.commands.entity(button).observe(
            move |_: On<Activate>,
                  mut demos: Query<&mut StateLayerDemo>,
                  theme: Res<Md3Theme>,
                  button_labels: Query<&FlagButtonLabel>,
                  mut backgrounds: Query<&mut BackgroundColor>,
                  mut text_colors: Query<&mut TextColor>,
                  mut fades: Query<&mut Md3StateLayerFade>,
                  mut texts: Query<&mut Text>| {
                let Ok(mut demo) = demos.single_mut() else {
                    return;
                };
                toggle(&mut demo.state);
                let state = demo.state;
                let on = flag_is_on(&state, name);
                let _ = refresh_state_layer(
                    &theme,
                    state,
                    demo.surface,
                    demo.overlay,
                    demo.label,
                    demo.readout,
                    &mut backgrounds,
                    &mut text_colors,
                    &mut fades,
                    &mut texts,
                );
                if let Ok(flag_label) = button_labels.get(button) {
                    helpers::update_status(
                        &mut texts,
                        flag_label.label,
                        format!("{name}: {}", if on { "on" } else { "off" }),
                    );
                }
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("{name}: {}", if on { "on" } else { "off" }),
                );
            },
        );
    }
    let reset = helpers::action_button(cx, row, "Reset");
    cx.commands.entity(reset).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut StateLayerDemo>,
              theme: Res<Md3Theme>,
              button_labels: Query<&FlagButtonLabel>,
              mut backgrounds: Query<&mut BackgroundColor>,
              mut text_colors: Query<&mut TextColor>,
              mut fades: Query<&mut Md3StateLayerFade>,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.state = Md3InteractionState::new();
            let flag_buttons = demo.flag_buttons.clone();
            for flag_button in flag_buttons {
                if let Ok(flag_label) = button_labels.get(flag_button) {
                    helpers::update_status(&mut texts, flag_label.label, flag_label.name);
                }
            }
            let state = demo.state;
            let _ = refresh_state_layer(
                &theme,
                state,
                demo.surface,
                demo.overlay,
                demo.label,
                demo.readout,
                &mut backgrounds,
                &mut text_colors,
                &mut fades,
                &mut texts,
            );
            helpers::update_status(&mut texts, status, "All interaction flags cleared");
        },
    );
    let reduced = helpers::action_button(cx, row, "Toggle reduced motion");
    cx.commands.entity(reduced).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              demos: Query<&StateLayerDemo>,
              mut backgrounds: Query<&mut BackgroundColor>,
              mut text_colors: Query<&mut TextColor>,
              mut fades: Query<&mut Md3StateLayerFade>,
              mut texts: Query<&mut Text>| {
            let next = !theme.reduced_motion;
            theme.set_reduced_motion(next);
            if let Ok(demo) = demos.single() {
                let state = demo.state;
                let _ = refresh_state_layer(
                    &theme,
                    state,
                    demo.surface,
                    demo.overlay,
                    demo.label,
                    demo.readout,
                    &mut backgrounds,
                    &mut text_colors,
                    &mut fades,
                    &mut texts,
                );
            }
            helpers::update_status(
                &mut texts,
                status,
                format!("Reduced motion: {next} (fades scale to 5%)"),
            );
        },
    );

    let tokens = helpers::section(cx, page, "State-layer tokens");
    let token_row = helpers::row(cx, tokens);
    for (name, value) in [
        ("Hover", StateLayerTokens::HOVER),
        ("Focus", StateLayerTokens::FOCUS),
        ("Pressed", StateLayerTokens::PRESSED),
        ("Dragged", StateLayerTokens::DRAGGED),
        ("Disabled content", StateLayerTokens::DISABLED_CONTENT),
        ("Disabled container", StateLayerTokens::DISABLED_CONTAINER),
    ] {
        let cell = cx
            .commands
            .spawn((
                Node {
                    width: Val::Px(118.0),
                    max_width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    ..default()
                },
                ChildOf(token_row),
            ))
            .id();
        helpers::spawn_text(
            cx,
            cell,
            format!("{name}: {value:.2}"),
            12.0,
            scheme.on_surface,
        );
    }
    helpers::caption(
        cx,
        tokens,
        "Priority: disabled → dragged → pressed → hovered → focused → enabled. Hover and focus fade in 50 ms; press fades in 200 ms.",
    );
    cx.commands.queue(|world: &mut World| {
        world
            .resource_mut::<Schedules>()
            .add_systems(Update, advance_state_layer_fade_system);
    });
    cx.commands.entity(page).insert(StateLayerDemo {
        state: Md3InteractionState::new(),
        surface,
        overlay,
        label,
        readout,
        flag_buttons,
    });
}

/// Marks the entity whose ripple state feeds the readout.
#[derive(Component)]
struct RippleSurface;

/// Marks the text entity that displays the current ripple state.
#[derive(Component)]
struct RippleReadout;

/// Writes the ripple phase, alphas, radius progress, and splash factory to the readout.
fn update_ripple_readout_system(
    surfaces: Query<(&Md3RippleState, Option<&Md3SplashFactory>), With<RippleSurface>>,
    mut labels: Query<&mut Text, With<RippleReadout>>,
) {
    let Ok((ripple, factory)) = surfaces.single() else {
        return;
    };
    let factory = factory.copied().unwrap_or_default();
    let text = format!(
        "phase {:?} · ripple alpha {:.2} · radius progress {:.2} · state layer {:.2} · factory {:?}",
        ripple.phase,
        ripple.ripple_alpha(),
        ripple.radius_progress_for(factory),
        ripple.state_alpha,
        factory
    );
    for mut label in &mut labels {
        label.0 = text.clone();
    }
}

/// MD3-F10: Ripple, Splash & Highlights.
pub(super) fn spawn_ripple_highlights(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Ripple, Splash & Highlights",
        "Press, hold, release, or drag out of a real ripple surface; switch splash factories, corners, and stacked highlights.",
    );
    let status = helpers::status(
        cx,
        page,
        "Press and hold the surface, release normally, or drag the pointer out before releasing.",
    );
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();

    let preview = helpers::section(cx, page, "Ripple surface");
    let surface = cx
        .commands
        .spawn((
            UiWidgetButton,
            PickingInteraction::default(),
            TabIndex(0),
            Md3FocusRing::new(),
            Md3A11yMeta::new(Md3A11yRole::Button).with_label("Ripple surface"),
            Md3InteractionState::new(),
            {
                let mut ripple = Md3RippleState::new(SemanticToken::Primary)
                    .with_state_layer(SemanticToken::OnPrimary)
                    .with_corner_radii_array([16.0; 4]);
                ripple.base_alpha = 0.0;
                ripple
            },
            Md3SplashFactory::InkRipple,
        ))
        .id();
    cx.commands.entity(surface).insert((
        Md3StateLayerFade::default(),
        Md3StackedHighlights::default(),
        Md3MaxSplashes::new(3),
        {
            let mut morph = Md3ShapeMorphState::resting(MorphShapeId::Square);
            morph.from_radii_px = [16.0; 4];
            morph.to_radii_px = [16.0; 4];
            morph
        },
        Node {
            width: Val::Px(280.0),
            max_width: Val::Percent(100.0),
            height: Val::Px(108.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(Val::Px(16.0)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(scheme.primary),
        RippleSurface,
        ChildOf(preview),
    ));
    cx.commands.spawn((
        Text::new("Press, hold, or drag out"),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(15.0)),
            ..default()
        },
        TextColor(scheme.on_primary),
        Pickable::IGNORE,
        ChildOf(surface),
    ));
    let readout = helpers::spawn_text(
        cx,
        preview,
        "phase Idle · ripple alpha 0.00 · state layer 0.00 · factory InkRipple",
        12.0,
        scheme.on_surface_variant,
    );
    cx.commands.entity(readout).insert(RippleReadout);
    cx.commands.queue(|world: &mut World| {
        world
            .resource_mut::<Schedules>()
            .add_systems(Update, update_ripple_readout_system);
    });

    let controls = helpers::section(cx, page, "Splash controls");
    let row = helpers::row(cx, controls);
    let factory = helpers::action_button(cx, row, "Cycle splash factory");
    cx.commands.entity(factory).observe(
        move |_: On<Activate>,
              mut factories: Query<&mut Md3SplashFactory>,
              mut texts: Query<&mut Text, Without<RippleReadout>>| {
            let Ok(mut current) = factories.get_mut(surface) else {
                return;
            };
            let next = match *current {
                Md3SplashFactory::InkRipple => Md3SplashFactory::InkSparkle,
                Md3SplashFactory::InkSparkle => Md3SplashFactory::NoSplash,
                _ => Md3SplashFactory::InkRipple,
            };
            *current = next;
            helpers::update_status(&mut texts, status, format!("Splash factory: {next:?}"));
        },
    );
    let corners = helpers::action_button(cx, row, "Toggle pill corners");
    cx.commands.entity(corners).observe(
        move |_: On<Activate>,
              mut morphs: Query<&mut Md3ShapeMorphState>,
              mut texts: Query<&mut Text, Without<RippleReadout>>| {
            let Ok(mut morph) = morphs.get_mut(surface) else {
                return;
            };
            let current = morph.eased_radii();
            let target = if current[0] > 24.0 {
                [16.0; 4]
            } else {
                [54.0; 4]
            };
            morph.retarget_radii(current, target);
            helpers::update_status(
                &mut texts,
                status,
                format!("Corner radius target: {:.0} dp", target[0]),
            );
        },
    );
    let stacked = helpers::action_button(cx, row, "Toggle stacked highlights");
    cx.commands.entity(stacked).observe(
        move |_: On<Activate>,
              mut commands: Commands,
              existing: Query<&Md3StackedHighlights>,
              mut texts: Query<&mut Text, Without<RippleReadout>>| {
            if existing.get(surface).is_ok() {
                commands.entity(surface).remove::<Md3StackedHighlights>();
                helpers::update_status(&mut texts, status, "Stacked highlights removed");
            } else {
                commands
                    .entity(surface)
                    .insert(Md3StackedHighlights::default());
                helpers::update_status(&mut texts, status, "Stacked highlights enabled");
            }
        },
    );
    let keyboard = helpers::action_button(cx, row, "Simulate keyboard activation");
    cx.commands.entity(keyboard).observe(
        move |_: On<Activate>,
              mut ripples: Query<&mut Md3RippleState>,
              mut texts: Query<&mut Text, Without<RippleReadout>>| {
            if let Ok(mut ripple) = ripples.get_mut(surface) {
                ripple.start_confirmed(Vec2::new(0.5, 0.5));
                helpers::update_status(
                    &mut texts,
                    status,
                    "start_confirmed: keyboard splash grows and fades",
                );
            }
        },
    );
    let cancel = helpers::action_button(cx, row, "Simulate cancelled press");
    cx.commands.entity(cancel).observe(
        move |_: On<Activate>,
              mut ripples: Query<&mut Md3RippleState>,
              mut texts: Query<&mut Text, Without<RippleReadout>>| {
            if let Ok(mut ripple) = ripples.get_mut(surface) {
                ripple.press(Vec2::new(0.3, 0.5));
                ripple.cancel();
                helpers::update_status(
                    &mut texts,
                    status,
                    format!(
                        "Cancelled press fades out over {:.0} ms",
                        RIPPLE_FADE_OUT_CANCEL_SECS * 1000.0
                    ),
                );
            }
        },
    );

    let tokens = helpers::section(cx, page, "Effect tokens");
    let token_row = helpers::row(cx, tokens);
    for (name, detail) in [
        (
            "InkRipple",
            "75 ms fade-in · 1 s crawl · 225 ms confirm radius · 375 ms fade",
        ),
        (
            "InkSparkle",
            "single 617 ms timeline · ignores confirm / cancel",
        ),
        ("NoSplash", "no splash painted · state layer still fades"),
        ("Md3MaxSplashes", "caps overlapping splash children at 3"),
        (
            "Md3StackedHighlights",
            "independent hover / focus / pressed fade channels",
        ),
    ] {
        let cell = cx
            .commands
            .spawn((
                Node {
                    width: Val::Px(260.0),
                    max_width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    padding: UiRect::all(Val::Px(8.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(scheme.surface_container),
                ChildOf(token_row),
            ))
            .id();
        helpers::spawn_text(cx, cell, name, 12.0, scheme.on_surface);
        helpers::caption(cx, cell, detail);
    }
}
