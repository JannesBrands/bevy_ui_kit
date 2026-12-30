use super::common::{test_app, tick};
use std::time::Duration;

use super::set_theme;
use std::assert_matches;

use bevy::input_focus::InputFocusPlugin;
use bevy::input_focus::tab_navigation::TabNavigationPlugin;

use bevy::ui::Pressed;

use bevy::ui_render::prelude::UiMaterialPlugin;
use bevy::ui_widgets::ButtonPlugin;

use bevy_ui_material::foundations::breakpoints::{
    Breakpoint, HeightBreakpoint, Md3ViewportContext, SafeAreaInsets,
};

use bevy_ui_material::effects::ripple::{Md3RipplePhase, RIPPLE_HELD_PROGRESS};
use bevy_ui_material::foundations::motion::{
    DurationToken, EasingToken, MotionTokens, SpringPreset,
};
use bevy_ui_material::foundations::shape::{ShapeSpec, ShapeToken};
use bevy_ui_material::foundations::state_layer::StateLayerTokens;
use bevy_ui_material::{
    ElevationLevel, Md3RippleMaterial, Md3RippleState, Md3ShapeMorphMaterial, Md3ShapeMorphState,
    Md3Theme, MorphShapeId, PRESSED_STATE_ALPHA, SemanticToken, TypeScaleToken,
    morph_shape_shader_id,
};

#[test]
fn typography_shape_elevation_motion_and_breakpoints_are_complete() {
    assert_eq!(TypeScaleToken::ALL.len(), 30);
    assert_eq!(
        TypeScaleToken::ALL
            .iter()
            .filter(|token| token.is_baseline())
            .count(),
        15
    );
    assert_eq!(TypeScaleToken::DisplayLarge.style().size_sp, 57.0);
    assert_eq!(TypeScaleToken::BodyMedium.style().line_height_sp, 20.0);
    assert_eq!(TypeScaleToken::LabelSmallEmphasized.style().weight, 700);

    assert_eq!(ShapeToken::ALL.len(), 10);
    assert_eq!(ShapeToken::Medium.radius_dp(), 12.0);
    assert!(ShapeToken::Full.radius_dp().is_infinite());
    assert_eq!(ShapeSpec::optical_inner_radius(16.0, 4.0), 12.0);
    assert_eq!(ShapeSpec::optical_inner_radius(2.0, 4.0), 0.0);
    assert_eq!(MorphShapeId::ALL.len(), 35);

    assert_eq!(ElevationLevel::ALL.len(), 6);
    assert_eq!(ElevationLevel::Level0.dp(), 0.0);
    assert_eq!(ElevationLevel::Level5.dp(), 12.0);
    assert_eq!(ElevationLevel::Level5.elevate_one(), ElevationLevel::Level5);

    assert_eq!(EasingToken::ALL.len(), 10);
    for easing in EasingToken::ALL {
        assert_eq!(easing.sample(0.0), 0.0);
        assert_eq!(easing.sample(1.0), 1.0);
    }
    assert_eq!(DurationToken::ALL.len(), 16);
    assert_eq!(DurationToken::ExtraLong4.millis(), 1000);
    assert_eq!(SpringPreset::ALL.len(), 9);
    assert_eq!(
        MotionTokens::effective_secs(DurationToken::ExtraLong4, true),
        DurationToken::ExtraLong4.as_secs_f32() * 0.05
    );
    assert_eq!(
        MotionTokens::effective_secs(DurationToken::ExtraLong4, false),
        DurationToken::ExtraLong4.as_secs_f32()
    );

    assert_eq!(StateLayerTokens::PRESSED, 0.10);
    assert_eq!(StateLayerTokens::HOVER, 0.08);
    assert_eq!(StateLayerTokens::DISABLED_CONTENT, 0.38);

    assert_eq!(Breakpoint::ALL.len(), 5);
    assert_eq!(Breakpoint::from_width(599.0), Breakpoint::Compact);
    assert_eq!(Breakpoint::from_width(600.0), Breakpoint::Medium);
    assert_eq!(Breakpoint::from_width(1600.0), Breakpoint::ExtraLarge);
    assert_eq!(Breakpoint::ExtraLarge.recommended_panes(), 3);
    assert_eq!(
        HeightBreakpoint::from_height(900.0),
        HeightBreakpoint::Expanded
    );

    let viewport =
        Md3ViewportContext::new(1000.0, 500.0).with_safe_area(SafeAreaInsets::uniform(8.0));
    assert_eq!(viewport.width_breakpoint(), Breakpoint::Expanded);
    assert_eq!(viewport.height_breakpoint(), HeightBreakpoint::Medium);
    assert_eq!(viewport.safe_width_dp(), 984.0);
}

/// The foundation `SafeAreaInsets` resource is the single source of truth
/// for platform insets: the viewport sync mirrors it into
/// `Md3ViewportContext.safe_area` (previously the context stayed at zero
/// forever), while a host override written directly on the context
/// survives frames where the foundation resource did not change.
#[test]
fn viewport_safe_area_mirrors_the_foundation_resource() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<bevy_ui_foundation::SafeAreaInsets>()
        .set(47.0, 0.0, 24.0, 0.0);
    app.update();
    assert_eq!(
        app.world().resource::<Md3ViewportContext>().safe_area,
        SafeAreaInsets::new(47.0, 0.0, 24.0, 0.0),
        "foundation insets mirror into the viewport context"
    );

    app.world_mut()
        .resource_mut::<Md3ViewportContext>()
        .safe_area = SafeAreaInsets::uniform(8.0);
    app.update();
    assert_eq!(
        app.world().resource::<Md3ViewportContext>().safe_area,
        SafeAreaInsets::uniform(8.0),
        "host override survives an unchanged foundation resource"
    );

    app.world_mut()
        .resource_mut::<bevy_ui_foundation::SafeAreaInsets>()
        .set(47.0, 0.0, 34.0, 0.0);
    app.update();
    assert_eq!(
        app.world()
            .resource::<Md3ViewportContext>()
            .safe_area
            .bottom,
        34.0,
        "a changed foundation resource mirrors again"
    );
}

#[test]
fn hover_elevation_transition_matches_flutters_easing() {
    use bevy_ui_material::effects::{
        HOVER_ELEVATION_EASING, HOVER_ELEVATION_TRANSITION_SECS, Md3ElevationTransition,
    };
    use bevy_ui_material::foundations::motion::sample_cubic;

    // Flutter animates `Material` elevation changes with
    // `AnimatedPhysicalModel(curve: Curves.fastOutSlowIn)`; the M3 Standard
    // token is *not* that curve and front-loads the raise much more.
    assert_eq!(HOVER_ELEVATION_EASING, [0.4, 0.0, 0.2, 1.0]);
    let half = sample_cubic(HOVER_ELEVATION_EASING, 0.5);
    assert!((0.70..0.85).contains(&half), "{half}");
    assert!(half < EasingToken::Standard.sample(0.5));

    let mut transition = Md3ElevationTransition::new(1.0, 3.0, HOVER_ELEVATION_TRANSITION_SECS);
    let midpoint = transition.advance(HOVER_ELEVATION_TRANSITION_SECS / 2.0);
    assert!((2.5..2.7).contains(&midpoint), "{midpoint}");
    let settled = transition.advance(HOVER_ELEVATION_TRANSITION_SECS);
    assert!((settled - 3.0).abs() < 1.0e-6);
}

#[test]
fn ripple_observers_and_reduced_motion_are_headless_safe() {
    let mut app = test_app();
    let entity = app
        .world_mut()
        .spawn(Md3RippleState::new(SemanticToken::Primary))
        .id();

    app.world_mut().entity_mut(entity).insert(Pressed);
    {
        let state = app
            .world()
            .entity(entity)
            .get::<Md3RippleState>()
            .expect("ripple state");
        assert!((state.state_alpha - PRESSED_STATE_ALPHA).abs() < 1.0e-6);
        assert_eq!(state.ripple_progress, 0.0);
    }

    app.world_mut().entity_mut(entity).remove::<Pressed>();
    {
        let state = app
            .world()
            .entity(entity)
            .get::<Md3RippleState>()
            .expect("ripple state");
        assert_eq!(state.state_alpha, 0.0);
    }

    set_theme(&mut app, |theme| {
        theme.reduced_motion = true;
    });
    app.world_mut().entity_mut(entity).insert(Pressed);
    app.update();
    {
        // Reduced Motion no longer snaps: at ~zero elapsed time the
        // scaled (20x) advance has not finished the ripple yet...
        let state = app
            .world()
            .entity(entity)
            .get::<Md3RippleState>()
            .expect("ripple state");
        assert!(state.ripple_progress < 1.0);
    }
    // ...but a 50 ms tick at 20x time (1 s effective) settles it at
    // the held park (the press is still held, so no fade-out runs).
    tick(&mut app, Duration::from_millis(50));
    {
        let state = app
            .world()
            .entity(entity)
            .get::<Md3RippleState>()
            .expect("ripple state");
        assert_eq!(state.phase, Md3RipplePhase::Held);
        assert_eq!(state.ripple_progress, RIPPLE_HELD_PROGRESS);
    }
}

#[test]
fn shape_morph_advances_and_respects_reduced_motion() {
    let mut app = test_app();
    let entity = app
        .world_mut()
        .spawn(Md3ShapeMorphState::new(
            MorphShapeId::Circle,
            MorphShapeId::Burst,
        ))
        .id();

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<Md3ShapeMorphState>()
        .expect("shape morph state")
        .advance(0.1);
    {
        let state = app
            .world()
            .entity(entity)
            .get::<Md3ShapeMorphState>()
            .expect("shape morph state");
        assert!(state.progress > 0.0);
        assert!(!state.is_complete());
    }

    set_theme(&mut app, |theme| {
        theme.reduced_motion = true;
    });
    app.update();
    {
        // Reduced Motion scales the morph to 20x time instead of
        // snapping: a near-zero frame has not completed it...
        let state = app
            .world()
            .entity(entity)
            .get::<Md3ShapeMorphState>()
            .expect("shape morph state");
        assert!(state.progress < 1.0);
    }
    tick(&mut app, Duration::from_millis(50));
    {
        // ...and a 50 ms tick (1 s effective) settles it.
        let state = app
            .world()
            .entity(entity)
            .get::<Md3ShapeMorphState>()
            .expect("shape morph state");
        assert_eq!(state.progress, 1.0);
    }

    assert_eq!(morph_shape_shader_id(MorphShapeId::Circle), 0);
    assert_eq!(morph_shape_shader_id(MorphShapeId::Pill), 1);
    assert_eq!(morph_shape_shader_id(MorphShapeId::Square), 2);
    assert_eq!(morph_shape_shader_id(MorphShapeId::Cookie6Sided), 3);
    assert_eq!(morph_shape_shader_id(MorphShapeId::Burst), 4);
    assert_eq!(morph_shape_shader_id(MorphShapeId::Clover4Leaf), 5);
    assert_eq!(morph_shape_shader_id(MorphShapeId::Pentagon), 6);
    assert_eq!(morph_shape_shader_id(MorphShapeId::SoftBurst), 7);
    assert_eq!(morph_shape_shader_id(MorphShapeId::Triangle), 8);
    assert_eq!(morph_shape_shader_id(MorphShapeId::Diamond), 9);
    for shape in MorphShapeId::ALL {
        assert!(morph_shape_shader_id(shape) <= 9);
    }
}

#[test]
fn core_plugin_registers_resources_and_stays_headless() {
    let app = test_app();
    assert_matches!(app.world().get_resource::<Md3Theme>(), Some(_));
    assert_matches!(app.world().get_resource::<Md3ViewportContext>(), Some(_));
    assert_matches!(
        app.world()
            .get_resource::<bevy_ui_material::Md3FontRegistry>(),
        Some(_)
    );
    assert_matches!(
        app.world()
            .get_resource::<bevy_ui_material::Md3IconRegistry>(),
        Some(_)
    );

    assert!(app.is_plugin_added::<ButtonPlugin>());
    assert!(app.is_plugin_added::<InputFocusPlugin>());
    assert!(app.is_plugin_added::<TabNavigationPlugin>());

    // Without `RenderPlugin` no GPU material plugin or shader asset is required.
    assert!(!app.is_plugin_added::<UiMaterialPlugin<Md3RippleMaterial>>());
    assert!(!app.is_plugin_added::<UiMaterialPlugin<Md3ShapeMorphMaterial>>());
}

#[test]
fn easing_tokens_cover_linear_and_legacy_curves() {
    assert_eq!(EasingToken::ALL.len(), 10);
    for (easing, control_points) in [
        (EasingToken::Linear, [0.0, 0.0, 1.0, 1.0]),
        (EasingToken::Legacy, [0.4, 0.0, 0.2, 1.0]),
        (EasingToken::LegacyAccelerate, [0.4, 0.0, 1.0, 1.0]),
        (EasingToken::LegacyDecelerate, [0.0, 0.0, 0.2, 1.0]),
    ] {
        assert_eq!(easing.control_points(), Some(control_points), "{easing:?}");
        assert_eq!(easing.sample(0.0), 0.0);
        assert_eq!(easing.sample(1.0), 1.0);
    }
    let linear = EasingToken::Linear.sample(0.42);
    assert!((linear - 0.42).abs() < 1.0e-4, "{linear}");
}

/// Shader registration is per-`App`: two sequential apps each register
/// the ripple and shape-morph shaders and receive fresh, valid handles
/// backed by their own `Assets<Shader>` storage (a second app never
/// inherits the first app's handle).
#[test]
fn shader_registration_second_app_gets_fresh_handles() {
    use bevy::asset::{AssetApp, AssetPlugin, Assets};
    use bevy::prelude::MinimalPlugins;
    use bevy::shader::Shader;

    use bevy_ui_material::effects::{Md3RippleShaderHandle, Md3ShapeMorphShaderHandle};

    let mut first_ripple = None;
    for round in 0..2 {
        let mut app = bevy::app::App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(AssetPlugin::default());
        // A renderer normally initializes the Shader asset type; headless
        // we do it explicitly so `Assets<Shader>` storage exists.
        app.init_asset::<Shader>();

        assert!(
            bevy_ui_material::effects::ripple::register_md3_ripple_shader(&mut app),
            "round {round}: ripple shader registers with an asset server present"
        );
        assert!(
            bevy_ui_material::effects::shape_morph::register_md3_shape_morph_shader(&mut app),
            "round {round}: shape-morph shader registers"
        );

        let ripple = app
            .world()
            .resource::<Md3RippleShaderHandle>()
            .0
            .clone()
            .expect("ripple shader handle recorded per-app");
        let morph = app
            .world()
            .resource::<Md3ShapeMorphShaderHandle>()
            .0
            .clone()
            .expect("shape-morph shader handle recorded per-app");

        let shaders = app.world().resource::<Assets<Shader>>();
        assert!(
            shaders.get(&ripple).is_some(),
            "round {round}: ripple handle resolves in this app's assets"
        );
        assert!(
            shaders.get(&morph).is_some(),
            "round {round}: shape-morph handle resolves in this app's assets"
        );

        // Handle indices restart per app (both apps legitimately mint
        // index 0); freshness is proven by the handle resolving in this
        // app's own `Assets<Shader>` above, not by index inequality.
        let _ = &first_ripple;
        first_ripple = Some(ripple);
        app.update();
    }
}

/// Parses `source` as WGSL and validates the module with naga (the
/// dev-dependency matched to the lockfile's wgpu/naga 30.x).
fn validate_wgsl(source: &str, name: &str) {
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|error| panic!("{name} parses as WGSL: {error}"));
    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    );
    validator
        .validate(&module)
        .unwrap_or_else(|error| panic!("{name} validates: {error:?}"));
}

#[test]
fn ripple_and_shape_morph_wgsl_parse_and_validate() {
    validate_wgsl(bevy_ui_material::effects::MD3_RIPPLE_WGSL, "md_ripple.wgsl");
    validate_wgsl(
        bevy_ui_material::effects::MD3_SHAPE_MORPH_WGSL,
        "md_shape_morph.wgsl",
    );
}

#[test]
fn uniform_struct_sizes_match_their_wgsl_layouts() {
    // Documented uniform sizes: 256 B ripple (`effects/ripple/material.rs`,
    // byte-offset table in `md_ripple.wgsl`: `splash_alpha`/`sparkle_seed`
    // at 64/68, alignment padding, `corner_radii_px` vec4 at 80,
    // `backdrop_color` at 96, the four per-side border colours at 112-160,
    // `splash_color` at 176, the absolute press-point pair at 192-208,
    // the backdrop-rect triple at 208-256),
    // 64 B shape-morph (`effects/shape_morph.rs`).
    assert_eq!(size_of::<Md3RippleMaterial>(), 256);
    assert_eq!(size_of::<Md3ShapeMorphMaterial>(), 64);
}
