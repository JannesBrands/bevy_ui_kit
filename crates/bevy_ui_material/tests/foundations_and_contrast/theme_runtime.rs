use super::common::{test_app, test_app_with_step};

use super::set_theme;
use bevy::app::App;
use bevy::color::{Alpha, Color};
use std::assert_matches;
use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;

use bevy::text::TextColor;

use bevy::ui::{BackgroundColor, BorderColor};

use bevy_ui_material::{
    ContrastLevel, EasingToken, LayoutDirection, Md3ColorScheme, Md3SchemeCache, Md3Theme,
    Md3ThemeTransition, Md3TransitionalScheme, ResolvedTheme, SchemeVariant, SemanticToken,
    ThemeBackgroundColor, ThemeBorderColor, ThemeContext, ThemeIconColor, ThemeMode,
    ThemeTextColor,
};

#[test]
fn context_elevation_escalates_surface_roles() {
    let scheme = Md3ColorScheme::default_light();

    assert_eq!(
        ThemeContext::Shell.resolve(scheme, SemanticToken::Surface),
        scheme.surface
    );
    assert_eq!(
        ThemeContext::Card.resolve(scheme, SemanticToken::Surface),
        scheme.surface_container_high
    );
    assert_eq!(
        ThemeContext::Dialog.resolve(scheme, SemanticToken::Surface),
        scheme.surface_container_highest
    );
    assert_eq!(
        ThemeContext::Sheet.resolve(scheme, SemanticToken::Surface),
        scheme.surface_container_highest
    );
    assert_eq!(
        ThemeContext::Menu.resolve(scheme, SemanticToken::Surface),
        scheme.surface_container
    );
    assert_eq!(
        ThemeContext::Hud.resolve(scheme, SemanticToken::Surface),
        scheme.surface_container
    );

    // Already-raised tiers never move down and foreground roles never change.
    assert_eq!(
        ThemeContext::Card.resolve(scheme, SemanticToken::SurfaceContainerHighest),
        scheme.surface_container_highest
    );
    for context in ThemeContext::ALL {
        assert_eq!(
            context.resolve(scheme, SemanticToken::OnSurface),
            scheme.on_surface
        );
        assert_eq!(
            context.resolve(scheme, SemanticToken::OnSurfaceVariant),
            scheme.on_surface_variant
        );
    }
}

#[test]
fn nearest_context_is_inherited_through_the_hierarchy() {
    let mut app = test_app();
    let dialog = app.world_mut().spawn(ThemeContext::Dialog).id();
    let card = app
        .world_mut()
        .spawn((ChildOf(dialog), ThemeContext::Card))
        .id();
    let label = app
        .world_mut()
        .spawn((
            ChildOf(card),
            ThemeBackgroundColor::new(SemanticToken::Surface),
            BackgroundColor(Color::NONE),
        ))
        .id();

    app.update();

    let scheme = Md3ColorScheme::default_light();
    let background = app
        .world()
        .entity(label)
        .get::<BackgroundColor>()
        .expect("label background");
    assert_eq!(background.0, scheme.surface_container_high);
}

#[test]
fn deep_hierarchy_resolves_its_context_beyond_the_old_depth_cap() {
    // 100 ancestors deep: past the former 64-link walk cap, which used
    // to fall back to `Shell` silently. The cap is now 256.
    let mut app = test_app();
    let root = app.world_mut().spawn(ThemeContext::Card).id();
    let mut parent = root;
    for _ in 0..100 {
        parent = app.world_mut().spawn(ChildOf(parent)).id();
    }
    let label = app
        .world_mut()
        .spawn((
            ChildOf(parent),
            ThemeBackgroundColor::new(SemanticToken::Surface),
            BackgroundColor(Color::NONE),
        ))
        .id();

    app.update();

    let scheme = Md3ColorScheme::default_light();
    let background = app
        .world()
        .entity(label)
        .get::<BackgroundColor>()
        .expect("label background");
    assert_eq!(
        background.0,
        ThemeContext::Card.resolve(scheme, SemanticToken::Surface)
    );
    assert_ne!(
        background.0,
        ThemeContext::Shell.resolve(scheme, SemanticToken::Surface)
    );
}

/// WP-21-1/D1: a background binding marked `ThemeColorExact` resolves its
/// token exactly even under a `ThemeContext`, while the unmarked generic
/// binding on the sibling escalates (`Surface` → card tier). Final
/// component surfaces (outlined card, full-screen dialog) use the exact
/// path; generic subtree bindings keep escalating.
#[test]
fn exact_background_binding_opts_out_of_context_escalation() {
    let mut app = test_app();
    let root = app.world_mut().spawn(ThemeContext::Card).id();
    let exact = app
        .world_mut()
        .spawn((
            ChildOf(root),
            ThemeBackgroundColor::new(SemanticToken::Surface).exact(),
            BackgroundColor(Color::NONE),
        ))
        .id();
    let generic = app
        .world_mut()
        .spawn((
            ChildOf(root),
            ThemeBackgroundColor::new(SemanticToken::Surface),
            BackgroundColor(Color::NONE),
        ))
        .id();

    app.update();

    let scheme = Md3Theme::default().color_scheme();
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(exact)
            .expect("exact background")
            .0,
        scheme.color(SemanticToken::Surface),
        "exact binding paints the token itself"
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(generic)
            .expect("generic background")
            .0,
        ThemeContext::Card.resolve(scheme, SemanticToken::Surface),
        "generic binding still escalates through the card context"
    );
}

#[test]
fn runtime_theme_switch_updates_in_place_without_respawning() {
    let mut app = test_app();
    set_theme(&mut app, |theme| {
        theme.mode = ThemeMode::Light;
    });

    let card = app
        .world_mut()
        .spawn((ThemeContext::Card, BackgroundColor(Color::NONE)))
        .id();
    let child = app
        .world_mut()
        .spawn((
            ChildOf(card),
            ThemeBackgroundColor::new(SemanticToken::Surface),
            ThemeBorderColor::new(SemanticToken::Outline),
            ThemeTextColor::new(SemanticToken::OnSurface),
            ThemeIconColor::new(SemanticToken::Primary),
            BackgroundColor(Color::NONE),
            BorderColor::all(Color::NONE),
            TextColor(Color::NONE),
        ))
        .id();

    app.update();

    let light = Md3ColorScheme::default_light();
    let world = app.world();
    assert_eq!(
        world
            .entity(child)
            .get::<BackgroundColor>()
            .expect("background")
            .0,
        light.surface_container_high
    );
    assert_eq!(
        world
            .entity(child)
            .get::<BorderColor>()
            .expect("border")
            .top,
        light.outline
    );
    assert_eq!(
        world.entity(child).get::<TextColor>().expect("text").0,
        light.on_surface
    );
    assert_matches!(world.entity(child).get::<ThemeIconColor>(), Some(_));

    // One mutation and one frame switch the entire scene.
    let new_seed = Color::srgb(0.9, 0.1, 0.2);
    set_theme(&mut app, |theme| {
        theme.mode = ThemeMode::Dark;
        theme.contrast = Some(ContrastLevel::High);
        theme.seed_color = Some(new_seed);
    });
    app.update();

    let dark = Md3ColorScheme::from_seed(
        new_seed,
        true,
        ContrastLevel::High,
        SchemeVariant::TonalSpot,
    );
    let world = app.world();
    assert_eq!(
        world
            .entity(child)
            .get::<BackgroundColor>()
            .expect("background")
            .0,
        dark.surface_container_high
    );
    assert_eq!(
        world
            .entity(child)
            .get::<BorderColor>()
            .expect("border")
            .top,
        dark.outline
    );
    assert_eq!(
        world.entity(child).get::<TextColor>().expect("text").0,
        dark.on_surface
    );

    // The entities survived the switch: no despawn or respawn happened.
    assert!(world.get_entity(card).is_ok());
    assert!(world.get_entity(child).is_ok());
    let mut themed = app
        .world_mut()
        .query_filtered::<Entity, With<ThemeBackgroundColor>>();
    assert_eq!(themed.iter(app.world()).count(), 1);
}

#[test]
fn themed_alpha_bindings_survive_runtime_theme_switches() {
    use bevy_ui_material::foundations::theme::ThemeColorAlpha;

    let mut app = test_app();
    set_theme(&mut app, |theme| {
        theme.mode = ThemeMode::Light;
    });

    let background = app
        .world_mut()
        .spawn((
            ThemeBackgroundColor::new(SemanticToken::OnSurface),
            BackgroundColor(Color::NONE),
        ))
        .id();
    app.world_mut()
        .entity_mut(background)
        .insert(ThemeColorAlpha::new(0.12));

    let text = app
        .world_mut()
        .spawn((
            ThemeTextColor::new(SemanticToken::OnSurface),
            TextColor(Color::NONE),
        ))
        .id();
    // The builder returns the binding plus the alpha component as a bundle.
    app.world_mut()
        .entity_mut(text)
        .insert(ThemeTextColor::new(SemanticToken::OnSurface).with_alpha(0.38));

    let border = app
        .world_mut()
        .spawn((
            ThemeBorderColor::new(SemanticToken::Outline),
            BorderColor::all(Color::NONE),
        ))
        .id();
    app.world_mut()
        .entity_mut(border)
        .insert(ThemeBorderColor::new(SemanticToken::Outline).with_alpha(0.5));

    app.update();

    let scheme = Md3ColorScheme::default_light();
    let world = app.world();
    let background_color = world.get::<BackgroundColor>(background).unwrap().0;
    assert!((background_color.alpha() - 0.12).abs() < 1.0e-6);
    assert!((background_color.to_srgba().red - scheme.on_surface.to_srgba().red).abs() < 1.0e-6);
    let text_color = world.get::<TextColor>(text).unwrap().0;
    assert!((text_color.alpha() - 0.38).abs() < 1.0e-6);
    let border_color = world.get::<BorderColor>(border).unwrap().top;
    assert!((border_color.alpha() - 0.5).abs() < 1.0e-6);

    // A full appearance, contrast, and seed switch must keep the alpha and
    // rebind the RGB channels to the new scheme.
    let new_seed = Color::srgb(0.9, 0.1, 0.2);
    set_theme(&mut app, |theme| {
        theme.mode = ThemeMode::Dark;
        theme.contrast = Some(ContrastLevel::High);
        theme.seed_color = Some(new_seed);
    });
    app.update();

    let dark = Md3ColorScheme::from_seed(
        new_seed,
        true,
        ContrastLevel::High,
        SchemeVariant::TonalSpot,
    );
    let world = app.world();
    let background_color = world.get::<BackgroundColor>(background).unwrap().0;
    assert!((background_color.alpha() - 0.12).abs() < 1.0e-6);
    assert!((background_color.to_srgba().red - dark.on_surface.to_srgba().red).abs() < 1.0e-6);
    let text_color = world.get::<TextColor>(text).unwrap().0;
    assert!((text_color.alpha() - 0.38).abs() < 1.0e-6);
    assert!((text_color.to_srgba().red - dark.on_surface.to_srgba().red).abs() < 1.0e-6);
    assert_eq!(ThemeColorAlpha::default().get(), 1.0);
    assert_eq!(ThemeColorAlpha::new(f32::NAN).get(), 1.0);
    assert_eq!(ThemeColorAlpha::new(9.0).get(), 1.0);
}

#[test]
// Direct field assignment is the point: `effective_text_scale` must repair
// a value that bypassed `set_text_scale`.
#[allow(
    clippy::field_reassign_with_default,
    deprecated,
    reason = "the test assigns the deprecated `text_scale` field directly to prove the effective-value clamp repairs bypassing the setter"
)]
fn theme_mode_direction_and_text_scale_are_sanitised() {
    assert_eq!(ThemeMode::from_db_str("light"), ThemeMode::Light);
    assert_eq!(ThemeMode::from_db_str("dark"), ThemeMode::Dark);
    assert_eq!(ThemeMode::from_db_str("system"), ThemeMode::System);
    assert_eq!(ThemeMode::from_db_str("bogus"), ThemeMode::System);
    assert_eq!(ThemeMode::Dark.resolve(false), ResolvedTheme::Dark);
    assert_eq!(ThemeMode::System.resolve(true), ResolvedTheme::Dark);
    assert_eq!(ThemeMode::System.as_str(), "system");
    assert!(ResolvedTheme::Dark.is_dark());
    assert!(LayoutDirection::Rtl.is_rtl());

    let mut theme = Md3Theme::with_default_seed();
    // Sanitised, not clamped: finite values pass through unclamped.
    theme.set_text_scale(0.1);
    assert_eq!(theme.text_scale, 0.1);
    theme.set_text_scale(12.0);
    assert_eq!(theme.text_scale, 12.0);
    theme.set_text_scale(f32::NAN);
    assert_eq!(theme.text_scale, 1.0);

    let mut overscaled = Md3Theme::default();
    overscaled.text_scale = 4.0;
    assert_eq!(overscaled.effective_text_scale(), 4.0);
    assert_eq!(theme.locale.as_str(), "en");
    assert!(!theme.is_dark());
}

#[test]
fn theme_default_matches_the_stock_scheme_defaults() {
    // Flutter's unseeded `ThemeData` is the fixed baseline M3 scheme
    // with primary `0xFF6750A4` (theme_data.dart:444,3380-3382); the
    // theme default leaves every generation input unset, resolves
    // System+light to that same light scheme, while
    // `with_default_seed` remains the brand-green migration path.
    let default = Md3Theme::default();
    assert!(default.uses_baseline_scheme());
    assert_eq!(default.seed_color, None);
    assert_eq!(default.variant, None);
    assert_eq!(default.contrast, None);
    assert_eq!(
        default.effective_seed_color(),
        Color::srgb_u8(0x67, 0x50, 0xA4)
    );
    assert_eq!(
        Md3Theme::default().color_scheme(),
        Md3ColorScheme::default_light()
    );
    let mut dark = Md3Theme::default();
    dark.set_mode(ThemeMode::Dark);
    assert_eq!(dark.color_scheme(), Md3ColorScheme::default_dark());
    assert_eq!(
        Md3Theme::with_default_seed().color_scheme(),
        Md3ColorScheme::brand_light()
    );
    assert_eq!(
        Md3Theme::with_default_seed().seed_color,
        Some(Color::srgb_u8(0x38, 0x8E, 0x3C))
    );
}

#[test]
fn color_overrides_survive_appearance_seed_and_contrast_changes() {
    let red = Color::srgb_u8(0xB0, 0x00, 0x00);
    let blue = Color::srgb_u8(0x00, 0x00, 0xB0);
    let mut theme = Md3Theme::default();
    theme.set_mode(ThemeMode::Light);
    let mut themed = theme
        .with_color_override(SemanticToken::Primary, red)
        .with_color_override(SemanticToken::Scrim, blue);

    let light = themed.color_scheme();
    assert_eq!(light.primary, red);
    assert_eq!(light.color(SemanticToken::Scrim), blue);
    // The surface-tint fallback (color_scheme.dart:1129-1133) follows the
    // overridden primary.
    assert_eq!(light.surface_tint(), red);
    assert_eq!(light.surface, Md3ColorScheme::default_light().surface);

    // Re-adding a role replaces it instead of stacking entries.
    let replaced = themed
        .clone()
        .with_color_override(SemanticToken::Primary, blue);
    assert_eq!(replaced.color_overrides.len(), 2);
    assert_eq!(replaced.color_scheme().primary, blue);

    let other_seed = Color::srgb(0.1, 0.8, 0.3);
    themed.set_seed_color(other_seed);
    let reseeded = themed.color_scheme();
    assert_eq!(reseeded.primary, red);
    assert_eq!(reseeded.color(SemanticToken::Scrim), blue);
    assert_ne!(reseeded.surface, light.surface);

    themed.set_mode(ThemeMode::Dark);
    themed.set_contrast(ContrastLevel::High);
    let dark = themed.color_scheme();
    assert_eq!(dark.primary, red);
    assert_eq!(dark.color(SemanticToken::Scrim), blue);
    let generated_dark = Md3ColorScheme::from_seed(
        other_seed,
        true,
        ContrastLevel::High,
        SchemeVariant::TonalSpot,
    );
    assert_eq!(dark.surface, generated_dark.surface);
    assert_eq!(dark.shadow, None);
    assert_eq!(dark.color(SemanticToken::Shadow), Color::BLACK);

    themed.clear_color_overrides();
    assert_eq!(themed.color_overrides, Vec::new());
    assert_eq!(themed.color_scheme(), generated_dark);
}

#[test]
fn scheme_cache_invalidates_when_overrides_change() {
    let red = Color::srgb_u8(0xB0, 0x00, 0x00);
    let blue = Color::srgb_u8(0x00, 0x00, 0xB0);
    let mut plain = Md3Theme::default();
    plain.set_mode(ThemeMode::Light);

    let mut cache = Md3SchemeCache::new();
    let first = cache.scheme(&plain);
    assert_eq!(first, plain.color_scheme());
    assert_eq!(cache.cached_scheme(), Some(first));
    assert_eq!(cache.scheme(&plain), first);

    // Same seed/appearance, only the override differs: the cache key must
    // not serve the stale seed-generated scheme.
    let overridden = plain
        .clone()
        .with_color_override(SemanticToken::Primary, red);
    let second = cache.scheme(&overridden);
    assert_ne!(second, first);
    assert_eq!(second.primary, red);
    assert_eq!(cache.cached_scheme(), Some(second));

    let scrim_only = plain
        .clone()
        .with_color_override(SemanticToken::Scrim, blue);
    let third = cache.scheme(&scrim_only);
    assert_ne!(third, second);
    assert_eq!(third.primary, first.primary);
    assert_eq!(third.color(SemanticToken::Scrim), blue);

    let mut cleared = scrim_only;
    cleared.clear_color_overrides();
    assert_eq!(cache.scheme(&cleared), first);
}

#[test]
fn color_overrides_reach_the_runtime_sync_and_update_live() {
    let red = Color::srgb_u8(0xB0, 0x00, 0x00);
    let green = Color::srgb_u8(0x00, 0xB0, 0x00);
    let blue = Color::srgb_u8(0x00, 0x00, 0xB0);

    let mut app = test_app();
    set_theme(&mut app, |theme| {
        theme.mode = ThemeMode::Light;
        *theme = theme
            .clone()
            .with_color_override(SemanticToken::Primary, red)
            .with_color_override(SemanticToken::Scrim, blue);
    });
    let primary = app
        .world_mut()
        .spawn((
            ThemeBackgroundColor::new(SemanticToken::Primary),
            BackgroundColor(Color::NONE),
        ))
        .id();
    let scrim = app
        .world_mut()
        .spawn((
            ThemeBackgroundColor::new(SemanticToken::Scrim),
            BackgroundColor(Color::NONE),
        ))
        .id();
    app.update();

    let world = app.world();
    assert_eq!(world.get::<BackgroundColor>(primary).unwrap().0, red);
    assert_eq!(world.get::<BackgroundColor>(scrim).unwrap().0, blue);

    // A live override swap repaints through the normal theme sync.
    set_theme(&mut app, |theme| {
        *theme = theme
            .clone()
            .with_color_override(SemanticToken::Primary, green);
    });
    app.update();
    let world = app.world();
    assert_eq!(world.get::<BackgroundColor>(primary).unwrap().0, green);
    assert_eq!(world.get::<BackgroundColor>(scrim).unwrap().0, blue);

    set_theme(&mut app, |theme| {
        theme.clear_color_overrides();
    });
    app.update();
    let world = app.world();
    assert_eq!(
        world.get::<BackgroundColor>(primary).unwrap().0,
        Md3ColorScheme::default_light().primary
    );
    assert_eq!(world.get::<BackgroundColor>(scrim).unwrap().0, Color::BLACK);
}

#[test]
fn continuous_contrast_value_overrides_the_preset_and_moves_the_cache() {
    // Flutter's `contrastLevel` is continuous (`color_scheme.dart:249-252`):
    // a set `contrast_value` wins over the preset enum, values clamp
    // onto -1..1, and the scheme cache key follows the effective
    // (quantised) value so the cached scheme tracks live changes.
    let mut theme = Md3Theme::default();
    theme.mode = ThemeMode::Light;
    assert_eq!(theme.contrast_value, None);
    assert_eq!(
        theme.effective_contrast_value(),
        ContrastLevel::Standard.value()
    );

    theme.set_contrast_value(Some(0.25));
    assert_eq!(theme.effective_contrast_value(), 0.25);
    assert_eq!(
        theme.color_scheme(),
        Md3ColorScheme::from_seed_with_contrast(
            theme.effective_seed_color(),
            false,
            0.25,
            SchemeVariant::TonalSpot
        )
    );

    // The enum setter clears the override again (single writer path).
    theme.set_contrast(ContrastLevel::High);
    assert_eq!(theme.contrast_value, None);
    assert_eq!(theme.effective_contrast_value(), 1.0);
    assert_eq!(
        theme.color_scheme(),
        Md3ColorScheme::from_seed(
            theme.effective_seed_color(),
            false,
            ContrastLevel::High,
            SchemeVariant::TonalSpot
        )
    );

    // Direct field writes still resolve through the effective value,
    // with clamping and NaN sanitisation.
    theme.contrast_value = Some(2.0);
    assert_eq!(theme.effective_contrast_value(), 1.0);
    theme.contrast_value = Some(f32::NAN);
    assert_eq!(theme.effective_contrast_value(), 0.0);

    // The shared cache regenerates exactly when the effective value
    // moves, and serves the preset scheme for an explicit preset value.
    let mut cache = Md3SchemeCache::new();
    let quarter = Md3Theme::default().with_contrast_value(Some(0.25));
    let quarter_scheme = cache.scheme(&quarter);
    assert_eq!(quarter_scheme, quarter.color_scheme());
    let explicit_standard = Md3Theme::default().with_contrast_value(Some(0.0));
    // An explicit continuous `0.0` selects generation from the baseline
    // seed — the generated scheme, not Flutter's fixed baseline
    // constants (`default_light`).
    assert_eq!(
        cache.scheme(&explicit_standard),
        Md3ColorScheme::from_seed(
            Color::srgb_u8(0x67, 0x50, 0xA4),
            false,
            ContrastLevel::Standard,
            SchemeVariant::TonalSpot,
        )
    );
    let low = Md3Theme::default().with_contrast_value(Some(-1.0));
    assert_eq!(
        cache.scheme(&low),
        Md3ColorScheme::from_seed(
            low.effective_seed_color(),
            false,
            ContrastLevel::Low,
            SchemeVariant::TonalSpot
        )
    );
    assert_ne!(cache.scheme(&low), quarter_scheme);
}

#[test]
fn reparenting_reresolves_theme_context_without_a_theme_change() {
    // Flutter re-resolves inherited themes when a subtree is reparented
    // (`theme.dart:136-138`); the sync gates on `Changed<ChildOf>` (and
    // removed parent links) now, so no theme/binding change is needed.
    let mut app = test_app();
    set_theme(&mut app, |theme| {
        theme.mode = ThemeMode::Light;
    });
    let shell = app.world_mut().spawn_empty().id();
    let dialog = app.world_mut().spawn(ThemeContext::Dialog).id();
    let label = app
        .world_mut()
        .spawn((
            ChildOf(shell),
            ThemeBackgroundColor::new(SemanticToken::Surface),
            BackgroundColor(Color::NONE),
        ))
        .id();
    app.update();

    let scheme = Md3ColorScheme::default_light();
    let background = |app: &App| {
        app.world()
            .get::<BackgroundColor>(label)
            .expect("label background")
            .0
    };
    assert_eq!(background(&app), scheme.surface);

    // Direct reparent into the dialog context: same frame, no theme edit.
    app.world_mut().entity_mut(label).insert(ChildOf(dialog));
    app.update();
    assert_eq!(
        background(&app),
        ThemeContext::Dialog.resolve(scheme, SemanticToken::Surface)
    );

    // Reparenting an ancestor re-resolves the whole moved subtree.
    let panel = app.world_mut().spawn(ChildOf(shell)).id();
    let inner = app
        .world_mut()
        .spawn((
            ChildOf(panel),
            ThemeBackgroundColor::new(SemanticToken::Surface),
            BackgroundColor(Color::NONE),
        ))
        .id();
    app.update();
    let inner_background = |app: &App| {
        app.world()
            .get::<BackgroundColor>(inner)
            .expect("inner background")
            .0
    };
    assert_eq!(inner_background(&app), scheme.surface);
    app.world_mut().entity_mut(panel).insert(ChildOf(dialog));
    app.update();
    assert_eq!(
        inner_background(&app),
        ThemeContext::Dialog.resolve(scheme, SemanticToken::Surface)
    );

    // Detaching back to the root (removed `ChildOf`) falls back to Shell.
    app.world_mut().entity_mut(panel).remove::<ChildOf>();
    app.update();
    assert_eq!(inner_background(&app), scheme.surface);
}

#[test]
fn icon_color_writes_text_color_and_the_text_binding_wins() {
    let mut app = test_app();
    set_theme(&mut app, |theme| {
        theme.mode = ThemeMode::Light;
    });
    let icon = app
        .world_mut()
        .spawn((
            ThemeIconColor::new(SemanticToken::Primary),
            TextColor(Color::NONE),
        ))
        .id();
    let both = app
        .world_mut()
        .spawn((
            ThemeIconColor::new(SemanticToken::Primary),
            ThemeTextColor::new(SemanticToken::OnSurface),
            TextColor(Color::NONE),
        ))
        .id();
    let bare_icon = app
        .world_mut()
        .spawn(ThemeIconColor::new(SemanticToken::Primary))
        .id();
    app.update();

    let light = Md3ColorScheme::default_light();
    let world = app.world();
    assert_eq!(
        world.get::<TextColor>(icon).expect("icon text").0,
        light.primary
    );
    assert_eq!(
        world.get::<TextColor>(both).expect("both text").0,
        light.on_surface
    );
    // No `TextColor` to write: the marker stays a pure marker.
    assert!(world.get::<TextColor>(bare_icon).is_none());

    // A theme switch repaints the icon through the same path.
    set_theme(&mut app, |theme| {
        theme.mode = ThemeMode::Dark;
    });
    app.update();
    let dark = Md3ColorScheme::default_dark();
    assert_eq!(
        app.world().get::<TextColor>(icon).expect("icon text").0,
        dark.primary
    );
}

#[test]
fn theme_transition_blends_bindings_then_settles_on_the_target_theme() {
    // `AnimatedTheme` parity: the 200 ms `fastOutSlowIn` blend
    // (`kThemeChangeDuration`, `material/constants.dart:39`) feeds the
    // colour sync; the target theme stays installed underneath.
    let mut app = test_app_with_step(Duration::from_millis(100));
    let light_theme = Md3Theme::default().with_mode(ThemeMode::Light);
    let dark_theme = Md3Theme::default().with_mode(ThemeMode::Dark);
    set_theme(&mut app, |theme| {
        *theme = light_theme.clone();
    });
    let label = app
        .world_mut()
        .spawn((
            ThemeBackgroundColor::new(SemanticToken::Primary),
            BackgroundColor(Color::NONE),
        ))
        .id();
    app.update();
    let light = light_theme.color_scheme();
    let dark = dark_theme.color_scheme();
    let background = |app: &App| {
        app.world()
            .get::<BackgroundColor>(label)
            .expect("label background")
            .0
    };
    assert_eq!(background(&app), light.primary);

    set_theme(&mut app, |theme| {
        *theme = dark_theme.clone();
    });
    app.world_mut()
        .insert_resource(Md3ThemeTransition::between_themes(
            &light_theme,
            &dark_theme,
        ));
    // Half the duration elapsed: `fastOutSlowIn` (the `Legacy` token,
    // `cubic-bezier(0.4, 0.0, 0.2, 1.0)`) at t = 0.5 of the scheme blend.
    app.update();
    let eased = EasingToken::Legacy.sample(0.5);
    assert_eq!(background(&app), light.lerp(dark, eased).primary);
    assert_ne!(background(&app), dark.primary);

    // Duration reached: the exact target scheme is published.
    app.update();
    assert_eq!(background(&app), dark.primary);
    // Next frame the override clears and the installed target theme
    // owns the binding again — no stale blend, no snap-back.
    app.update();
    assert_eq!(background(&app), dark.primary);
    assert_eq!(
        app.world()
            .get_resource::<Md3TransitionalScheme>()
            .expect("transitional scheme registered")
            .scheme(),
        None
    );
    app.update();
    assert_eq!(background(&app), dark.primary);

    // Host overrides applied after the transition reach the binding
    // through the normal theme path.
    let red = Color::srgb_u8(0xB0, 0x00, 0x00);
    set_theme(&mut app, |theme| {
        *theme = theme
            .clone()
            .with_color_override(SemanticToken::Primary, red);
    });
    app.update();
    assert_eq!(background(&app), red);
}

#[test]
fn reduced_motion_theme_transition_snaps_in_one_frame() {
    let mut app = test_app();
    let light_theme = Md3Theme::default().with_mode(ThemeMode::Light);
    let dark_theme = Md3Theme::default()
        .with_mode(ThemeMode::Dark)
        .with_reduced_motion(true);
    set_theme(&mut app, |theme| {
        *theme = light_theme.clone();
    });
    let label = app
        .world_mut()
        .spawn((
            ThemeBackgroundColor::new(SemanticToken::Primary),
            BackgroundColor(Color::NONE),
        ))
        .id();
    app.update();
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(label)
            .expect("label background")
            .0,
        light_theme.color_scheme().primary
    );

    set_theme(&mut app, |theme| {
        *theme = dark_theme.clone();
    });
    app.world_mut()
        .insert_resource(Md3ThemeTransition::between_themes(
            &light_theme,
            &dark_theme,
        ));
    app.update();
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(label)
            .expect("label background")
            .0,
        dark_theme.color_scheme().primary
    );
}
