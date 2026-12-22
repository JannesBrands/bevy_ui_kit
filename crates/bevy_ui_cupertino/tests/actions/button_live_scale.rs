//! Button live-text-scale tests (WP-3/C-03, CUP-03), split from
//! `button` for the LOC limit.

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use bevy::app::App;
use bevy::asset::Handle;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::schedule::{IntoScheduleConfigs, Schedule};
use bevy::ecs::system::Commands;
use bevy::text::{
    Font, FontSize, FontSource, FontVariationTag, FontVariations, LineHeight, Strikethrough,
    TextFont, Underline,
};
use bevy::ui::Node;

use bevy_ui_cupertino::components::actions::{
    CupertinoButton, CupertinoButtonLabel, CupertinoButtonSize, step_cupertino_button_fades_system,
};
use bevy_ui_cupertino::foundation::{MediaQueryData, TextScaler};
use bevy_ui_cupertino::foundations::colors::{CupertinoColors, CupertinoThemeScope};
use bevy_ui_cupertino::foundations::icon_theme::CupertinoIconThemeData;
use bevy_ui_cupertino::foundations::icons::{CupertinoIcon, CupertinoIconGlyph};
use bevy_ui_cupertino::foundations::text_scaler::CupertinoTextScaler;
use bevy_ui_cupertino::foundations::text_theme::{CupertinoTextDecoration, CupertinoTextThemeData};
use bevy_ui_cupertino::foundations::theme::{CupertinoTextStyle, CupertinoThemeData};

use super::common::{actions_test_app, root, theme};

/// Spawns a button under `parent` (the `button` module's helper,
/// mirrored here for the split).
fn spawn_button(app: &mut App, parent: Entity, button: CupertinoButton) -> Entity {
    let theme = theme(app);
    let mut commands = app.world_mut().commands();
    button.spawn(&mut commands, parent, &theme)
}

/// The label entity of `button` (the child carrying the WP-3
/// marker), regardless of icon siblings.
fn button_label(app: &App, button: Entity) -> Entity {
    app.world()
        .get::<Children>(button)
        .expect("button children")
        .iter()
        .find(|child| app.world().get::<CupertinoButtonLabel>(**child).is_some())
        .copied()
        .expect("button label child")
}

/// The leading icon entity of `button`.
fn button_icon(app: &App, button: Entity) -> Entity {
    app.world()
        .get::<Children>(button)
        .expect("button children")
        .iter()
        .find(|child| app.world().get::<CupertinoIconGlyph>(**child).is_some())
        .copied()
        .expect("button icon child")
}

/// Exact px font size of `entity`.
fn font_px(app: &App, entity: Entity) -> f32 {
    match app
        .world()
        .get::<TextFont>(entity)
        .expect("text font")
        .font_size
    {
        FontSize::Px(size) => size,
        other => panic!("expected px font size, got {other:?}"),
    }
}

/// Sets the theme text scale by direct field assignment (the
/// `ResMut` host pattern the WP-2 sanitize repair covers).
fn set_theme_scale(app: &mut App, scale: f32) {
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_scale = scale;
}

#[test]
fn button_label_live_scales_and_round_trips() {
    // WP-3/C-03 acceptance: spawn at 1.0 (17 pt action), direct-field
    // `text_scale = 2.0` rescales the label to 34 pt on the next
    // frame, and back to 1.0 restores exactly 17 pt. Flutter rebuilds
    // text on `MediaQuery.textScaler` changes
    // (`widgets/media_query.dart:325-340`); the base always comes
    // from the bound action style, never back-computed.
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let button = spawn_button(&mut app, parent, CupertinoButton::new("Scale"));
    app.update();
    let label = button_label(&app, button);
    assert_eq!(font_px(&app, label), 17.0);

    set_theme_scale(&mut app, 2.0);
    app.update();
    assert_eq!(font_px(&app, label), 34.0, "label follows the live scale");

    set_theme_scale(&mut app, 1.0);
    app.update();
    assert_eq!(
        font_px(&app, label),
        17.0,
        "round-trip restores the base size"
    );
}

#[test]
fn small_button_and_icon_follow_the_live_scale() {
    // Small buttons bind `actionSmall` (15 pt,
    // `cupertino/text_theme.dart`); the leading icon rides the bound
    // size × 1.2 (the spawn ratio in `button.rs`), so both follow
    // the same live factor.
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let small = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("S")
            .size(CupertinoButtonSize::Small)
            .icon(CupertinoIcon::Plus),
    );
    app.update();
    let label = button_label(&app, small);
    let icon = button_icon(&app, small);
    assert_eq!(font_px(&app, label), 15.0);
    assert_eq!(font_px(&app, icon), 18.0, "15 * 1.2");

    set_theme_scale(&mut app, 2.0);
    app.update();
    assert_eq!(font_px(&app, label), 30.0);
    assert_eq!(font_px(&app, icon), 36.0, "icon follows at 1.2x");
}

#[test]
fn no_scaling_subtree_and_theme_scope_govern_button_labels() {
    // Flutter `TextScaler.noScaling` (`painting/text_scaler.dart:32`)
    // holds a subtree at its authored size against a scaled theme,
    // and a scoped theme snapshot supplies the inherited factor
    // (`CupertinoTheme` subtree, `cupertino/theme.dart:69-73`):
    // even a globally-scaled spawn is corrected to the subtree
    // factor on the next frame (WP-3 `Added<Label>` path).
    let mut app = actions_test_app();
    set_theme_scale(&mut app, 2.0);
    let held_parent = {
        let mut commands = app.world_mut().commands();
        commands
            .spawn((TextScaler::no_scaling(), Node::default()))
            .id()
    };
    let held = spawn_button(&mut app, held_parent, CupertinoButton::new("Held"));
    let scope_parent = {
        let mut commands = app.world_mut().commands();
        commands
            .spawn((
                CupertinoThemeScope::new(CupertinoThemeData::default().with_text_scale(1.5)),
                Node::default(),
            ))
            .id()
    };
    let scoped = spawn_button(&mut app, scope_parent, CupertinoButton::new("Scoped"));
    app.world_mut().flush();
    app.update();

    assert_eq!(
        font_px(&app, button_label(&app, held)),
        17.0,
        "noScaling holds the authored size at theme scale 2.0"
    );
    assert_eq!(
        font_px(&app, button_label(&app, scoped)),
        25.5,
        "scope snapshot 1.5 wins over the global 2.0"
    );

    // CUP-T01 regression guard: the theme/media projection mirrors
    // the global factor into `MediaQueryData.textScaler` as
    // `Linear(2.0)`; from the second frame that converged echo is
    // a driven media scaler and must not replace the scope factor
    // in scoped subtrees (a host-driven media scaler still does —
    // see `driven_media_clamp_narrows_scoped_button_labels`).
    app.update();
    assert_eq!(
        font_px(&app, button_label(&app, held)),
        17.0,
        "noScaling still holds on the second frame"
    );
    assert_eq!(
        font_px(&app, button_label(&app, scoped)),
        25.5,
        "scope snapshot still wins over the converged media echo"
    );
}

#[test]
fn driven_media_query_scaler_scales_button_labels() {
    // CUP-03: a host-driven foundation media-query scaler (Flutter
    // `MediaQueryData.textScaler`, `media_query.dart:222`) is the
    // inherited factor the label resolves against, and a later
    // media edit re-scales it without any theme edit.
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let button = spawn_button(&mut app, parent, CupertinoButton::new("Media"));
    app.update();
    let label = button_label(&app, button);
    assert_eq!(font_px(&app, label), 17.0);

    app.insert_resource(MediaQueryData::default().with_text_scaler(TextScaler::linear(2.0)));
    app.update();
    assert_eq!(
        font_px(&app, label),
        34.0,
        "media scaler 2.0 scales the label"
    );

    app.world_mut().resource_mut::<MediaQueryData>().text_scaler = TextScaler::linear(1.5);
    app.update();
    assert_eq!(font_px(&app, label), 25.5, "media edit re-scales the label");
}

#[test]
fn driven_media_clamp_narrows_scoped_button_labels() {
    // CUP-T01: a nested `CupertinoTheme` carries no text-scale
    // field in Flutter (`cupertino/theme.dart:179-197`), so the
    // driven `MediaQueryData.textScaler` (`media_query.dart:222`)
    // also reaches scoped subtrees — the scope's `text_scale` is
    // only the inherited base a pass-through clamp narrows
    // (`painting/text_scaler.dart:62-75`): scope 0.8 lifts to the
    // 1.0 floor, scope 2.0 caps at 1.235.
    let mut app = actions_test_app();
    app.insert_resource(MediaQueryData::default().with_text_scaler(TextScaler::from(
        CupertinoTextScaler::Clamped {
            min: 1.0,
            max: 1.235,
        },
    )));
    let low_parent = {
        let mut commands = app.world_mut().commands();
        commands
            .spawn((
                CupertinoThemeScope::new(CupertinoThemeData::default().with_text_scale(0.8)),
                Node::default(),
            ))
            .id()
    };
    let low = spawn_button(&mut app, low_parent, CupertinoButton::new("Low"));
    let high_parent = {
        let mut commands = app.world_mut().commands();
        commands
            .spawn((
                CupertinoThemeScope::new(CupertinoThemeData::default().with_text_scale(2.0)),
                Node::default(),
            ))
            .id()
    };
    let high = spawn_button(&mut app, high_parent, CupertinoButton::new("High"));
    app.world_mut().flush();
    app.update();

    assert_eq!(
        font_px(&app, button_label(&app, low)),
        17.0,
        "media clamp floor 1.0 over scope 0.8"
    );
    assert_eq!(
        font_px(&app, button_label(&app, high)),
        17.0 * 1.235,
        "media clamp cap 1.235 over scope 2.0"
    );
}

#[test]
fn button_icon_explicit_size_wins_over_icon_theme_but_axes_apply_live() {
    // WP-28-1/CUP-F06 (superseding the WP-5/C-07 reading): the
    // button's local leading-icon size (bound size × 1.2, Flutter's
    // `IconTheme.of(context).copyWith(size:)` merge,
    // `cupertino/button.dart:506-511`) is an explicit widget size
    // and wins over an ambient `icon_theme.size`
    // (`size ?? iconTheme.size`, `widgets/icon.dart:271`) — at
    // spawn and across live scale changes, riding the label's
    // factor at the 1.2 ratio. The icon theme's axes still land
    // live on `TextFont.font_variations`.
    let mut app = actions_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .icon_theme = CupertinoIconThemeData::default()
        .with_size(30.0)
        .with_fill(1.0);
    let parent = root(&mut app);
    let button = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("Icon").icon(CupertinoIcon::Plus),
    );
    app.update();
    let icon = button_icon(&app, button);
    let label = button_label(&app, button);
    assert_eq!(
        font_px(&app, icon),
        17.0 * 1.2,
        "the explicit button size (17 * 1.2) wins over icon_theme.size 30"
    );
    assert_eq!(font_px(&app, label), 17.0);
    assert_eq!(
        app.world()
            .get::<TextFont>(icon)
            .expect("icon text font")
            .font_variations,
        FontVariations::builder()
            .set(FontVariationTag::new(b"FILL"), 1.0)
            .build(),
        "the FILL axis still applies"
    );

    set_theme_scale(&mut app, 2.0);
    app.update();
    assert_eq!(
        font_px(&app, icon),
        34.0 * 1.2,
        "the icon rides the live factor at the 1.2 ratio"
    );
    assert_eq!(font_px(&app, label), 34.0, "the label live-scales");
}

#[test]
fn button_label_carries_action_style_font_line_height_and_decoration() {
    // WP-8/C-10 acceptance: a button whose bound `action` style carries
    // a host font handle, a line-height ratio, and a decoration spawns
    // its label with that handle on `TextFont.font` (Flutter's
    // `fontFamily`/`height`/`decoration` on `actionTextStyle`,
    // `cupertino/text_theme.dart:30-37`), the ratio as
    // `LineHeight::RelativeToFont`, and the decoration as Bevy
    // `Underline`/`Strikethrough` components. The WP-3 live sync only
    // rewrites `font_size`, so all of it survives a scale change.
    let mut app = actions_test_app();
    let handle: Handle<Font> = Handle::default();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_theme
        .action = CupertinoTextStyle::new(17.0, CupertinoTextStyle::WEIGHT_REGULAR, -0.41)
        .with_font_family(handle.clone())
        .with_line_height(1.25)
        .with_decoration(CupertinoTextDecoration::Both);
    let parent = root(&mut app);
    let button = spawn_button(&mut app, parent, CupertinoButton::new("Styled"));
    app.update();
    let label = button_label(&app, button);

    let font = app.world().get::<TextFont>(label).expect("label font");
    assert_eq!(font.font, FontSource::Handle(handle.clone()));
    assert_eq!(
        app.world().get::<LineHeight>(label).copied(),
        Some(LineHeight::RelativeToFont(1.25))
    );
    assert!(app.world().get::<Underline>(label).is_some());
    assert!(app.world().get::<Strikethrough>(label).is_some());

    set_theme_scale(&mut app, 2.0);
    app.update();
    assert_eq!(font_px(&app, label), 34.0, "label still live-scales");
    let font = app.world().get::<TextFont>(label).expect("label font");
    assert_eq!(
        font.font,
        FontSource::Handle(handle),
        "font handle survives the WP-3 sync"
    );
    assert_eq!(
        app.world().get::<LineHeight>(label).copied(),
        Some(LineHeight::RelativeToFont(1.25)),
        "line height survives the WP-3 sync"
    );
    assert!(app.world().get::<Underline>(label).is_some());
    assert!(app.world().get::<Strikethrough>(label).is_some());
}

#[test]
fn button_label_default_style_keeps_ambient_font_and_no_decorations() {
    // WP-8/C-10 null-change: the default `action` style carries no
    // font handle, ratio, or decoration, so the label keeps Bevy's
    // ambient font and default line height and gains no
    // `Underline`/`Strikethrough` components (Flutter's defaults are font-family
    // names plus `decoration: TextDecoration.none`,
    // `cupertino/text_theme.dart:19-26,30-37`).
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let button = spawn_button(&mut app, parent, CupertinoButton::new("Plain"));
    app.update();
    let label = button_label(&app, button);

    let font = app.world().get::<TextFont>(label).expect("label font");
    assert_eq!(font.font, FontSource::default());
    // No style ratio attached: Bevy's required-component default
    // line height stands (`Text` requires `LineHeight`).
    assert_eq!(
        app.world().get::<LineHeight>(label).copied(),
        Some(LineHeight::default())
    );
    assert!(app.world().get::<Underline>(label).is_none());
    assert!(app.world().get::<Strikethrough>(label).is_none());
}

#[test]
fn theme_scope_snapshot_governs_button_text_and_icon_theme() {
    // WP-24-7/CUP-F02 + WP-28-1/CUP-F06: a button spawned (with the
    // global theme) under a `CupertinoThemeScope` resolves its bound
    // styles from the scope snapshot at runtime — the scope's
    // `text_theme.action` 20 pt drives the label (and with it the
    // leading icon at the explicit 1.2 ratio, which wins over the
    // scope's `icon_theme.size` 30; Flutter's `plus` over
    // `IconTheme`, `cupertino/theme.dart:69-73,122-131`), while the
    // scope's icon axes govern the glyph. Removing the scope falls
    // back to the global 17 pt / 1.2x ratio.
    let mut app = actions_test_app();
    let scope_parent = {
        let mut commands = app.world_mut().commands();
        commands
            .spawn((
                CupertinoThemeScope::new(
                    CupertinoThemeData::default()
                        .with_text_theme(CupertinoTextThemeData::default().with_action(
                            CupertinoTextStyle::new(
                                20.0,
                                CupertinoTextStyle::WEIGHT_REGULAR,
                                -0.41,
                            ),
                        ))
                        .with_icon_theme(
                            CupertinoIconThemeData::default()
                                .with_size(30.0)
                                .with_fill(1.0),
                        ),
                ),
                Node::default(),
            ))
            .id()
    };
    let button = spawn_button(
        &mut app,
        scope_parent,
        CupertinoButton::new("Scoped").icon(CupertinoIcon::Plus),
    );
    app.world_mut().flush();
    app.update();
    let label = button_label(&app, button);
    let icon = button_icon(&app, button);
    assert_eq!(font_px(&app, label), 20.0, "scope action size governs");
    assert_eq!(
        font_px(&app, icon),
        20.0 * 1.2,
        "the explicit button ratio off the scope action size wins over the scope icon_theme.size"
    );
    assert_eq!(
        app.world()
            .get::<TextFont>(icon)
            .expect("icon text font")
            .font_variations,
        FontVariations::builder()
            .set(FontVariationTag::new(b"FILL"), 1.0)
            .build(),
        "the scope icon axes govern the glyph"
    );

    app.world_mut()
        .entity_mut(scope_parent)
        .remove::<CupertinoThemeScope>();
    app.update();
    assert_eq!(
        font_px(&app, label),
        17.0,
        "removal restores the global style"
    );
    assert_eq!(
        font_px(&app, icon),
        17.0 * 1.2,
        "removal restores the 1.2 icon ratio"
    );
}

#[test]
fn despawning_button_during_theme_refresh_does_not_panic() {
    // Regression: on a theme change the button refresh queued
    // `insert`/`remove` commands on the button entity. When a host
    // despawned the button in the same frame, those commands ran against a
    // dead entity and panicked under Bevy's default error handler. The
    // schedule below queues the despawn ahead of the button system and
    // applies both buffers in one sync point (`chain_ignore_deferred`), so
    // the despawn is applied first and the refresh targets a dead entity.
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let filled = spawn_button(&mut app, parent, CupertinoButton::filled("Doomed"));
    app.update();

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .primary_color = CupertinoColors::SYSTEM_RED;

    let mut schedule = Schedule::default();
    schedule.add_systems(
        (
            move |mut commands: Commands| commands.entity(filled).despawn(),
            step_cupertino_button_fades_system,
        )
            .chain_ignore_deferred(),
    );
    schedule.run(app.world_mut());

    assert!(app.world().get_entity(filled).is_err(), "button despawned");
}
