//! Regression tests for issue #56: the Cupertino icon syncs must not
//! mark `Text`/`TextFont` as changed when the resolved value is
//! already in place.
//!
//! Passing `&mut Text`/`&mut TextFont` to a helper marks the component
//! before the helper compares anything, so every pass marked all icons.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::float_cmp)]

use bevy::app::{App, Last};
use bevy::asset::Handle;
use bevy::color::Color;
use bevy::ecs::query::{Changed, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontSource, FontVariationTag, FontVariations, TextFont};
use bevy_ui_cupertino::{
    CupertinoBrightness, CupertinoColors, CupertinoFoundationsPlugin, CupertinoIcon,
    CupertinoIconColor, CupertinoIconFontOverride, CupertinoIconGlyph, CupertinoIconRegistry,
    CupertinoIconSemanticLabel, CupertinoIconThemeBinding, CupertinoIconThemeData,
    CupertinoTextDirection, CupertinoThemeData,
};

/// Per-frame `Changed` counts for icon glyphs, filled by the probe
/// running in `Last` (after `Update` and `PostUpdate` writers).
#[derive(Resource, Default)]
struct IdleCounts {
    per_frame: Vec<(usize, usize)>,
}

fn probe_idle_changes(
    texts: Query<(), (With<CupertinoIconGlyph>, Changed<Text>)>,
    fonts: Query<(), (With<CupertinoIconGlyph>, Changed<TextFont>)>,
    mut counts: ResMut<IdleCounts>,
) {
    counts
        .per_frame
        .push((texts.iter().count(), fonts.iter().count()));
}

fn app_with_font_override() -> (App, Handle<Font>) {
    let mut app = App::new();
    app.add_plugins(CupertinoFoundationsPlugin);
    let handle: Handle<Font> = Handle::default();
    app.insert_resource(CupertinoIconFontOverride(handle.clone()));
    app.insert_resource(IdleCounts::default());
    app.add_systems(Last, probe_idle_changes);
    (app, handle)
}

fn spawn_icon(app: &mut App, icon: CupertinoIcon) -> Entity {
    app.world_mut()
        .spawn((
            CupertinoIconGlyph(icon),
            Text::new(icon.glyph()),
            TextFont::default(),
        ))
        .id()
}

fn text_of(app: &App, entity: Entity) -> String {
    app.world()
        .get::<Text>(entity)
        .map_or_else(String::new, |text| text.0.clone())
}

#[test]
fn idle_frames_do_not_mark_icon_text_or_font_changed() {
    let (mut app, handle) = app_with_font_override();
    let search = spawn_icon(&mut app, CupertinoIcon::Search);
    // Labelled icon: exercises the semantics-label write path.
    let home = app
        .world_mut()
        .spawn((
            CupertinoIconGlyph(CupertinoIcon::Home),
            Text::new(CupertinoIcon::Home.glyph()),
            TextFont::default(),
            CupertinoIconSemanticLabel("Home"),
        ))
        .id();
    // Theme-bound icon: exercises the icon-theme sync on the same
    // entities (shared icon spawns carry this binding).
    let star = app
        .world_mut()
        .spawn((
            CupertinoIconGlyph(CupertinoIcon::Star),
            CupertinoIconThemeBinding::new(None, 20.0, None),
            Text::new(CupertinoIcon::Star.glyph()),
            TextFont::default(),
            CupertinoIconColor(CupertinoColors::ACTIVE_BLUE),
            TextColor(Color::WHITE),
        ))
        .id();

    // Let every spawn-time write (glyph copy, font stamp, label node,
    // theme size/colour) settle, then watch idle frames only.
    for _ in 0..6 {
        app.update();
    }
    app.world_mut()
        .resource_mut::<IdleCounts>()
        .per_frame
        .clear();
    for _ in 0..6 {
        app.update();
    }

    let per_frame = app.world().resource::<IdleCounts>().per_frame.clone();
    assert_eq!(per_frame.len(), 6, "probe must run once per idle frame");
    for (frame, &(text_changes, font_changes)) in per_frame.iter().enumerate() {
        assert_eq!(
            (text_changes, font_changes),
            (0, 0),
            "idle frame {frame} marked icon Text/TextFont changed \
             (text: {text_changes}, font: {font_changes})"
        );
    }

    // Settled values are still the resolved ones.
    assert_eq!(text_of(&app, search), CupertinoIcon::Search.glyph());
    assert_eq!(text_of(&app, home), CupertinoIcon::Home.glyph());
    assert_eq!(text_of(&app, star), CupertinoIcon::Star.glyph());
    let target = FontSource::Handle(handle);
    for entity in [search, home, star] {
        assert!(
            app.world()
                .get::<TextFont>(entity)
                .is_some_and(|font| font.font == target),
            "settled icon {entity:?} must keep the icon font"
        );
    }
}

fn last_probe(app: &App) -> (usize, usize) {
    app.world()
        .resource::<IdleCounts>()
        .per_frame
        .last()
        .copied()
        .unwrap_or((usize::MAX, usize::MAX))
}

fn clear_probe(app: &mut App) {
    app.world_mut()
        .resource_mut::<IdleCounts>()
        .per_frame
        .clear();
}

/// A full pass dues every icon (a registry or theme edit), but icons
/// whose resolved glyph/font did not change must not be marked:
/// handing `&mut Text`/`&mut TextFont` to the helpers marked all of
/// them on every such pass, which is how the gallery probe saw
/// `Changed<Text>`/`Changed<TextFont>` on settled glyphs.
#[test]
fn full_pass_with_unchanged_resolved_values_marks_nothing() {
    let (mut app, _handle) = app_with_font_override();
    let search = spawn_icon(&mut app, CupertinoIcon::Search);
    let home = spawn_icon(&mut app, CupertinoIcon::Home);
    for _ in 0..5 {
        app.update();
    }

    // Registry edit for an icon that is not spawned: dues the full
    // passes in both systems, resolves to the same values here.
    clear_probe(&mut app);
    app.world_mut()
        .resource_mut::<CupertinoIconRegistry>()
        .set_override(CupertinoIcon::Bell, "BELL");
    app.update();
    assert_eq!(
        last_probe(&app),
        (0, 0),
        "registry full pass must not mark unchanged icon Text/TextFont"
    );
    assert_eq!(text_of(&app, search), CupertinoIcon::Search.glyph());
    assert_eq!(text_of(&app, home), CupertinoIcon::Home.glyph());

    // Theme edit that leaves glyph and variable-font axes unchanged.
    clear_probe(&mut app);
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .brightness = Some(CupertinoBrightness::Dark);
    app.update();
    assert_eq!(
        last_probe(&app),
        (0, 0),
        "theme full pass must not mark unchanged icon Text/TextFont"
    );
}

/// Row pass: restoring one overwritten glyph writes that `Text`
/// (a real change) but must not mark its `TextFont`, whose value
/// never changed.
#[test]
fn text_overwrite_restore_does_not_mark_font_changed() {
    let (mut app, _handle) = app_with_font_override();
    let search = spawn_icon(&mut app, CupertinoIcon::Search);
    let _home = spawn_icon(&mut app, CupertinoIcon::Home);
    for _ in 0..5 {
        app.update();
    }

    clear_probe(&mut app);
    app.world_mut()
        .get_mut::<Text>(search)
        .expect("icon text")
        .0 = "junk".to_owned();
    app.update();
    assert_eq!(text_of(&app, search), CupertinoIcon::Search.glyph());
    assert_eq!(
        last_probe(&app),
        (1, 0),
        "restoring the overwritten glyph marks its Text only"
    );

    // And the following frame is fully idle again.
    app.update();
    assert_eq!(last_probe(&app), (0, 0));
}

/// The icon-theme sync shares the same `&mut`-helper pattern on the
/// same entities: a binding edit that resolves to the same size,
/// axes, and colours must not mark `TextFont`, while a real size
/// edit still lands in the same frame.
#[test]
fn equivalent_binding_change_marks_nothing_and_size_change_lands() {
    let (mut app, _handle) = app_with_font_override();
    let star = app
        .world_mut()
        .spawn((
            CupertinoIconGlyph(CupertinoIcon::Star),
            CupertinoIconThemeBinding::new(None, 20.0, None),
            Text::new(CupertinoIcon::Star.glyph()),
            TextFont::default(),
            CupertinoIconColor(CupertinoColors::ACTIVE_BLUE),
            TextColor(Color::WHITE),
        ))
        .id();
    for _ in 0..5 {
        app.update();
    }

    clear_probe(&mut app);
    app.world_mut()
        .get_mut::<CupertinoIconThemeBinding>(star)
        .expect("icon binding")
        .explicit_size = Some(20.0);
    app.update();
    assert_eq!(
        last_probe(&app),
        (0, 0),
        "equivalent binding edit must not mark icon Text/TextFont"
    );

    app.world_mut()
        .get_mut::<CupertinoIconThemeBinding>(star)
        .expect("icon binding")
        .explicit_size = Some(26.0);
    app.update();
    assert_eq!(
        app.world()
            .get::<TextFont>(star)
            .expect("star font")
            .font_size,
        FontSize::Px(26.0),
        "explicit size must land the same frame"
    );
}

#[test]
fn runtime_swap_text_overwrite_and_font_overwrite_land_same_frame() {
    let (mut app, handle) = app_with_font_override();
    let entity = spawn_icon(&mut app, CupertinoIcon::Search);
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(text_of(&app, entity), CupertinoIcon::Search.glyph());

    // Icon swapped at runtime: one update re-resolves the glyph.
    app.world_mut()
        .get_mut::<CupertinoIconGlyph>(entity)
        .expect("icon glyph")
        .0 = CupertinoIcon::Home;
    app.update();
    assert_eq!(text_of(&app, entity), CupertinoIcon::Home.glyph());

    // App overwrites the text: one update restores the glyph.
    app.world_mut()
        .get_mut::<Text>(entity)
        .expect("icon text")
        .0 = "junk".to_owned();
    app.update();
    assert_eq!(text_of(&app, entity), CupertinoIcon::Home.glyph());

    // App overwrites the font: one update re-stamps the icon font.
    app.world_mut()
        .get_mut::<TextFont>(entity)
        .expect("icon font")
        .font = FontSource::default();
    app.update();
    assert!(
        app.world()
            .get::<TextFont>(entity)
            .is_some_and(|font| font.font == FontSource::Handle(handle.clone())),
        "ambient font overwrite must be re-stamped within the frame"
    );
}

#[test]
fn late_font_override_stamps_same_frame() {
    let mut app = App::new();
    app.add_plugins(CupertinoFoundationsPlugin);
    let entity = spawn_icon(&mut app, CupertinoIcon::Search);
    for _ in 0..4 {
        app.update();
    }
    assert!(
        app.world()
            .get::<TextFont>(entity)
            .is_some_and(|font| font.font == FontSource::default()),
        "no override yet: ambient font stands"
    );

    // The font finishes loading / the override arrives later.
    let handle: Handle<Font> = Handle::default();
    app.insert_resource(CupertinoIconFontOverride(handle.clone()));
    app.update();
    assert!(
        app.world()
            .get::<TextFont>(entity)
            .is_some_and(|font| font.font == FontSource::Handle(handle)),
        "late font override must stamp within the frame"
    );
}

#[test]
fn theme_direction_registry_override_and_variations_land_same_frame() {
    let (mut app, _handle) = app_with_font_override();
    let back = spawn_icon(&mut app, CupertinoIcon::Back);
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(text_of(&app, back), CupertinoIcon::Back.glyph());

    // Global RTL: the matchTextDirection glyph mirrors in one frame.
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = CupertinoTextDirection::Rtl;
    app.update();
    assert_eq!(text_of(&app, back), CupertinoIcon::Forward.glyph());

    // A glyph override registered later wins over the mirror.
    app.world_mut()
        .resource_mut::<CupertinoIconRegistry>()
        .set_override(CupertinoIcon::Back, "B");
    app.update();
    assert_eq!(text_of(&app, back), "B");

    // Clearing the override and returning to LTR restores the glyph.
    assert!(
        app.world_mut()
            .resource_mut::<CupertinoIconRegistry>()
            .clear_override(CupertinoIcon::Back)
            .is_some()
    );
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = CupertinoTextDirection::Ltr;
    app.update();
    assert_eq!(text_of(&app, back), CupertinoIcon::Back.glyph());

    // An icon-theme edit re-resolves the variable-font axes live.
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .icon_theme = CupertinoIconThemeData::default().with_fill(1.0);
    app.update();
    assert_eq!(
        app.world()
            .get::<TextFont>(back)
            .expect("back font")
            .font_variations,
        FontVariations::builder()
            .set(FontVariationTag::new(b"FILL"), 1.0)
            .build()
    );
}
