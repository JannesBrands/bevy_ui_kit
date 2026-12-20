//! WP-26-5 (CUP-F01/F02/F05) acceptance tests: every text sync
//! projects the whole effective style (slant/features/colour),
//! the media-query text overrides reach Cupertino text, scoped
//! `reduced_motion` snaps scoped controls, the font registry
//! resolves family names, and the scope resolvers are public.

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::time::Duration;

use bevy::app::App;
use bevy::asset::Handle;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::prelude::MinimalPlugins;
use bevy::text::{
    Font, FontFeatureTag, FontFeatures, FontSource, FontStyle, FontWeight, LetterSpacing,
    LineHeight, TextColor, TextFont,
};
use bevy::time::TimeUpdateStrategy;
use bevy::ui::Node;

use bevy_ui_cupertino::CupertinoPlugin;
use bevy_ui_cupertino::components::actions::CupertinoButton;
use bevy_ui_cupertino::components::navigation::{CupertinoNavBarTitle, CupertinoNavigationBar};
use bevy_ui_cupertino::components::selection::{CupertinoSegmentFade, CupertinoSegmentedControl};
use bevy_ui_cupertino::components::text_inputs::{CupertinoTextField, CupertinoTextFieldValueText};
use bevy_ui_cupertino::foundation::{MediaQueryData, date::Locale};
use bevy_ui_cupertino::foundations::colors::{CupertinoColors, CupertinoThemeScope};
use bevy_ui_cupertino::foundations::font_registry::CupertinoFontRegistry;
use bevy_ui_cupertino::foundations::theme::{
    CupertinoTextColor, CupertinoTextDirection, CupertinoThemeData,
};
use bevy_ui_cupertino::{
    scoped_direction, scoped_locale, scoped_reduced_motion, scoped_text_theme,
};

/// Headless app with the full Cupertino bundle and a frozen clock.
fn test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.update();
    app
}

/// Headless app whose clock advances 16 ms per update (animation steps).
fn ticking_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        16,
    )));
    app.update();
    app
}

/// The (single) button label child of `button`.
fn button_label(app: &App, button: Entity) -> Entity {
    app.world()
        .get::<Children>(button)
        .expect("button children")
        .iter()
        .copied()
        .find(|child| app.world().get::<TextFont>(*child).is_some())
        .expect("button label child")
}

fn font_of(app: &App, entity: Entity) -> TextFont {
    app.world()
        .get::<TextFont>(entity)
        .expect("text font")
        .clone()
}

fn tabular_features() -> FontFeatures {
    FontFeatures::builder()
        .enable(FontFeatureTag::TABULAR_FIGURES)
        .build()
}

#[test]
fn font_syncs_project_slant_features_and_colour_at_runtime() {
    // CUP-F01 rest: a runtime edit of the bound action/nav-title
    // styles (slant, OpenType features, colour) reaches the live
    // labels on the next gated pass — not only the font size — via
    // `TextFont.style`/`font_features`, `CupertinoTextColor`, and
    // the resolved `TextColor` (Flutter `painting/text_style.dart:632,710,820-845`).
    let mut app = test_app();
    let theme = CupertinoThemeData::default();
    app.insert_resource(theme.clone());
    let (button, _bar) = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let button = CupertinoButton::new("OK").spawn(&mut commands, parent, &theme);
        let bar = CupertinoNavigationBar::new("Title").spawn(&mut commands, parent, &theme);
        (button, bar)
    };
    app.update();
    let label = button_label(&app, button);
    assert_eq!(font_of(&app, label).style, FontStyle::Normal);
    let mut title_query = app
        .world_mut()
        .query_filtered::<Entity, bevy::ecs::query::With<CupertinoNavBarTitle>>();
    let title = title_query.iter(app.world()).next().expect("nav title");
    assert_eq!(font_of(&app, title).style, FontStyle::Normal);

    // Runtime style edits on the resource (the host pattern).
    {
        let mut resource = app.world_mut().resource_mut::<CupertinoThemeData>();
        resource.text_theme.action.font_style = Some(FontStyle::Italic);
        resource.text_theme.action.font_features = Some(tabular_features());
        resource.text_theme.nav_title.font_style = Some(FontStyle::Italic);
        resource.text_theme.nav_title.font_features = Some(tabular_features());
        resource.text_theme.nav_title.color = Some(CupertinoColors::SYSTEM_RED);
    }
    app.update();
    app.update();

    let label_font = font_of(&app, label);
    assert_eq!(label_font.style, FontStyle::Italic, "button slant projects");
    assert_eq!(
        label_font.font_features,
        tabular_features(),
        "button features project"
    );
    let title_font = font_of(&app, title);
    assert_eq!(title_font.style, FontStyle::Italic, "nav slant projects");
    assert_eq!(title_font.font_features, tabular_features());
    assert_eq!(
        app.world().get::<CupertinoTextColor>(title).map(|c| c.0),
        Some(CupertinoColors::SYSTEM_RED),
        "nav colour binding follows the scoped style colour"
    );
    let theme = CupertinoThemeData::default();
    assert_eq!(
        app.world().get::<TextColor>(title).map(|c| c.0),
        Some(theme.resolved_color(&CupertinoColors::SYSTEM_RED)),
        "nav paint resolves the new binding"
    );
}

#[test]
fn scoped_primary_rederives_button_label_colour() {
    // CUP-F02 rest: the button label colour binding re-derives from
    // the scoped snapshot's primary (plain-button foreground), so a
    // scoped subtree's colour reaches the live label.
    let mut app = test_app();
    let global = CupertinoThemeData::default();
    app.insert_resource(global.clone());
    let scoped_theme =
        CupertinoThemeData::default().with_primary_color(CupertinoColors::SYSTEM_GREEN);
    let button = {
        let mut commands = app.world_mut().commands();
        let scope = commands
            .spawn(CupertinoThemeScope::new(scoped_theme.clone()))
            .id();
        CupertinoButton::new("OK").spawn(&mut commands, scope, &global)
    };
    app.update();
    app.update();
    let label = button_label(&app, button);
    assert_eq!(
        app.world().get::<CupertinoTextColor>(label).map(|c| c.0),
        Some(CupertinoColors::SYSTEM_GREEN),
        "the scoped primary wins over the spawn-time global primary"
    );
    assert_eq!(
        app.world().get::<TextColor>(label).map(|c| c.0),
        Some(scoped_theme.resolved_color(&CupertinoColors::SYSTEM_GREEN))
    );
}

#[test]
fn media_query_text_overrides_reach_cupertino_text_and_clear() {
    // CUP-F05: `MediaQueryData.bold_text` merges `FontWeight.bold`
    // over every style, `letterSpacingOverride` replaces tracking,
    // and `lineHeightScaleFactorOverride` replaces the line height
    // (`widgets/text.dart:731-750`); clearing the resource reverts.
    let mut app = test_app();
    let theme = CupertinoThemeData::default();
    app.insert_resource(theme.clone());
    let (button, _bar, _field) = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let button = CupertinoButton::new("OK").spawn(&mut commands, parent, &theme);
        let bar = CupertinoNavigationBar::new("Title").spawn(&mut commands, parent, &theme);
        let field =
            CupertinoTextField::new()
                .placeholder("Name")
                .spawn(&mut commands, parent, &theme);
        (button, bar, field)
    };
    app.update();
    let label = button_label(&app, button);
    let mut title_query = app
        .world_mut()
        .query_filtered::<Entity, bevy::ecs::query::With<CupertinoNavBarTitle>>();
    let title = title_query.iter(app.world()).next().expect("nav title");
    let mut value_query = app
        .world_mut()
        .query_filtered::<Entity, bevy::ecs::query::With<CupertinoTextFieldValueText>>();
    let value = value_query.iter(app.world()).next().expect("field value");

    // Baseline: action/nav styles are regular weight, -0.41 tracking.
    assert_eq!(font_of(&app, label).weight, FontWeight::NORMAL);
    assert_eq!(
        app.world().get::<LetterSpacing>(label).copied(),
        Some(LetterSpacing::Px(-0.41))
    );

    app.insert_resource(
        MediaQueryData::default()
            .with_bold_text(true)
            .with_letter_spacing_override(Some(0.5))
            .with_line_height_scale_factor_override(Some(1.6)),
    );
    app.update();
    app.update();

    for entity in [label, title] {
        let font = font_of(&app, entity);
        assert_eq!(font.weight, FontWeight::BOLD, "boldText reaches the label");
        assert_eq!(
            app.world().get::<LetterSpacing>(entity).copied(),
            Some(LetterSpacing::Px(0.5)),
            "letterSpacingOverride reaches the label"
        );
        assert_eq!(
            app.world().get::<LineHeight>(entity).copied(),
            Some(LineHeight::RelativeToFont(1.6)),
            "lineHeightScaleFactorOverride reaches the label"
        );
    }
    let value_font = font_of(&app, value);
    assert_eq!(
        value_font.weight,
        FontWeight::BOLD,
        "boldText reaches field text"
    );
    assert_eq!(
        app.world().get::<LetterSpacing>(value).copied(),
        Some(LetterSpacing::Px(0.5)),
        "letterSpacingOverride reaches field text"
    );

    app.insert_resource(MediaQueryData::default());
    app.update();
    app.update();
    let font = font_of(&app, label);
    assert_eq!(font.weight, FontWeight::NORMAL, "clearing boldText reverts");
    assert_eq!(
        app.world().get::<LetterSpacing>(label).copied(),
        Some(LetterSpacing::Px(-0.41))
    );
    assert_eq!(
        app.world().get::<LineHeight>(label).copied(),
        Some(LineHeight::default()),
        "clearing the line-height override restores the default"
    );
}

#[test]
fn font_registry_resolves_family_names_onto_labels() {
    // CUP-F01 rest: the default action style names
    // `CupertinoSystemText` (`cupertino/text_theme.dart:19-26`); the
    // registry the host fills with its system-font handles resolves
    // onto the live label through the font sync.
    let mut app = test_app();
    let theme = CupertinoThemeData::default();
    app.insert_resource(theme.clone());
    let text_handle: Handle<Font> = Handle::default();
    let display_handle: Handle<Font> = Handle::default();
    app.insert_resource(
        CupertinoFontRegistry::new().with_system_fonts(text_handle.clone(), display_handle),
    );
    let button = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        CupertinoButton::new("OK").spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    let label = button_label(&app, button);
    assert_eq!(
        font_of(&app, label).font,
        FontSource::Handle(text_handle),
        "CupertinoSystemText resolves through the registry"
    );
}

#[test]
fn scoped_reduced_motion_snaps_segmented_fades() {
    // CUP-F02 rest: a segmented control under a scope whose snapshot
    // sets `reduced_motion` snaps its colour fades on the next step,
    // while an unscoped control is still mid-fade after one tick.
    fn assert_snaps(scoped: bool) -> bool {
        let mut app = ticking_app();
        let theme = CupertinoThemeData::default();
        app.insert_resource(theme.clone());
        let control = {
            let mut commands = app.world_mut().commands();
            let parent = if scoped {
                commands
                    .spawn(CupertinoThemeScope::new(
                        CupertinoThemeData::default().with_reduced_motion(true),
                    ))
                    .id()
            } else {
                commands.spawn(Node::default()).id()
            };
            CupertinoSegmentedControl::new([(1, "A"), (2, "B")], Some(1)).spawn(
                &mut commands,
                parent,
                &theme,
            )
        };
        app.update();
        app.update();
        if let Some(mut state) = app
            .world_mut()
            .get_mut::<bevy_ui_cupertino::components::selection::CupertinoSegmentedControlState>(
            control,
        ) {
            assert!(state.select_value(2), "selection retargets the fades");
        }
        app.update();
        let state = app
            .world()
            .get::<bevy_ui_cupertino::components::selection::CupertinoSegmentedControlState>(
                control,
            )
            .expect("segmented state");
        state
            .segment_fades
            .iter()
            .all(CupertinoSegmentFade::is_complete)
    }
    assert!(assert_snaps(true), "scoped reduced motion snaps the fade");
    assert!(
        !assert_snaps(false),
        "without the scope the 165 ms fade is still running after one tick"
    );
}

/// Scratch axes a probe system records through the public resolvers.
#[derive(bevy::ecs::component::Component)]
struct ScopeProbe {
    reduced_motion: bool,
    rtl: bool,
    action_size: f32,
    locale: Option<Locale>,
}

#[allow(
    clippy::too_many_arguments,
    reason = "probe reads every public scope axis in one pass"
)]
fn probe_system(
    theme: bevy::ecs::system::Res<CupertinoThemeData>,
    scopes: bevy::ecs::system::Query<&CupertinoThemeScope>,
    parents: bevy::ecs::system::Query<&ChildOf>,
    mut probes: bevy::ecs::system::Query<(Entity, &mut ScopeProbe)>,
) {
    for (entity, mut probe) in &mut probes {
        probe.reduced_motion = scoped_reduced_motion(entity, &theme, &scopes, &parents);
        probe.rtl = scoped_direction(entity, &theme, &scopes, &parents).is_rtl();
        probe.action_size = scoped_text_theme(entity, &theme, &scopes, &parents)
            .action
            .font_size;
        probe.locale = Some(scoped_locale(entity, &theme, &scopes, &parents));
    }
}

#[test]
fn public_scope_resolvers_read_the_nearest_snapshot() {
    // CUP-F02 rest: hosts resolve the effective theme of a subtree
    // through the public `scoped_*` resolvers (the
    // `CupertinoTheme.of` equivalent); the snapshot replaces the
    // global axis values, including `reduced_motion`.
    let mut app = test_app();
    let global = CupertinoThemeData::default().with_reduced_motion(true);
    app.insert_resource(global);
    app.add_systems(bevy::app::Update, probe_system);

    let mut scoped_theme = CupertinoThemeData::default();
    scoped_theme.reduced_motion = false;
    scoped_theme.direction = CupertinoTextDirection::Rtl;
    scoped_theme.text_theme.action.font_size = 19.0;
    let scoped_locale = scoped_theme.locale.clone();

    let (plain, scoped) = {
        let mut commands = app.world_mut().commands();
        let plain = commands
            .spawn(ScopeProbe {
                reduced_motion: false,
                rtl: false,
                action_size: 0.0,
                locale: None,
            })
            .id();
        let scope = commands.spawn(CupertinoThemeScope::new(scoped_theme)).id();
        let scoped = commands
            .spawn((
                ScopeProbe {
                    reduced_motion: false,
                    rtl: false,
                    action_size: 0.0,
                    locale: None,
                },
                ChildOf(scope),
            ))
            .id();
        (plain, scoped)
    };
    app.update();

    let plain_probe = app.world().get::<ScopeProbe>(plain).expect("plain probe");
    assert!(
        plain_probe.reduced_motion,
        "global reduced motion stands unscoped"
    );
    assert!(!plain_probe.rtl);
    assert_eq!(plain_probe.action_size, 17.0, "global action size (17 pt)");

    let scoped_probe = app.world().get::<ScopeProbe>(scoped).expect("scoped probe");
    assert!(
        !scoped_probe.reduced_motion,
        "the snapshot's reduced_motion=false replaces the global true"
    );
    assert!(scoped_probe.rtl, "the snapshot's RTL direction governs");
    assert_eq!(
        scoped_probe.action_size, 19.0,
        "the snapshot's action style governs"
    );
    assert_eq!(
        format!("{:?}", scoped_probe.locale),
        format!("{:?}", Some(scoped_locale)),
        "the snapshot's locale governs"
    );
}
