use super::common::{current_theme, test_app};

use bevy::color::Color;
use bevy::ecs::hierarchy::ChildOf;

use bevy::ui::{BackgroundColor, BoxShadow};

use bevy_ui_material::{
    ElevationLevel, Md3Theme, SemanticToken, ThemeBackgroundColor, ThemeContext, ThemeElevation,
};

#[test]
fn theme_context_escalates_surface_roles_through_the_hierarchy() {
    let scheme = Md3Theme::default().color_scheme();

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
    assert_eq!(
        ThemeContext::Card.resolve(scheme, SemanticToken::Primary),
        scheme.primary,
        "non-surface roles never escalate"
    );

    let mut app = test_app();
    let shell = app
        .world_mut()
        .spawn((
            ThemeContext::Shell,
            ThemeBackgroundColor::new(SemanticToken::Surface),
            BackgroundColor(Color::NONE),
        ))
        .id();
    let card = app
        .world_mut()
        .spawn((
            ChildOf(shell),
            ThemeContext::Card,
            ThemeBackgroundColor::new(SemanticToken::Surface),
            BackgroundColor(Color::NONE),
        ))
        .id();
    let card_child = app
        .world_mut()
        .spawn((
            ChildOf(card),
            ThemeBackgroundColor::new(SemanticToken::SurfaceContainerLowest),
            BackgroundColor(Color::NONE),
        ))
        .id();
    let dialog = app
        .world_mut()
        .spawn((
            ChildOf(card),
            ThemeContext::Dialog,
            ThemeBackgroundColor::new(SemanticToken::Surface),
            BackgroundColor(Color::NONE),
        ))
        .id();
    let inherited = app
        .world_mut()
        .spawn((
            ChildOf(dialog),
            ThemeBackgroundColor::new(SemanticToken::Surface),
            BackgroundColor(Color::NONE),
        ))
        .id();
    app.update();

    let background = |entity| {
        app.world()
            .get::<BackgroundColor>(entity)
            .expect("synced background")
            .0
    };
    assert_eq!(background(shell), scheme.surface);
    assert_eq!(background(card), scheme.surface_container_high);
    assert_eq!(background(card_child), scheme.surface_container_high);
    assert_eq!(background(dialog), scheme.surface_container_highest);
    assert_eq!(background(inherited), scheme.surface_container_highest);
}

#[test]
fn elevation_tokens_sync_to_box_shadows_after_an_update() {
    let mut app = test_app();
    let mut entities = Vec::new();
    for level in ElevationLevel::ALL {
        entities.push((
            app.world_mut().spawn(ThemeElevation::new(level)).id(),
            level,
        ));
    }
    // The first update queues the shadow inserts; the second one observes them.
    app.update();
    app.update();

    let scheme = current_theme(&app).color_scheme();
    let shadow_color = scheme.color(SemanticToken::Shadow);
    for (entity, level) in entities {
        let shadow = app.world().get::<BoxShadow>(entity);
        if level == ElevationLevel::Level0 {
            assert!(
                shadow.is_none(),
                "level 0 must not attach a BoxShadow component"
            );
        } else {
            let shadow = shadow.expect("raised levels receive a shadow");
            // Every raised level paints Flutter's three `kElevationToShadow`
            // layers (umbra / penumbra / ambient); the exact tokens are
            // pinned in the `foundations::elevation` unit tests.
            assert_eq!(*shadow, level.box_shadow(shadow_color), "{level:?}");
            assert_eq!(shadow.0.len(), 3, "{level:?}");
        }
    }
}
