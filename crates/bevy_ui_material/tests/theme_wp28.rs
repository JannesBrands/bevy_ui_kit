//! WP-28-1/MAT-04/05/07/09 integration tests: the localized
//! `Typography` aggregate in the typography sync (script-category
//! geometry, slot colours on `TextColor`, `ThemeTextColor`
//! precedence, no primary-text-theme fallback), the theme-wide
//! `surfaceTint` override through the scheme cache, and the
//! theme-wide `splashFactory` resolution (component > scope >
//! transitional > theme > platform default) in the ripple
//! runtimes — against Flutter reference values
//! (`typography.dart:175-228,2097-2111`, `theme_data.dart:505-525,
//! 1743-1766,1960`, `theme.dart:136-153`, `text_theme.dart:386-410`,
//! `color_scheme.dart:318,1133`, `ink_well.dart:598,1115`).

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::{App, Update};
use bevy::color::Color;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::prelude::{Entity, MinimalPlugins, Node, Vec2};
use bevy::text::{FontSize, LetterSpacing, TextColor, TextFont};
use bevy_ui_foundation::date::Locale;

use bevy_ui_material::Md3RippleState;
use bevy_ui_material::effects::ripple::{
    Md3RipplePhase, attach_md3_ripple_materials_system, update_md3_ripple_materials_system,
};
use bevy_ui_material::{
    Md3SchemeCache, Md3SplashFactory, Md3TargetPlatform, Md3TextTheme, Md3Theme,
    Md3TransitionalTheme, Md3Typography, PartialTypeStyle, SemanticToken, ThemeScope,
    ThemeTextColor, ThemeTypography, TypeScaleToken, sync_theme_colors_system,
    sync_theme_typography_system,
};

fn locale(tag: &str) -> Locale {
    Locale::parse(tag).unwrap_or_default()
}

fn text_node(app: &mut App, parent: Option<Entity>, bound: bool) -> Entity {
    let mut entity = app.world_mut().spawn((
        TextFont {
            font_size: FontSize::Px(1.0),
            ..Default::default()
        },
        LetterSpacing::default(),
        TextColor(Color::WHITE),
        ThemeTypography::new(TypeScaleToken::BodyMedium),
    ));
    if bound {
        entity.insert(ThemeTextColor::new(SemanticToken::OnSurface));
    }
    if let Some(parent) = parent {
        entity.insert(ChildOf(parent));
    }
    entity.id()
}

#[test]
fn typography_sync_localizes_by_locale_and_writes_the_slot_colour() {
    // A host dense geometry (30sp bodyMedium) only applies under a
    // dense-script locale; the black theme's bodyMedium colour
    // (black87, `typography.dart:376-471`) rides along to
    // `TextColor` in both locales.
    let typography = Md3Typography::material_2021_for(Md3TargetPlatform::Android, None).with_dense(
        Md3TextTheme::new().with_body_medium(PartialTypeStyle::new().with_size_sp(30.0)),
    );
    let theme = Md3Theme::default()
        .with_typography(typography)
        .with_locale(locale("zh-Hans"))
        .with_mode(bevy_ui_material::ThemeMode::Light);
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.insert_resource(theme);
    app.add_systems(Update, sync_theme_typography_system);
    let node = text_node(&mut app, None, false);

    app.update();
    let world = app.world();
    assert_eq!(
        world.get::<TextFont>(node).map(|font| font.font_size),
        Some(FontSize::Px(30.0)),
        "dense geometry for zh under localization"
    );
    assert_eq!(
        world.get::<TextColor>(node).map(|color| color.0),
        Some(Color::srgba_u8(0, 0, 0, 0xDD)),
        "black87 slot colour written to TextColor"
    );

    // Switching the locale re-localizes in the same sync: english
    // geometry (14sp) returns, the colour stays.
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_locale(locale("en-US"));
    app.update();
    let world = app.world();
    assert_eq!(
        world.get::<TextFont>(node).map(|font| font.font_size),
        Some(FontSize::Px(14.0))
    );
    assert_eq!(
        world.get::<TextColor>(node).map(|color| color.0),
        Some(Color::srgba_u8(0, 0, 0, 0xDD))
    );
}

#[test]
fn theme_text_color_binding_outranks_the_slot_colour() {
    // An explicit `ThemeTextColor` binding keeps owning the
    // `TextColor` write (the colour sync runs first, the
    // typography sync must not clobber it with black87).
    let theme = Md3Theme::default()
        .with_typography(Md3Typography::material_2021())
        .with_mode(bevy_ui_material::ThemeMode::Light);
    let expected = theme.color_scheme().on_surface;
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.insert_resource(theme);
    app.init_resource::<Md3SchemeCache>();
    app.add_systems(
        Update,
        (sync_theme_colors_system, sync_theme_typography_system).chain(),
    );
    let node = text_node(&mut app, None, true);

    app.update();
    assert_eq!(
        app.world().get::<TextColor>(node).map(|color| color.0),
        Some(expected),
        "binding colour wins over the black87 slot colour"
    );
}

#[test]
fn primary_text_theme_no_longer_drives_the_typography_sync() {
    // WP-28-1/MAT-04: `primaryTextTheme` is a separate theme;
    // a primary-only host resolves the token table (14sp), not
    // the primary slot (99sp).
    let theme = Md3Theme::default().with_primary_text_theme(
        Md3TextTheme::new().with_body_medium(PartialTypeStyle::new().with_size_sp(99.0)),
    );
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.insert_resource(theme);
    app.add_systems(Update, sync_theme_typography_system);
    let node = text_node(&mut app, None, false);

    app.update();
    assert_eq!(
        app.world().get::<TextFont>(node).map(|font| font.font_size),
        Some(FontSize::Px(14.0))
    );
}

#[test]
fn surface_tint_override_flows_through_the_scheme_cache_and_fallback() {
    // WP-28-1/MAT-07: setting/changing/clearing the theme tint
    // invalidates the cached scheme; unset follows primary.
    let tint = Color::srgb_u8(0x12, 0x34, 0x56);
    let other_tint = Color::srgb_u8(0x65, 0x43, 0x21);
    let mut cache = Md3SchemeCache::new();
    let base = Md3Theme::default().with_mode(bevy_ui_material::ThemeMode::Light);
    let plain = cache.scheme(&base);
    assert_eq!(plain.surface_tint, None);
    assert_eq!(plain.surface_tint(), plain.primary);

    let tinted_theme = base.clone().with_surface_tint(Some(tint));
    let tinted = cache.scheme(&tinted_theme);
    assert_eq!(
        tinted.surface_tint(),
        tint,
        "cache regenerated for the tint"
    );

    let retinted = base.clone().with_surface_tint(Some(other_tint));
    assert_eq!(cache.scheme(&retinted).surface_tint(), other_tint);

    let cleared = cache.scheme(&base.clone().with_surface_tint(None));
    assert_eq!(cleared.surface_tint(), cleared.primary);
}

fn pressed_ripple_phase_after_update(
    global_splash: Option<Md3SplashFactory>,
    entity_factory: Option<Md3SplashFactory>,
    scope_splash: Option<Md3SplashFactory>,
    transitional_splash: Option<Md3SplashFactory>,
) -> Md3RipplePhase {
    let theme = Md3Theme::default().with_splash_factory(global_splash);
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.insert_resource(theme);
    if let Some(factory) = transitional_splash {
        app.insert_resource(Md3TransitionalTheme::new(
            Md3Theme::default().with_splash_factory(Some(factory)),
        ));
    }
    app.add_systems(Update, update_md3_ripple_materials_system);

    let scope_entity = scope_splash.map(|factory| {
        app.world_mut()
            .spawn(ThemeScope::new(
                Md3Theme::default().with_splash_factory(Some(factory)),
            ))
            .id()
    });
    let mut state = Md3RippleState::new(SemanticToken::OnSurface);
    state.press(Vec2::ZERO);
    let mut entity = app.world_mut().spawn((Node::default(), state));
    if let Some(factory) = entity_factory {
        entity.insert(factory);
    }
    if let Some(scope_entity) = scope_entity {
        entity.insert(ChildOf(scope_entity));
    }
    let entity = entity.id();

    app.update();
    app.world()
        .get::<Md3RippleState>(entity)
        .map_or(Md3RipplePhase::Idle, |state| state.phase)
}

#[test]
fn splash_factory_resolves_theme_scope_transitional_and_component() {
    // WP-28-1/MAT-09: a `NoSplash` resolution snaps the pressed
    // ripple to idle in the update runtime; any splash factory
    // leaves the press expanding.
    // Theme field alone (global resource).
    assert_eq!(
        pressed_ripple_phase_after_update(Some(Md3SplashFactory::NoSplash), None, None, None),
        Md3RipplePhase::Idle,
        "theme-wide NoSplash"
    );
    // Per-entity component outranks the theme field.
    assert_ne!(
        pressed_ripple_phase_after_update(
            Some(Md3SplashFactory::NoSplash),
            Some(Md3SplashFactory::InkRipple),
            None,
            None
        ),
        Md3RipplePhase::Idle,
        "component InkRipple beats theme NoSplash"
    );
    // Nearest scope outranks the global theme.
    assert_eq!(
        pressed_ripple_phase_after_update(
            Some(Md3SplashFactory::InkRipple),
            None,
            Some(Md3SplashFactory::NoSplash),
            None
        ),
        Md3RipplePhase::Idle,
        "scope NoSplash beats global InkRipple"
    );
    // A published transitional theme outranks the global resource
    // (and loses to a scope, covered by precedence order).
    assert_eq!(
        pressed_ripple_phase_after_update(
            Some(Md3SplashFactory::InkRipple),
            None,
            None,
            Some(Md3SplashFactory::NoSplash),
        ),
        Md3RipplePhase::Idle,
        "transitional NoSplash beats global InkRipple"
    );
    // Nothing set anywhere: the platform default paints a splash.
    assert_ne!(
        pressed_ripple_phase_after_update(None, None, None, None),
        Md3RipplePhase::Idle,
        "platform default keeps the splash expanding"
    );
}

#[test]
fn splash_factory_theme_field_drives_the_attach_material_mode() {
    // The attach path resolves the same precedence into the
    // shader `splash_mode` uniform: theme InkSparkle -> 1.0,
    // unless the entity component says InkRipple -> 0.0.
    use bevy::asset::Assets;
    use bevy::ui_render::prelude::MaterialNode;
    use bevy_ui_material::Md3RippleMaterial;

    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.init_resource::<Assets<Md3RippleMaterial>>();
    app.insert_resource(
        Md3Theme::default().with_splash_factory(Some(Md3SplashFactory::InkSparkle)),
    );
    app.add_systems(Update, attach_md3_ripple_materials_system);

    let theme_only = app
        .world_mut()
        .spawn((
            Node::default(),
            Md3RippleState::new(SemanticToken::OnSurface),
        ))
        .id();
    let component_wins = app
        .world_mut()
        .spawn((
            Node::default(),
            Md3RippleState::new(SemanticToken::OnSurface),
            Md3SplashFactory::InkRipple,
        ))
        .id();
    app.update();

    let mode = |app: &App, entity: Entity| {
        let handle = app
            .world()
            .get::<MaterialNode<Md3RippleMaterial>>(entity)
            .expect("material attached")
            .0
            .clone();
        app.world()
            .resource::<Assets<Md3RippleMaterial>>()
            .get(&handle)
            .expect("material readable")
            .splash_mode
    };
    assert_eq!(mode(&app, theme_only), 1.0, "theme InkSparkle");
    assert_eq!(mode(&app, component_wins), 0.0, "component InkRipple wins");
}
