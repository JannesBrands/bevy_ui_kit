//! Typography parity with the Flutter gallery.
//!
//! The Flutter reference renders every `TextTheme` style with its size, weight,
//! and `letterSpacing` (see `material_ui-1.12.0/lib/src/text_theme.dart` and
//! `typography_defaults_m3.g.dart`). These tests pin the crate's token table to
//! that table and exercise the systems that push the values into Bevy's
//! `TextFont`/`LetterSpacing` components.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(clippy::unwrap_used)]

use std::assert_matches;

use bevy::asset::Assets;
use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontSource, FontWeight, LetterSpacing, LineHeight, TextFont};

use bevy_ui_material::Md3IconId;
use bevy_ui_material::components::actions::Md3ButtonIcon;
use bevy_ui_material::core::assets::apply_md3_font_overrides_system;
use bevy_ui_material::core::assets::{
    FontRole, Md3FontRegistry, Md3IconFontOverride, Md3TextFontOverride,
};
use bevy_ui_material::foundations::theme::Md3Theme;
use bevy_ui_material::foundations::typography::{
    ThemeTextScaleClamp, ThemeTypography, ThemeTypographyStyle, TypeScaleToken,
    sync_theme_typography_system,
};

/// `(size, weight, letterSpacing, lineHeight)` of the fifteen 2021 M3 styles,
/// straight from `typography_defaults_m3.g.dart` (`_M3Typography.englishLike`).
const FLUTTER_TEXT_THEME: [(f32, u16, f32, f32); 15] = [
    (57.0, 400, -0.25, 64.0), // displayLarge
    (45.0, 400, 0.0, 52.0),   // displayMedium
    (36.0, 400, 0.0, 44.0),   // displaySmall
    (32.0, 400, 0.0, 40.0),   // headlineLarge
    (28.0, 400, 0.0, 36.0),   // headlineMedium
    (24.0, 400, 0.0, 32.0),   // headlineSmall
    (22.0, 400, 0.0, 28.0),   // titleLarge
    (16.0, 500, 0.15, 24.0),  // titleMedium
    (14.0, 500, 0.1, 20.0),   // titleSmall
    (16.0, 400, 0.5, 24.0),   // bodyLarge
    (14.0, 400, 0.25, 20.0),  // bodyMedium
    (12.0, 400, 0.4, 16.0),   // bodySmall
    (14.0, 500, 0.1, 20.0),   // labelLarge
    (12.0, 500, 0.5, 16.0),   // labelMedium
    (11.0, 500, 0.5, 16.0),   // labelSmall
];

const fn baseline_tokens() -> [TypeScaleToken; 15] {
    [
        TypeScaleToken::DisplayLarge,
        TypeScaleToken::DisplayMedium,
        TypeScaleToken::DisplaySmall,
        TypeScaleToken::HeadlineLarge,
        TypeScaleToken::HeadlineMedium,
        TypeScaleToken::HeadlineSmall,
        TypeScaleToken::TitleLarge,
        TypeScaleToken::TitleMedium,
        TypeScaleToken::TitleSmall,
        TypeScaleToken::BodyLarge,
        TypeScaleToken::BodyMedium,
        TypeScaleToken::BodySmall,
        TypeScaleToken::LabelLarge,
        TypeScaleToken::LabelMedium,
        TypeScaleToken::LabelSmall,
    ]
}

#[test]
fn baseline_scale_matches_the_flutter_text_theme() {
    for (token, (size, weight, tracking, line_height)) in
        baseline_tokens().into_iter().zip(FLUTTER_TEXT_THEME)
    {
        let style = token.style();
        assert_eq!(style.size_sp, size, "{token:?} size");
        assert_eq!(style.weight, weight, "{token:?} weight");
        assert_eq!(style.tracking_sp, tracking, "{token:?} tracking");
        assert_eq!(style.line_height_sp, line_height, "{token:?} line height");
    }
}

fn font_handles() -> (Handle<Font>, Handle<Font>, Handle<Font>) {
    let mut fonts = Assets::<Font>::default();
    let text = fonts.add(Font::from_bytes(Vec::new()));
    let icon = fonts.add(Font::from_bytes(Vec::new()));
    let other = fonts.add(Font::from_bytes(Vec::new()));
    (text, icon, other)
}

/// Builds an app that only runs the font override system.
fn font_override_app(text: Handle<Font>, icon: Handle<Font>) -> App {
    let mut app = App::new();
    app.insert_resource(Md3TextFontOverride::new(text))
        .insert_resource(Md3IconFontOverride::new(icon))
        .add_systems(Update, apply_md3_font_overrides_system);
    app
}

#[test]
fn every_text_node_gets_the_override_font_after_one_update() {
    let (text, icon, other) = font_handles();
    let mut app = font_override_app(text.clone(), icon.clone());

    let plain = app
        .world_mut()
        .spawn((Text::new("plain"), TextFont::default()))
        .id();
    // Text nodes may arrive with a font from `Md3FontRegistry` or a widget;
    // the override replaces those too so no node keeps a stray face.
    let explicit = app
        .world_mut()
        .spawn((
            Text::new("explicit"),
            TextFont {
                font: FontSource::Handle(other),
                ..TextFont::default()
            },
        ))
        .id();
    let glyph = app
        .world_mut()
        .spawn((
            Md3ButtonIcon {
                icon: Md3IconId::Check,
            },
            Text::new("\u{e876}"),
            TextFont::default(),
        ))
        .id();

    app.update();

    let text_target = FontSource::Handle(text);
    let icon_target = FontSource::Handle(icon);
    let world = app.world_mut();

    assert_eq!(world.get::<TextFont>(plain).unwrap().font, text_target);
    assert_eq!(world.get::<TextFont>(explicit).unwrap().font, text_target);
    assert_eq!(world.get::<TextFont>(glyph).unwrap().font, icon_target);

    let mut query = world.query::<&TextFont>();
    assert!(
        query
            .iter(world)
            .all(|font| font.font != FontSource::default()),
        "no text node may fall back to Bevy's default font"
    );
}

/// Builds an app that only runs the typography sync system.
fn typography_app() -> App {
    let mut app = App::new();
    app.init_resource::<Md3Theme>()
        .add_systems(Update, sync_theme_typography_system);
    app
}

#[test]
fn typography_binding_writes_weight_and_tracking() {
    let mut app = typography_app();

    let bound = app
        .world_mut()
        .spawn((
            Text::new("Bound"),
            TextFont::default(),
            LetterSpacing::default(),
            ThemeTypography::new(TypeScaleToken::TitleMedium),
        ))
        .id();

    // Widget roots carry the binding; the rendered text is their child.
    let button = app
        .world_mut()
        .spawn(ThemeTypography::new(TypeScaleToken::LabelLarge))
        .id();
    let label = app
        .world_mut()
        .spawn((
            Text::new("Save"),
            TextFont::default(),
            LetterSpacing::default(),
            ChildOf(button),
        ))
        .id();

    app.update();

    let world = app.world();
    let bound_font = world.get::<TextFont>(bound).unwrap();
    assert_eq!(bound_font.weight, FontWeight(500));
    assert_eq!(
        world.get::<LetterSpacing>(bound).unwrap(),
        &LetterSpacing::Px(0.15)
    );

    let label_font = world.get::<TextFont>(label).unwrap();
    assert_eq!(label_font.weight, FontWeight(500));
    assert_eq!(
        world.get::<LetterSpacing>(label).unwrap(),
        &LetterSpacing::Px(0.1)
    );
}

#[test]
fn label_medium_override_syncs_the_dart_gallery_pill_style() {
    // The Flutter gallery's control-bar pills carry an explicit text style
    // (`_pillLabelStyle`: 12 sp, height 16/12, letterSpacing 0.5, w500) rather
    // than the expressive `Small` button default `labelLarge` (14 sp, 0.1
    // tracking). Those values are exactly the `labelMedium` token
    // (`typography_defaults_m3.g.dart` `labelMedium`), so a gallery pill
    // rebinds its button root to `LabelMedium` and the sync must push size,
    // weight, tracking, and line height onto the label child.
    let style = TypeScaleToken::LabelMedium.style();
    assert_eq!(style.size_sp, 12.0);
    assert_eq!(style.weight, 500);
    assert_eq!(style.tracking_sp, 0.5);
    assert_eq!(style.line_height_sp, 16.0);

    let mut app = typography_app();
    let pill = app
        .world_mut()
        .spawn(ThemeTypography::new(TypeScaleToken::LabelMedium))
        .id();
    let label = app
        .world_mut()
        .spawn((
            Text::new("\u{25cf} Material 3"),
            TextFont::default(),
            LetterSpacing::default(),
            ChildOf(pill),
        ))
        .id();

    app.update();

    let world = app.world();
    let label_font = world.get::<TextFont>(label).unwrap();
    assert_matches!(
        label_font.font_size,
        FontSize::Px(px) if (px - 12.0).abs() < 1.0e-4
    );
    assert_eq!(label_font.weight, FontWeight(500));
    assert_eq!(
        world.get::<LetterSpacing>(label).unwrap(),
        &LetterSpacing::Px(0.5)
    );
    assert_eq!(
        *world.get::<LineHeight>(label).unwrap(),
        LineHeight::RelativeToFont(16.0 / 12.0)
    );
}

#[test]
fn typography_sync_tracks_runtime_text_scale_and_line_height() {
    let mut app = typography_app();
    let bound = app
        .world_mut()
        .spawn((
            Text::new("Scaled"),
            TextFont::default(),
            LetterSpacing::default(),
            ThemeTypography::new(TypeScaleToken::BodyMedium),
        ))
        .id();

    app.update();

    let world = app.world();
    assert_matches!(
        world.get::<TextFont>(bound).unwrap().font_size,
        FontSize::Px(px) if (px - 14.0).abs() < 1.0e-4
    );
    assert_eq!(
        *world.get::<LineHeight>(bound).unwrap(),
        LineHeight::RelativeToFont(20.0 / 14.0)
    );

    // A runtime text-scale change re-resolves size and line height, not just
    // weight and tracking.
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_text_scale(2.0);
    app.update();

    let world = app.world();
    assert_matches!(
        world.get::<TextFont>(bound).unwrap().font_size,
        FontSize::Px(px) if (px - 28.0).abs() < 1.0e-4
    );
    // The ratio form is scale-independent: Bevy derives the pixel
    // height from the scaled font size (28px here, so 40px effective).
    assert_eq!(
        *world.get::<LineHeight>(bound).unwrap(),
        LineHeight::RelativeToFont(20.0 / 14.0)
    );
    assert_eq!(
        world.get::<TextFont>(bound).unwrap().weight,
        FontWeight(400)
    );
    // Flutter scales only `fontSize` through the text scaler
    // (`text_style.dart:1424`); `bodyMedium` tracking stays at its
    // unscaled `0.25` even at a text scale of `2.0`.
    assert_eq!(
        world.get::<LetterSpacing>(bound).unwrap(),
        &LetterSpacing::Px(0.25)
    );
}

#[test]
fn typography_sync_leaves_icon_glyphs_untouched() {
    let mut app = typography_app();

    let button = app
        .world_mut()
        .spawn(ThemeTypography::new(TypeScaleToken::LabelLarge))
        .id();
    let glyph = app
        .world_mut()
        .spawn((
            Md3ButtonIcon {
                icon: Md3IconId::Check,
            },
            Text::new("\u{e876}"),
            TextFont::default(),
            LetterSpacing::default(),
            ChildOf(button),
        ))
        .id();

    app.update();

    let world = app.world();
    // The Material Symbols face has a weight axis; a `w500` label binding must
    // not thicken the glyph.
    assert_eq!(
        world.get::<TextFont>(glyph).unwrap().weight,
        FontWeight(400)
    );
    assert_eq!(
        world.get::<LetterSpacing>(glyph).unwrap(),
        &LetterSpacing::Px(0.0)
    );
}

#[test]
fn md3_plugin_registers_the_font_and_typography_systems() {
    let (text, icon, _) = font_handles();
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(bevy_ui_material::Md3Plugin)
        .insert_resource(Md3TextFontOverride::new(text.clone()))
        .insert_resource(Md3IconFontOverride::new(icon));

    let bound = app
        .world_mut()
        .spawn((
            Text::new("Label"),
            TextFont::default(),
            LetterSpacing::default(),
            ThemeTypography::new(TypeScaleToken::LabelLarge),
        ))
        .id();
    let plain = app
        .world_mut()
        .spawn((Text::new("Section title"), TextFont::default()))
        .id();

    app.update();

    let world = app.world();
    let text_target = FontSource::Handle(text);
    assert_eq!(world.get::<TextFont>(plain).unwrap().font, text_target);
    let bound_font = world.get::<TextFont>(bound).unwrap();
    assert_eq!(bound_font.font, text_target);
    assert_eq!(bound_font.weight, FontWeight(500));
    assert_eq!(
        world.get::<LetterSpacing>(bound).unwrap(),
        &LetterSpacing::Px(0.1)
    );
}

#[test]
fn font_registry_handle_propagates_by_role_and_empty_registry_keeps_host_font() {
    // Flutter resolves each `TextTheme` style's `fontFamily`/`fontWeight`
    // pair to a concrete face (`typography.dart:2097-2111`); here the
    // `Md3FontRegistry` is that resolution table, keyed by the style's
    // `font_role` and weight. Without a registry handle the sync must
    // leave a host-custom font on the bound text untouched.
    let (plain_handle, brand_handle, host_handle) = font_handles();
    let mut app = typography_app();

    let bound_plain = app
        .world_mut()
        .spawn((
            Text::new("Plain"),
            TextFont {
                font: FontSource::Handle(host_handle.clone()),
                ..TextFont::default()
            },
            LetterSpacing::default(),
            ThemeTypography::new(TypeScaleToken::BodyMedium),
        ))
        .id();
    let bound_brand = app
        .world_mut()
        .spawn((
            Text::new("Brand"),
            TextFont {
                font: FontSource::Handle(host_handle.clone()),
                ..TextFont::default()
            },
            LetterSpacing::default(),
            ThemeTypography::new(TypeScaleToken::DisplayLarge),
        ))
        .id();
    let unbound = app
        .world_mut()
        .spawn((
            Text::new("Unbound"),
            TextFont {
                font: FontSource::Handle(host_handle.clone()),
                ..TextFont::default()
            },
        ))
        .id();

    // No registry resource at all: the `Option<Res<..>>` path leaves
    // every font source alone.
    app.update();
    let host_source = FontSource::Handle(host_handle);
    assert_eq!(
        app.world().get::<TextFont>(bound_plain).unwrap().font,
        host_source
    );

    // An empty registry (handles are `None`) likewise keeps host fonts.
    app.insert_resource(Md3FontRegistry::new());
    app.update();
    assert_eq!(
        app.world().get::<TextFont>(bound_plain).unwrap().font,
        host_source
    );
    assert_eq!(
        app.world().get::<TextFont>(bound_brand).unwrap().font,
        host_source
    );

    // Registering per-role handles propagates them to bound texts only.
    {
        let mut registry = app.world_mut().resource_mut::<Md3FontRegistry>();
        registry.set_font(FontRole::Plain, 400, plain_handle.clone());
        registry.set_font(FontRole::Brand, 400, brand_handle.clone());
    }
    app.update();

    let world = app.world();
    assert_eq!(
        world.get::<TextFont>(bound_plain).unwrap().font,
        FontSource::Handle(plain_handle)
    );
    assert_eq!(
        world.get::<TextFont>(bound_brand).unwrap().font,
        FontSource::Handle(brand_handle)
    );
    assert_eq!(world.get::<TextFont>(unbound).unwrap().font, host_source);
}

#[test]
fn custom_style_outranks_the_token_in_its_subtree_only() {
    // Flutter installs explicit styles through `DefaultTextStyle`/
    // `TextTheme.merge` (`text_theme.dart:360`); `ThemeTypographyStyle`
    // is the ECS equivalent and wins over the token binding inside its
    // subtree, while a neighbouring subtree keeps its token.
    let mut app = typography_app();
    let custom = TypeScaleToken::TitleMedium
        .style()
        .with_size_sp(20.0)
        .with_tracking_sp(0.3);

    let subtree = app
        .world_mut()
        .spawn((
            ThemeTypographyStyle::new(custom),
            ThemeTypography::new(TypeScaleToken::BodyMedium),
        ))
        .id();
    let direct = app
        .world_mut()
        .spawn((
            Text::new("Custom"),
            TextFont::default(),
            LetterSpacing::default(),
            ChildOf(subtree),
        ))
        .id();
    // A token bound deeper inside the custom subtree still loses to the
    // custom style (custom first, then token).
    let inner_widget = app
        .world_mut()
        .spawn((
            ThemeTypography::new(TypeScaleToken::LabelSmall),
            ChildOf(subtree),
        ))
        .id();
    let nested = app
        .world_mut()
        .spawn((
            Text::new("Nested"),
            TextFont::default(),
            LetterSpacing::default(),
            ChildOf(inner_widget),
        ))
        .id();

    let neighbour = app
        .world_mut()
        .spawn(ThemeTypography::new(TypeScaleToken::BodyMedium))
        .id();
    let neighbour_text = app
        .world_mut()
        .spawn((
            Text::new("Neighbour"),
            TextFont::default(),
            LetterSpacing::default(),
            ChildOf(neighbour),
        ))
        .id();

    app.update();

    let world = app.world();
    for entity in [direct, nested] {
        // Customised TitleMedium: size 20, weight 500, tracking 0.3,
        // line height 24 (the token's), unaffected by the global
        // scale of 1.0.
        let font = world.get::<TextFont>(entity).unwrap();
        assert_matches!(font.font_size, FontSize::Px(px) if (px - 20.0).abs() < 1.0e-4);
        assert_eq!(font.weight, FontWeight(500));
        assert_eq!(
            world.get::<LetterSpacing>(entity).unwrap(),
            &LetterSpacing::Px(0.3)
        );
        assert_eq!(
            *world.get::<LineHeight>(entity).unwrap(),
            LineHeight::RelativeToFont(24.0 / 20.0)
        );
    }

    let neighbour_font = world.get::<TextFont>(neighbour_text).unwrap();
    assert_matches!(neighbour_font.font_size, FontSize::Px(px) if (px - 14.0).abs() < 1.0e-4);
    assert_eq!(neighbour_font.weight, FontWeight(400));
    assert_eq!(
        world.get::<LetterSpacing>(neighbour_text).unwrap(),
        &LetterSpacing::Px(0.25)
    );
}

#[test]
fn subtree_text_scale_clamp_holds_the_base_size_at_global_scale_two() {
    // Flutter `TextScaler.noScaling` and `.clamp(...)` install a
    // per-subtree scaler (`text_scaler.dart:32,62-134`,
    // `media_query.dart`); `ThemeTextScaleClamp` narrows or disables
    // the global theme scale for its subtree only.
    let mut app = typography_app();
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_text_scale(2.0);

    let no_scaling_root = app
        .world_mut()
        .spawn(ThemeTextScaleClamp::no_scaling())
        .id();
    let clamped_root = app
        .world_mut()
        .spawn(ThemeTextScaleClamp::new(0.5, 1.0))
        .id();

    let spawn_bound = |app: &mut App, parent: Option<Entity>| {
        let id = app
            .world_mut()
            .spawn((
                Text::new("Bound"),
                TextFont::default(),
                LetterSpacing::default(),
                ThemeTypography::new(TypeScaleToken::BodyMedium),
            ))
            .id();
        if let Some(parent) = parent {
            app.world_mut().entity_mut(id).insert(ChildOf(parent));
        }
        id
    };
    let unscaled = spawn_bound(&mut app, Some(no_scaling_root));
    let narrowed = spawn_bound(&mut app, Some(clamped_root));
    let plain = spawn_bound(&mut app, None);

    app.update();

    let world = app.world();
    // NoScaling and the `(0.5, 1.0)` clamp both hold the base size.
    for entity in [unscaled, narrowed] {
        let font = world.get::<TextFont>(entity).unwrap();
        assert_matches!(font.font_size, FontSize::Px(px) if (px - 14.0).abs() < 1.0e-4);
        assert_eq!(
            *world.get::<LineHeight>(entity).unwrap(),
            LineHeight::RelativeToFont(20.0 / 14.0)
        );
        assert_eq!(
            world.get::<LetterSpacing>(entity).unwrap(),
            &LetterSpacing::Px(0.25)
        );
    }
    // Without a clamp ancestor the global scale of 2.0 applies to size
    // and line height (but not to tracking).
    let plain_font = world.get::<TextFont>(plain).unwrap();
    assert_matches!(plain_font.font_size, FontSize::Px(px) if (px - 28.0).abs() < 1.0e-4);
    assert_eq!(
        *world.get::<LineHeight>(plain).unwrap(),
        LineHeight::RelativeToFont(20.0 / 14.0)
    );
    assert_eq!(
        world.get::<LetterSpacing>(plain).unwrap(),
        &LetterSpacing::Px(0.25)
    );
}

#[test]
fn global_text_scale_passes_the_former_default_ceiling() {
    // The global factor is sanitised, not clamped (Flutter's platform
    // `TextScaler` is unbounded); WP-10 removed the never-applied
    // theme `text_scale_range` API entirely.
    let mut app = typography_app();
    let bound = app
        .world_mut()
        .spawn((
            Text::new("Scaled"),
            TextFont::default(),
            LetterSpacing::default(),
            ThemeTypography::new(TypeScaleToken::BodyMedium),
        ))
        .id();

    {
        let mut theme = app.world_mut().resource_mut::<Md3Theme>();
        theme.set_text_scale(4.0);
    }
    app.update();
    assert_matches!(
        app.world().get::<TextFont>(bound).unwrap().font_size,
        FontSize::Px(px) if (px - 56.0).abs() < 1.0e-4
    );

    {
        let mut theme = app.world_mut().resource_mut::<Md3Theme>();
        theme.set_text_scale(4.0);
    }
    app.update();
    let world = app.world();
    assert_matches!(
        world.get::<TextFont>(bound).unwrap().font_size,
        FontSize::Px(px) if (px - 56.0).abs() < 1.0e-4
    );
    assert_eq!(
        *world.get::<LineHeight>(bound).unwrap(),
        LineHeight::RelativeToFont(20.0 / 14.0)
    );
    assert_eq!(
        world.get::<LetterSpacing>(bound).unwrap(),
        &LetterSpacing::Px(0.25)
    );
}
