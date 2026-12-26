use super::common::{current_theme, test_app};

use bevy::color::Color;
use bevy::ecs::hierarchy::ChildOf;

use bevy::ui::{BackgroundColor, BoxShadow};

use bevy_ui_material::{
    ElevationLevel, Md3Theme, SemanticToken, ThemeBackgroundColor, ThemeContext, ThemeElevation,
    ThemeElevationBoxShadowTable,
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
            // Every raised level paints Flutter's `drawShadow` pair
            // (ambient + spot); the exact geometry is pinned in the
            // `foundations::elevation` unit tests.
            assert_eq!(*shadow, level.box_shadow(shadow_color), "{level:?}");
            assert_eq!(shadow.0.len(), 2, "{level:?}");
        }
    }
}

#[test]
fn table_marker_selects_the_k_elevation_shadow_model() {
    // Flutter paints most elevations with `drawShadow`, but the
    // DropdownButton menu and switch thumb from the `kElevationToShadow`
    // BoxShadow table. The sync must keep the two models apart at the
    // same height: 3 dp unmarked is ambient + spot (2 layers, spot at
    // y≈3.90); marked it is the converted table (3 layers, umbra at
    // y=3).
    let mut app = test_app();
    let plain = app
        .world_mut()
        .spawn(ThemeElevation::new(ElevationLevel::Level2))
        .id();
    let table = app
        .world_mut()
        .spawn((
            ThemeElevation::new(ElevationLevel::Level2),
            ThemeElevationBoxShadowTable,
        ))
        .id();
    app.update();
    app.update();

    let scheme = current_theme(&app).color_scheme();
    let shadow_color = scheme.color(SemanticToken::Shadow);
    let plain_shadow = app.world().get::<BoxShadow>(plain).expect("plain shadow");
    assert_eq!(
        *plain_shadow,
        ElevationLevel::Level2.box_shadow(shadow_color),
        "unmarked elevation paints drawShadow"
    );
    assert_eq!(plain_shadow.0.len(), 2);
    let table_shadow = app.world().get::<BoxShadow>(table).expect("table shadow");
    assert_eq!(
        *table_shadow,
        ElevationLevel::box_shadow_table_at_dp(3.0, shadow_color),
        "marked elevation paints the kElevationToShadow table"
    );
    assert_eq!(table_shadow.0.len(), 3);
    assert_eq!(table_shadow.0[0].y_offset, bevy::ui::Val::Px(3.0));
}
