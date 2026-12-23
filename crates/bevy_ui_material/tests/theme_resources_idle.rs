//! Regression tests for issues #47, #48, and #49: the bridges between the
//! theme, the media query, and the foundation resources, and the typography
//! sync, must not mark anything as changed on idle frames.
//!
//! Systems use these change marks to skip work, and Bevy uses the ones on
//! text components to decide which texts have to be shaped again.

#![allow(clippy::expect_used)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;
use common::{spawn_ui, test_app};

use bevy::app::{App, Last};
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Changed, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::text::{FontSize, LetterSpacing, LineHeight, TextFont};
use bevy::ui::widget::Text;
use bevy_ui_foundation::{
    MediaQueryData, SafeAreaInsets, UiMotionConfig, ViewInsets, ViewPaddingInsets,
};
use bevy_ui_material::Md3Theme;
use bevy_ui_material::foundations::breakpoints::Md3ViewportContext;
use bevy_ui_material::foundations::typography::{ThemeTypography, TypeScaleToken};

/// What the most recent frame marked as changed.
#[derive(Resource, Default, Debug, PartialEq, Eq)]
struct Changes(Vec<&'static str>);

/// Records the changed resources in `Last`.
fn probe_resources(
    theme: Res<Md3Theme>,
    motion: Res<UiMotionConfig>,
    media: Res<MediaQueryData>,
    viewport: Res<Md3ViewportContext>,
    safe_area: Res<SafeAreaInsets>,
    view_padding: Res<ViewPaddingInsets>,
    view_insets: Res<ViewInsets>,
    mut changes: ResMut<Changes>,
) {
    changes.0 = [
        ("Md3Theme", theme.is_changed()),
        ("UiMotionConfig", motion.is_changed()),
        ("MediaQueryData", media.is_changed()),
        ("Md3ViewportContext", viewport.is_changed()),
        ("SafeAreaInsets", safe_area.is_changed()),
        ("ViewPaddingInsets", view_padding.is_changed()),
        ("ViewInsets", view_insets.is_changed()),
    ]
    .into_iter()
    .filter_map(|(name, changed)| changed.then_some(name))
    .collect();
}

/// Records the changed components of themed texts in `Last`.
fn probe_texts(
    fonts: Query<(), (With<ThemeTypography>, Changed<TextFont>)>,
    line_heights: Query<(), (With<ThemeTypography>, Changed<LineHeight>)>,
    spacings: Query<(), (With<ThemeTypography>, Changed<LetterSpacing>)>,
    mut changes: ResMut<Changes>,
) {
    changes.0 = [
        ("TextFont", !fonts.is_empty()),
        ("LineHeight", !line_heights.is_empty()),
        ("LetterSpacing", !spacings.is_empty()),
    ]
    .into_iter()
    .filter_map(|(name, changed)| changed.then_some(name))
    .collect();
}

/// Runs a few frames so that spawn-time writes settle.
fn settle(app: &mut App) {
    for _ in 0..4 {
        app.update();
    }
}

/// Runs idle frames and asserts that none of them marked anything.
fn assert_idle(app: &mut App, context: &str) {
    for _ in 0..3 {
        app.update();
        assert_eq!(
            *app.world().resource::<Changes>(),
            Changes::default(),
            "{context}"
        );
    }
}

#[test]
fn idle_frames_do_not_mark_theme_or_media_resources_as_changed() {
    let mut app = test_app();
    app.init_resource::<SafeAreaInsets>()
        .init_resource::<ViewPaddingInsets>()
        .init_resource::<ViewInsets>()
        .init_resource::<Changes>()
        .add_systems(Last, probe_resources);
    settle(&mut app);
    assert_idle(&mut app, "after startup");

    // A real change still reaches the other side, and then settles again.
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    app.world_mut()
        .resource_mut::<ViewPaddingInsets>()
        .set(24.0, 0.0, 0.0, 0.0);
    settle(&mut app);
    let world = app.world();
    assert!(world.resource::<UiMotionConfig>().reduced_motion);
    for top in [
        world.resource::<MediaQueryData>().view_padding.top,
        world.resource::<Md3ViewportContext>().view_padding.top,
        world.resource::<SafeAreaInsets>().top,
    ] {
        assert!((top - 24.0).abs() < f32::EPSILON, "top inset: {top}");
    }
    assert_idle(&mut app, "after a theme and inset change");
}

#[test]
fn idle_frames_do_not_mark_themed_texts_as_changed() {
    let mut app = test_app();
    app.init_resource::<Changes>()
        .add_systems(Last, probe_texts);
    let label: Entity = spawn_ui(&mut app, |parent, _theme| {
        parent
            .spawn((
                Text::new("Label"),
                ThemeTypography::new(TypeScaleToken::BodyMedium),
            ))
            .id()
    });
    settle(&mut app);
    assert_idle(&mut app, "after spawn");

    // A new type scale still reaches the text.
    app.world_mut()
        .entity_mut(label)
        .insert(ThemeTypography::new(TypeScaleToken::DisplayLarge));
    settle(&mut app);
    let font = app.world().get::<TextFont>(label).expect("label font");
    assert_eq!(font.font_size, FontSize::Px(57.0));
    assert_idle(&mut app, "after a type scale change");
}
