//! Sample pages must not lay out their texts and nodes again while nothing
//! changes (issues #137 and #141).
#![cfg(all(feature = "runtime-cupertino", feature = "runtime-material"))]
#![allow(clippy::expect_used, reason = "test setup")]

use std::time::Duration;

use bevy::app::App;
use bevy::prelude::*;
use bevy::text::{EditableText, Font, LetterSpacing, LineHeight, TextFont, TextLayout};
use bevy::time::TimeUpdateStrategy;
use bevy::ui::ContentSize;
use widget_samples::runtime::{SampleContext, SampleEnv};

/// Texts changed on the current frame.
#[derive(Resource, Default)]
struct ChangedTexts(Vec<(String, TextFont)>);

type AnyTextChange = Or<(
    Changed<Text>,
    Changed<TextSpan>,
    Changed<TextFont>,
    Changed<LetterSpacing>,
    Changed<LineHeight>,
    Changed<TextLayout>,
)>;

fn record_changed_texts(
    texts: Query<(&Text, &TextFont), AnyTextChange>,
    mut changed: ResMut<ChangedTexts>,
) {
    changed.0 = texts
        .iter()
        .map(|(text, font)| (text.0.clone(), font.clone()))
        .collect();
}

/// Nodes and text inputs changed on the current frame.
#[derive(Resource, Default)]
struct ChangedNodes(Vec<String>);

fn record_changed_nodes(
    nodes: Query<(Entity, &Node), Changed<Node>>,
    inputs: Query<Entity, Or<(Changed<EditableText>, Changed<ContentSize>)>>,
    texts: Query<(), With<Text>>,
    mut changed: ResMut<ChangedNodes>,
) {
    changed.0 = nodes
        .iter()
        .map(|(entity, node)| format!("{entity} {node:?}"))
        .chain(
            inputs
                .iter()
                .filter(|entity| !texts.contains(*entity))
                .map(|entity| format!("text input {entity}")),
        )
        .collect();
}

/// The sample page `route` with all fonts of the sample runtime.
fn sample_app(route: &str) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::camera::visibility::VisibilityPlugin,
        AssetPlugin::default(),
        bevy::input::InputPlugin,
        PickingPlugin,
        InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        bevy_ui_foundation::UiFoundationPlugin,
        bevy_ui_material::Md3Plugin,
        bevy_ui_cupertino::CupertinoPlugin,
    ));
    app.init_asset::<Image>()
        .init_asset::<TextureAtlasLayout>()
        .init_asset::<Mesh>()
        .init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>();

    let mut font = |bytes: &[u8]| {
        app.world_mut()
            .resource_mut::<Assets<Font>>()
            .add(Font::from_bytes(bytes.to_vec()))
    };
    let inter = font(include_bytes!("../../../assets/fonts/Inter-Variable.ttf"));
    let material_icons = font(include_bytes!(
        "../../../assets/fonts/MaterialSymbolsRounded.ttf"
    ));
    let cupertino_icons = font(include_bytes!("../../../assets/fonts/CupertinoIcons.ttf"));
    let assets = app.world().resource::<AssetServer>().clone();
    app.insert_resource(bevy_ui_material::Md3FontRegistry::with_default_assets(
        &assets,
    ))
    .insert_resource(bevy_ui_material::Md3IconRegistry::with_default_assets())
    .insert_resource(bevy_ui_material::Md3TextFontOverride::new(inter.clone()))
    .insert_resource(bevy_ui_material::Md3IconFontOverride::new(material_icons))
    .insert_resource(
        bevy_ui_cupertino::CupertinoFontRegistry::new().with_system_fonts(inter.clone(), inter),
    )
    .insert_resource(bevy_ui_cupertino::CupertinoIconFontOverride(
        cupertino_icons,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        50,
    )))
    .init_resource::<ChangedTexts>()
    .init_resource::<ChangedNodes>()
    .add_systems(Last, (record_changed_texts, record_changed_nodes));

    let env = SampleEnv::default();
    let md3_theme = app.world().resource::<bevy_ui_material::Md3Theme>().clone();
    let cupertino_theme = app
        .world()
        .resource::<bevy_ui_cupertino::CupertinoThemeData>()
        .clone();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(960.0),
            height: Val::Px(1200.0),
            flex_direction: FlexDirection::Column,
            ..default()
        })
        .id();
    let mut commands = app.world_mut().commands();
    let spawned = widget_samples::samples::spawn(
        route,
        &mut SampleContext {
            commands: &mut commands,
            parent,
            env: &env,
            md3_theme: &md3_theme,
            cupertino_theme: &cupertino_theme,
        },
    );
    assert!(spawned, "unknown sample route {route}");
    app
}

fn assert_idle_texts(route: &str) {
    let mut app = sample_app(route);
    for _ in 0..40 {
        app.update();
    }
    for _ in 0..3 {
        app.update();
        let changed = &app.world().resource::<ChangedTexts>().0;
        assert!(
            changed.is_empty(),
            "{route}: {} texts written on an idle frame, first {:?}",
            changed.len(),
            changed.first()
        );
    }
}

#[test]
fn material_font_registry_and_override_do_not_fight() {
    assert_idle_texts("material-md3navigationbar");
}

#[test]
fn cupertino_icons_keep_their_font_next_to_the_material_override() {
    assert_idle_texts("cupertino-cupertinolisttile");
}

#[test]
fn parked_cupertino_date_wheels_do_not_write_their_labels() {
    assert_idle_texts("cupertino-cupertinodatepicker");
}

#[test]
fn cupertino_text_fields_do_not_write_their_fonts() {
    assert_idle_texts("cupertino-cupertinotextformfieldrow");
}

#[test]
fn foundation_texts_do_not_write_their_style() {
    assert_idle_texts("foundation-viewanchor-viewcollection");
}

/// Every page has a widget whose system used to write its unchanged [`Node`]
/// or text input on every frame.
#[test]
fn settled_pages_do_not_write_their_nodes() {
    let mut failures = Vec::new();
    for route in [
        "cupertino-cupertinoscrollbar",
        "cupertino-cupertinotextfield",
        "foundation-animatedbox",
        "foundation-animatedpadding",
        "foundation-baseline",
        "foundation-constrainedbox",
        "foundation-custommultichildlayout",
        "foundation-ignorebaseline",
        "foundation-leaderlink-followerlink",
        "foundation-sizedbox",
        "foundation-sliverlist",
        "material-md3datepicker",
        "material-md3timepicker",
    ] {
        let mut app = sample_app(route);
        for _ in 0..40 {
            app.update();
        }
        for _ in 0..2 {
            app.update();
            let changed = &app.world().resource::<ChangedNodes>().0;
            if !changed.is_empty() {
                failures.push(format!("{route}: {} writes, {}", changed.len(), changed[0]));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "written on an idle frame:\n{}",
        failures.join("\n")
    );
}
