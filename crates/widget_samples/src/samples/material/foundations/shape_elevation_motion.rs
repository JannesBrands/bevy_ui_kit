//! Shape, elevation, and motion token samples (MD3-F06, F07, F08).

use bevy::color::Alpha;
use bevy::ecs::observer::On;
use bevy::ecs::schedule::Schedules;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::core::events::{Activate, Md3SliderChanged};
use bevy_ui_material::foundations::elevation::{apply_surface_tint, surface_tint_opacity_at_dp};
use bevy_ui_material::{
    DurationToken, EasingToken, ElevationLevel, Md3ShapeMorphState, Md3Slider, Md3Theme,
    MorphShapeId, MotionTokens, SemanticToken, ShapeSpec, ShapeToken, SpringPreset,
    ThemeBackgroundColor, ThemeElevation, ThemeMode, ThemeShadowColor, ThemeShape, ThemeTextColor,
};

use super::helpers;
use crate::runtime::SampleContext;

/// Marks the shape-morph preview whose `Md3ShapeMorphState` drives the readout.
#[derive(Component)]
struct MorphPreview;

/// Marks the text entity that displays the current shape-morph state.
#[derive(Component)]
struct MorphReadout;

/// Rewrites the morph readout text from the preview's `Md3ShapeMorphState` each frame.
fn update_morph_readout_system(
    morphs: Query<&Md3ShapeMorphState, With<MorphPreview>>,
    mut labels: Query<&mut Text, With<MorphReadout>>,
) {
    let Ok(morph) = morphs.single() else {
        return;
    };
    let radii = morph.eased_radii();
    let text = format!(
        "progress {:.2} · {:?} → {:?} · rotation {:.0}° · wave {:.2} phase {:.2} · radii [{:.1}, {:.1}, {:.1}, {:.1}]",
        morph.progress,
        morph.from_shape,
        morph.to_shape,
        morph.rotation_rad.to_degrees(),
        morph.wave_amplitude,
        morph.wave_phase,
        radii[0],
        radii[1],
        radii[2],
        radii[3],
    );
    for mut label in &mut labels {
        label.0 = text.clone();
    }
}

/// MD3-F06: Shape Scale & Shape Morph.
pub(super) fn spawn_shape_scale(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Shape Scale & Shape Morph",
        "Review all ten corner-radius tokens and asymmetric ShapeSpecs, then retarget an expressive Md3ShapeMorphState.",
    );
    let status = helpers::status(
        cx,
        page,
        "Pick morph targets, retarget radii, rotate the shape, or toggle the wave track.",
    );

    let tokens = helpers::section(cx, page, "Corner-radius scale (ShapeToken)");
    let token_row = helpers::row(cx, tokens);
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();
    for token in ShapeToken::ALL {
        let radius = token.radius_dp();
        let px = if radius.is_finite() {
            radius.min(32.0)
        } else {
            32.0
        };
        let cell = cx
            .commands
            .spawn((
                Node {
                    width: Val::Px(148.0),
                    max_width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(4.0),
                    flex_shrink: 0.0,
                    ..default()
                },
                ChildOf(token_row),
            ))
            .id();
        let shape = ShapeSpec::symmetrical(radius);
        cx.commands.spawn((
            Node {
                width: Val::Px(76.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(54.0),
                border_radius: BorderRadius::px(px, px, px, px),
                ..default()
            },
            BackgroundColor(scheme.primary_container),
            ThemeShape::new(shape),
            ChildOf(cell),
        ));
        helpers::caption(
            cx,
            cell,
            format!(
                "{:?}\n{}",
                token,
                if radius.is_finite() {
                    format!("{radius:.0} dp")
                } else {
                    "half edge".to_owned()
                }
            ),
        );
    }

    let specs = helpers::section(cx, page, "Asymmetric ShapeSpec helpers");
    let spec_row = helpers::row(cx, specs);
    let asymmetric = ShapeSpec::corners([4.0, 8.0, 12.0, 16.0]);
    for (name, spec) in [
        ("corners [4, 8, 12, 16]", asymmetric),
        ("inset 4 dp", asymmetric.inset(4.0)),
        ("scale 1.5×", asymmetric.scale(1.5)),
        ("clamped to 20 dp", asymmetric.clamped_to(20.0)),
    ] {
        let cell = cx
            .commands
            .spawn((
                Node {
                    width: Val::Px(132.0),
                    max_width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(4.0),
                    ..default()
                },
                ChildOf(spec_row),
            ))
            .id();
        let radii = spec.clamped_to(60.0).radii();
        cx.commands.spawn((
            Node {
                width: Val::Px(120.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(62.0),
                border_radius: BorderRadius::px(radii[0], radii[1], radii[2], radii[3]),
                ..default()
            },
            BackgroundColor(scheme.tertiary_container),
            ThemeShape::new(spec),
            ChildOf(cell),
        ));
        helpers::caption(cx, cell, name);
    }

    let morph_section = helpers::section(cx, page, "Expressive shape morph");
    let morph_row = helpers::row(cx, morph_section);
    let preview = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(140.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(140.0),
                border_radius: BorderRadius::all(Val::Px(16.0)),
                ..default()
            },
            BackgroundColor(scheme.primary),
            Md3ShapeMorphState::new(MorphShapeId::Circle, MorphShapeId::Cookie9Sided)
                .with_rotation(0.0)
                .with_wave(0.0, 0.0),
            MorphPreview,
            ChildOf(morph_row),
        ))
        .id();
    let readout = helpers::spawn_text(
        cx,
        morph_row,
        "Morphing Circle → Cookie9Sided…",
        12.0,
        scheme.on_surface_variant,
    );
    cx.commands.entity(readout).insert(MorphReadout);
    cx.commands.queue(|world: &mut World| {
        world
            .resource_mut::<Schedules>()
            .add_systems(Update, update_morph_readout_system);
    });

    let controls = helpers::row(cx, morph_section);
    let next = helpers::action_button(cx, controls, "Morph to next shape");
    cx.commands.entity(next).observe(
        move |_: On<Activate>,
              mut morphs: Query<&mut Md3ShapeMorphState, With<MorphPreview>>,
              mut texts: Query<&mut Text, Without<MorphReadout>>| {
            if let Ok(mut morph) = morphs.single_mut() {
                let index = MorphShapeId::ALL
                    .iter()
                    .position(|shape| *shape == morph.to_shape)
                    .map_or(0, |index| (index + 1) % MorphShapeId::ALL.len());
                let target = MorphShapeId::ALL[index];
                morph.retarget(target);
                helpers::update_status(&mut texts, status, format!("Morphing toward {target:?}"));
            }
        },
    );
    let radii = helpers::action_button(cx, controls, "Retarget radii");
    cx.commands.entity(radii).observe(
        move |_: On<Activate>,
              mut morphs: Query<&mut Md3ShapeMorphState, With<MorphPreview>>,
              mut texts: Query<&mut Text, Without<MorphReadout>>| {
            if let Ok(mut morph) = morphs.single_mut() {
                let current = morph.eased_radii();
                let target = if current[0] > 20.0 {
                    [4.0, 4.0, 4.0, 4.0]
                } else {
                    [28.0, 28.0, 28.0, 28.0]
                };
                morph.retarget_radii(current, target);
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Radius morph target: {:.0} dp", target[0]),
                );
            }
        },
    );
    let rotate = helpers::action_button(cx, controls, "Rotate +45°");
    cx.commands.entity(rotate).observe(
        move |_: On<Activate>,
              mut morphs: Query<&mut Md3ShapeMorphState, With<MorphPreview>>,
              mut texts: Query<&mut Text, Without<MorphReadout>>| {
            if let Ok(mut morph) = morphs.single_mut() {
                morph.rotation_rad =
                    (morph.rotation_rad + std::f32::consts::FRAC_PI_4) % std::f32::consts::TAU;
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Rotation: {:.0}°", morph.rotation_rad.to_degrees()),
                );
            }
        },
    );
    let wave = helpers::action_button(cx, controls, "Toggle wave");
    cx.commands.entity(wave).observe(
        move |_: On<Activate>,
              mut morphs: Query<&mut Md3ShapeMorphState, With<MorphPreview>>,
              mut texts: Query<&mut Text, Without<MorphReadout>>| {
            if let Ok(mut morph) = morphs.single_mut() {
                if morph.wave_amplitude > 0.0 {
                    morph.wave_amplitude = 0.0;
                    helpers::update_status(&mut texts, status, "Wave track: off");
                } else {
                    morph.wave_amplitude = 0.12;
                    morph.wave_phase = 0.5;
                    helpers::update_status(&mut texts, status, "Wave track: on (0.12)");
                }
            }
        },
    );
    let _ = preview;
    helpers::caption(
        cx,
        morph_section,
        "The SDF shader aliases the 35 expressive shapes onto 13 families; corner-radius morphs animate over 200 ms.",
    );
}

/// Marks elevation cards so the shadow-colour toggle can update all of them at once.
#[derive(Component)]
struct ElevationCard;

/// Shared state for the continuous elevation demo: current height, shadow mode,
/// and the entities it updates.
#[derive(Component)]
struct ElevationDemo {
    dp: f32,
    transparent_shadows: bool,
    dp_preview: Entity,
    tint_swatch: Entity,
    readout: Entity,
}

/// Builds the one-line readout for a height: nearest level, tint opacity, and tinted surface.
fn elevation_summary(theme: &Md3Theme, dp: f32) -> String {
    let scheme = theme.color_scheme();
    let tinted = apply_surface_tint(scheme.surface, Some(scheme.primary), dp);
    format!(
        "elevation {dp:.1} dp · nearest {:?} · tint opacity {:.3} · tinted surface {}",
        ElevationLevel::nearest(dp),
        surface_tint_opacity_at_dp(dp),
        helpers::hex(tinted)
    )
}

/// MD3-F07: Elevation & Shadows.
pub(super) fn spawn_elevation_shadows(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Elevation & Shadows",
        "Compare all six ElevationLevel rungs with a continuous elevation slider, live surface tint, and theme-bound shadows.",
    );
    let status = helpers::status(
        cx,
        page,
        "Drag the continuous elevation slider or toggle appearance and transparent shadows.",
    );
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();

    let levels = helpers::section(cx, page, "Discrete elevation levels");
    let level_row = helpers::row(cx, levels);
    for level in ElevationLevel::ALL {
        let cell = cx
            .commands
            .spawn((
                Node {
                    width: Val::Px(118.0),
                    max_width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(6.0),
                    padding: UiRect::all(Val::Px(8.0)),
                    ..default()
                },
                ChildOf(level_row),
            ))
            .id();
        let card = cx
            .commands
            .spawn((
                Node {
                    width: Val::Px(100.0),
                    max_width: Val::Percent(100.0),
                    height: Val::Px(66.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(scheme.surface_container_low),
                ThemeBackgroundColor::new(SemanticToken::SurfaceContainerLow),
                ThemeElevation::new(level),
                ThemeShadowColor::new(scheme.color(SemanticToken::Shadow)),
                ElevationCard,
                ChildOf(cell),
            ))
            .id();
        helpers::bound_text(
            cx,
            card,
            format!("{:?}", level),
            11.0,
            SemanticToken::OnSurface,
        );
        helpers::caption(
            cx,
            cell,
            format!(
                "{:.0} dp · tint {:.2}",
                level.dp(),
                level.surface_tint_opacity()
            ),
        );
    }

    let continuous = helpers::section(cx, page, "Continuous elevation & surface tint");
    let slider = Md3Slider::new()
        .bounds(0.0, 12.0)
        .value(4.0)
        .steps(Some(12))
        .value_label()
        .label("Continuous elevation")
        .spawn(cx.commands, continuous, theme);
    let preview_row = helpers::row(cx, continuous);
    let dp_preview = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(150.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(84.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(14.0)),
                ..default()
            },
            BackgroundColor(scheme.surface_container_low),
            ThemeBackgroundColor::new(SemanticToken::SurfaceContainerLow),
            ThemeElevation::at_dp(4.0),
            ThemeShadowColor::new(scheme.color(SemanticToken::Shadow)),
            ElevationCard,
            ChildOf(preview_row),
        ))
        .id();
    helpers::bound_text(
        cx,
        dp_preview,
        "Exact dp height",
        12.0,
        SemanticToken::OnSurface,
    );
    let tint_swatch = helpers::swatch(
        cx,
        preview_row,
        150.0,
        84.0,
        apply_surface_tint(scheme.surface, Some(scheme.primary), 4.0),
    );
    let readout = helpers::spawn_text(
        cx,
        preview_row,
        elevation_summary(theme, 4.0),
        12.0,
        scheme.on_surface_variant,
    );

    let controls = helpers::section(cx, page, "Elevation controls");
    let row = helpers::row(cx, controls);
    let appearance = helpers::action_button(cx, row, "Toggle light / dark");
    cx.commands.entity(appearance).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&ElevationDemo>,
              mut backgrounds: Query<&mut BackgroundColor>,
              mut texts: Query<&mut Text>| {
            let mode = if theme.is_dark() {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            };
            theme.set_mode(mode);
            if let Ok(demo) = demos.single() {
                let scheme = theme.color_scheme();
                let tinted = apply_surface_tint(scheme.surface, Some(scheme.primary), demo.dp);
                if let Ok(mut bg) = backgrounds.get_mut(demo.tint_swatch) {
                    bg.0 = tinted;
                }
                helpers::update_status(
                    &mut texts,
                    demo.readout,
                    elevation_summary(&theme, demo.dp),
                );
            }
            helpers::update_status(&mut texts, status, format!("Appearance: {mode:?}"));
        },
    );
    let transparent = helpers::action_button(cx, row, "Toggle transparent shadows");
    cx.commands.entity(transparent).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut ElevationDemo>,
              theme: Res<Md3Theme>,
              mut shadows: Query<&mut ThemeShadowColor, With<ElevationCard>>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut demo) = demos.single_mut() {
                demo.transparent_shadows = !demo.transparent_shadows;
                let color = if demo.transparent_shadows {
                    Color::NONE
                } else {
                    theme.color_scheme().color(SemanticToken::Shadow)
                };
                for mut shadow in &mut shadows {
                    shadow.0 = color;
                }
                helpers::update_status(
                    &mut texts,
                    status,
                    format!(
                        "Shadow colour: {}",
                        if demo.transparent_shadows {
                            "transparent (suppressed)"
                        } else {
                            "theme shadow role"
                        }
                    ),
                );
            }
        },
    );
    cx.commands.entity(page).insert(ElevationDemo {
        dp: 4.0,
        transparent_shadows: false,
        dp_preview,
        tint_swatch,
        readout,
    });
    cx.commands.entity(slider).observe(
        move |event: On<Md3SliderChanged>,
              mut demos: Query<&mut ElevationDemo>,
              mut elevations: Query<&mut ThemeElevation>,
              mut backgrounds: Query<&mut BackgroundColor>,
              theme: Res<Md3Theme>,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.dp = event.value;
            if let Ok(mut elevation) = elevations.get_mut(demo.dp_preview) {
                *elevation = ThemeElevation::at_dp(demo.dp);
            }
            let scheme = theme.color_scheme();
            if let Ok(mut bg) = backgrounds.get_mut(demo.tint_swatch) {
                bg.0 = apply_surface_tint(scheme.surface, Some(scheme.primary), demo.dp);
            }
            helpers::update_status(&mut texts, demo.readout, elevation_summary(&theme, demo.dp));
            helpers::update_status(
                &mut texts,
                status,
                format!("Continuous elevation: {:.1} dp", demo.dp),
            );
        },
    );
    helpers::caption(
        cx,
        controls,
        "ThemeElevation::new selects a rung; ThemeElevation::at_dp carries an exact continuous height.",
    );
}

/// Easing, progress, and spring selection backing the motion-token samples.
#[derive(Component)]
struct MotionDemo {
    easing: EasingToken,
    progress: f32,
    spring_index: usize,
}

/// Tags a duration readout with its token so it can be refreshed on theme changes.
#[derive(Component)]
struct DurationTokenLabel(DurationToken);

/// Tags a spring preset card with its index so the highlighted card can be recoloured.
#[derive(Component)]
struct SpringCard(usize);

/// Returns a short display name for an easing token.
fn easing_name(token: EasingToken) -> &'static str {
    match token {
        EasingToken::EmphasizedCubic => "Emphasized cubic",
        EasingToken::EmphasizedDecelerate => "Emphasized decel",
        EasingToken::EmphasizedAccelerate => "Emphasized accel",
        EasingToken::Standard => "Standard",
        EasingToken::StandardDecelerate => "Standard decel",
        EasingToken::StandardAccelerate => "Standard accel",
        EasingToken::Linear => "Linear",
        EasingToken::Legacy => "Legacy",
        EasingToken::LegacyAccelerate => "Legacy accel",
        EasingToken::LegacyDecelerate => "Legacy decel",
        _ => "Easing",
    }
}

/// Returns a short display name for a spring preset.
fn spring_name(spring: SpringPreset) -> &'static str {
    match spring {
        SpringPreset::FastSpatial => "Fast spatial",
        SpringPreset::DefaultSpatial => "Default spatial",
        SpringPreset::SlowSpatial => "Slow spatial",
        SpringPreset::FastEffects => "Fast effects",
        SpringPreset::DefaultEffects => "Default effects",
        SpringPreset::SlowEffects => "Slow effects",
        SpringPreset::StandardFastSpatial => "Standard fast spatial",
        SpringPreset::StandardDefaultSpatial => "Standard default spatial",
        SpringPreset::StandardSlowSpatial => "Standard slow spatial",
        _ => "Spring",
    }
}

/// Summarises the easing curve, progress, eased value, and spring preset.
fn motion_readout(demo: &MotionDemo) -> String {
    let geometry = demo.easing.geometry();
    let eased = demo.easing.sample(demo.progress);
    let spring = SpringPreset::ALL[demo.spring_index % SpringPreset::ALL.len()];
    format!(
        "{} · progress {:.2} → eased {:.3} · first {:?}{} · spring {} stiffness {:.0} damping {:.2}",
        easing_name(demo.easing),
        demo.progress,
        eased,
        geometry.first,
        geometry
            .second
            .map_or_else(String::new, |second| format!(" · second {second:?}")),
        spring_name(spring),
        spring.stiffness(),
        spring.damping(),
    )
}

/// Moves the marker along the easing plot to the eased position for the current progress.
fn update_motion_marker(demo: &MotionDemo, nodes: &mut Query<&mut Node, With<MotionMarker>>) {
    if let Ok(mut node) = nodes.single_mut() {
        node.left = Val::Percent((demo.easing.sample(demo.progress) * 100.0).clamp(0.0, 100.0));
    }
}

/// Marks the dot that slides along the easing plot.
#[derive(Component)]
struct MotionMarker;

/// Formats a duration token's raw and effective milliseconds, noting reduced motion.
fn duration_label(theme: &Md3Theme, token: DurationToken) -> String {
    let raw_ms = token.millis();
    let effective_ms = MotionTokens::effective_secs(token, theme.reduced_motion) * 1000.0;
    format!(
        "{:?}: {} ms → {:.1} ms{}",
        token,
        raw_ms,
        effective_ms,
        if theme.reduced_motion {
            " (reduced)"
        } else {
            ""
        }
    )
}

/// Rewrites every duration label after the reduced-motion setting changes.
fn refresh_duration_labels(theme: &Md3Theme, labels: &mut Query<(&DurationTokenLabel, &mut Text)>) {
    for (label, mut text) in labels.iter_mut() {
        text.0 = duration_label(theme, label.0);
    }
}

/// MD3-F08: Motion Tokens.
pub(super) fn spawn_motion_tokens(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Motion Tokens",
        "Scrub all easing curves, compare duration tokens side by side, inspect spring presets, and toggle Reduced Motion.",
    );
    let status = helpers::status(
        cx,
        page,
        "Select an easing curve and scrub progress; toggle Reduced Motion to scale every duration to 5%.",
    );
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();

    let easing_section = helpers::section(cx, page, "Easing curves");
    let easing_row = helpers::row(cx, easing_section);
    let readout = helpers::spawn_text(
        cx,
        easing_section,
        motion_readout(&MotionDemo {
            easing: EasingToken::Standard,
            progress: 0.35,
            spring_index: 0,
        }),
        12.0,
        scheme.on_surface_variant,
    );
    cx.commands.entity(page).insert(MotionDemo {
        easing: EasingToken::Standard,
        progress: 0.35,
        spring_index: 0,
    });
    for easing in EasingToken::ALL {
        let button = helpers::action_button(cx, easing_row, easing_name(easing));
        cx.commands.entity(button).observe(
            move |_: On<Activate>,
                  mut demos: Query<&mut MotionDemo>,
                  mut nodes: Query<&mut Node, With<MotionMarker>>,
                  mut texts: Query<&mut Text>| {
                if let Ok(mut demo) = demos.single_mut() {
                    demo.easing = easing;
                    let summary = motion_readout(&demo);
                    update_motion_marker(&demo, &mut nodes);
                    helpers::update_status(&mut texts, readout, summary);
                    helpers::update_status(
                        &mut texts,
                        status,
                        format!("Easing curve: {}", easing_name(easing)),
                    );
                }
            },
        );
    }

    let plot = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(320.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(18.0),
                border_radius: BorderRadius::all(Val::Px(9.0)),
                ..default()
            },
            BackgroundColor(scheme.surface_container_highest),
            ChildOf(easing_section),
        ))
        .id();
    cx.commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: Val::Px(14.0),
            max_width: Val::Percent(100.0),
            height: Val::Px(14.0),
            top: Val::Px(2.0),
            left: Val::Percent(EasingToken::Standard.sample(0.35) * 100.0),
            border_radius: BorderRadius::all(Val::Px(7.0)),
            ..default()
        },
        BackgroundColor(scheme.primary),
        MotionMarker,
        ChildOf(plot),
    ));
    let scrub = Md3Slider::new()
        .bounds(0.0, 1.0)
        .value(0.35)
        .steps(Some(20))
        .value_label()
        .label("Progress t")
        .spawn(cx.commands, easing_section, theme);
    cx.commands.entity(scrub).observe(
        move |event: On<Md3SliderChanged>,
              mut demos: Query<&mut MotionDemo>,
              mut nodes: Query<&mut Node, With<MotionMarker>>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut demo) = demos.single_mut() {
                demo.progress = event.value;
                let summary = motion_readout(&demo);
                update_motion_marker(&demo, &mut nodes);
                helpers::update_status(&mut texts, readout, summary);
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Progress t: {:.2}", demo.progress),
                );
            }
        },
    );

    let duration_section = helpers::section(cx, page, "Duration tokens (16 steps)");
    let duration_row = helpers::row(cx, duration_section);
    for token in DurationToken::ALL {
        let cell = cx
            .commands
            .spawn((
                Node {
                    width: Val::Px(180.0),
                    max_width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    flex_shrink: 0.0,
                    ..default()
                },
                ChildOf(duration_row),
            ))
            .id();
        let label = helpers::spawn_text(
            cx,
            cell,
            duration_label(theme, token),
            10.0,
            scheme.on_surface,
        );
        cx.commands.entity(label).insert(DurationTokenLabel(token));
    }
    let motion_row = helpers::row(cx, duration_section);
    let motion = helpers::action_button(cx, motion_row, "Toggle reduced motion");
    cx.commands.entity(motion).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut texts: Query<&mut Text, Without<DurationTokenLabel>>,
              mut labels: Query<(&DurationTokenLabel, &mut Text)>| {
            let next = !theme.reduced_motion;
            theme.set_reduced_motion(next);
            refresh_duration_labels(&theme, &mut labels);
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Reduced motion: {next} (REDUCED_MOTION_SCALE = {:.2})",
                    bevy_ui_material::REDUCED_MOTION_SCALE
                ),
            );
        },
    );

    let spring_section = helpers::section(cx, page, "Spring presets");
    let spring_row = helpers::row(cx, spring_section);
    for (index, spring) in SpringPreset::ALL.iter().enumerate() {
        let spring = *spring;
        let item = cx
            .commands
            .spawn((
                Node {
                    width: Val::Px(180.0),
                    max_width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    padding: UiRect::all(Val::Px(8.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                // The initially highlighted spring (index 0, matching
                // MotionDemo::spring_index) starts visually selected.
                BackgroundColor(if index == 0 {
                    scheme.primary_container
                } else {
                    scheme.surface_container
                }),
                SpringCard(index),
                ChildOf(spring_row),
            ))
            .id();
        helpers::spawn_text(cx, item, spring_name(spring), 12.0, scheme.on_surface);
        helpers::caption(
            cx,
            item,
            format!(
                "k {:.0} · ζ {:.2} · {} · {}",
                spring.stiffness(),
                spring.damping(),
                if spring.is_spatial() {
                    "spatial"
                } else {
                    "effects"
                },
                if spring.is_standard() {
                    "standard"
                } else {
                    "expressive"
                }
            ),
        );
    }
    let cycle_spring = helpers::action_button(cx, spring_section, "Cycle highlighted spring");
    cx.commands.entity(cycle_spring).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut MotionDemo>,
              theme: Res<Md3Theme>,
              mut cards: Query<(&SpringCard, &mut BackgroundColor)>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut demo) = demos.single_mut() {
                demo.spring_index = (demo.spring_index + 1) % SpringPreset::ALL.len();
                let scheme = theme.color_scheme();
                for (card, mut bg) in &mut cards {
                    bg.0 = if card.0 == demo.spring_index {
                        scheme.primary_container
                    } else {
                        scheme.surface_container
                    };
                }
                let summary = motion_readout(&demo);
                let spring = SpringPreset::ALL[demo.spring_index];
                helpers::update_status(&mut texts, readout, summary);
                helpers::update_status(
                    &mut texts,
                    status,
                    format!(
                        "Spring: {} (k {:.0}, ζ {:.2})",
                        spring_name(spring),
                        spring.stiffness(),
                        spring.damping()
                    ),
                );
            }
        },
    );
}
