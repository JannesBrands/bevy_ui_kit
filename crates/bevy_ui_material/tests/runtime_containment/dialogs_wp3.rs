//! WP-3 dialog section/simple-dialog tests, split out of `dialogs.rs`
//! for the 1,000-line limit: section paddings at spawn, the generic
//! `spawn_with_content` child, `Md3SimpleDialog`, and dialog-action
//! identity (re-audit F04).

use super::common::{
    children_of, current_theme, has_text, scrim_for, spawn_ui_frame, test_app, test_app_with_step,
};
use super::{background_alpha, dismiss_log, observe_dismissed, settle_frames, subtree};

use std::time::Duration;

use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::prelude::Node;
use bevy::ui::{UiRect, Val};

use bevy_ui_material::Md3Theme;
use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::containment::{
    DIALOG_BARRIER_ALPHA, Md3Dialog, Md3DialogAction, Md3DialogActionActivated, Md3DialogState,
    Md3SimpleDialog, Md3SimpleDialogOption, Md3SimpleDialogOptionButton, Md3SimpleDialogSelected,
    scaled_dialog_horizontal_padding_dp,
};
use bevy_ui_material::core::events::{Activate, DismissReason};

#[test]
fn dialog_barrier_color_override_and_scaled_horizontal_padding() {
    // F07: the builder can override the barrier colour (default is
    // the M3 scrim nominal 0.32, `dialog.dart:1733-1739` — an override
    // such as 0.25 must win over it); F13: horizontal padding follows
    // Flutter's `_scalePadding` (24 dp at scale 1, 8 dp at scale 2+,
    // `dialog.dart`).
    for (scale, expected) in [(1.0, 24.0), (2.0, 8.0), (3.0, 8.0), (0.5, 24.0)] {
        let actual = scaled_dialog_horizontal_padding_dp(scale);
        assert!(
            (actual - expected).abs() < 1e-3,
            "scale {scale}: padding {actual} ≈ {expected}"
        );
    }

    let mut app = test_app_with_step(Duration::from_millis(200));
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_text_scale(2.0);
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Scaled")
            .supporting_text("Body")
            .barrier_color(bevy::color::Color::BLACK.with_alpha(0.25))
            .spawn(parent, theme)
    });
    // Settle the entry fade (200 ms steps) so the settled barrier alpha shows.
    settle_frames(&mut app, 3);
    let scrim = scrim_for(&mut app, dialog);
    let alpha = background_alpha(&app, scrim);
    assert!(
        (alpha - 0.25).abs() < 1e-3,
        "barrier override applies over the black54 default, got {alpha}"
    );
    // WP-3/M03: at text scale 2 the `_scalePadding` factor is ⅓, so the
    // section wrappers carry 8 dp side edges; the title top scales too
    // (no icon above it, `dialog.dart:825-832`) and ends flush at the
    // content, whose 16 dp top stays unscaled behind a title.
    let node = app.world().get::<Node>(dialog).expect("dialog node");
    assert_eq!(node.padding, UiRect::ZERO, "surface itself is unpadded");
    let sections: Vec<(f32, f32, f32)> = children_of(&app, dialog)
        .into_iter()
        .map(|section| {
            let px = |value: Val| match value {
                Val::Px(px) => px,
                other => panic!("expected pixel padding, got {other:?}"),
            };
            let padding = app
                .world()
                .get::<Node>(section)
                .expect("section wrapper node")
                .padding;
            (px(padding.left), px(padding.top), px(padding.bottom))
        })
        .collect();
    // Scaled edges are 7.9999995 (the ⅓ lerp), within tolerance of 8.
    let expected = [(8.0, 8.0, 0.0), (8.0, 16.0, 24.0)];
    assert_eq!(sections.len(), expected.len());
    for ((left, top, bottom), (want_left, want_top, want_bottom)) in sections.iter().zip(expected) {
        assert!((left - want_left).abs() < 1e-3, "left {left} ≈ {want_left}");
        assert!((top - want_top).abs() < 1e-3, "top {top} ≈ {want_top}");
        assert!(
            (bottom - want_bottom).abs() < 1e-3,
            "bottom {bottom} ≈ {want_bottom}"
        );
    }
}

#[test]
fn dialog_icon_actions_and_scrollable_sections_spawn() {
    // F09: AlertDialog icon section, `OverflowBar` action row, and the
    // `scrollable` viewport wrapping title/content (`dialog.dart:883-920`).
    let mut app = test_app_with_step(Duration::from_millis(16));
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .icon(bevy_ui_material::Md3IconId::Info)
            .title("Heads up")
            .supporting_text("Body copy that can scroll.")
            .scrollable(true)
            .actions([Md3DialogAction::new("Cancel"), Md3DialogAction::new("OK")])
            .spawn(parent, theme)
    });

    // The scrollable wrapper is a direct child carrying a scroll viewport.
    let viewport_child = children_of(&app, dialog)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<bevy_ui_material::Md3ScrollViewport>(*child)
                .is_some()
        })
        .expect("scrollable viewport child");
    let viewport_node = app
        .world()
        .get::<Node>(viewport_child)
        .expect("viewport node");
    assert_eq!(viewport_node.overflow, bevy::ui::Overflow::scroll_y());

    // Issue #17: the icon glyph must carry the icon-font marker, otherwise
    // the font override never applies and the Material symbol renders as a
    // missing-glyph box.
    let icon_glyph = subtree(&app, viewport_child)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<bevy_ui_material::Md3ButtonIcon>(*entity)
                .is_some()
        })
        .expect("icon glyph inside the scrollable viewport");
    assert_eq!(
        app.world()
            .get::<bevy_ui_material::Md3ButtonIcon>(icon_glyph)
            .expect("icon marker")
            .icon,
        bevy_ui_material::Md3IconId::Info,
        "the dialog icon text node carries Md3ButtonIcon"
    );

    // The action row carries the foundation OverflowBar state.
    let row = children_of(&app, dialog)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<bevy_ui_foundation::OverflowBarNode>(*child)
                .is_some()
        })
        .expect("overflow action row");
    let buttons = children_of(&app, row);
    assert_eq!(buttons.len(), 2, "both actions spawn inside the row");

    // Activating OK dismisses the dialog as a programmatic (action) close.
    let dismissals = observe_dismissed(&mut app, dialog);
    let ok = buttons[1];
    app.world_mut().trigger(Activate { entity: ok });
    app.update();
    assert!(
        !app.world()
            .get::<Md3DialogState>(dialog)
            .expect("state")
            .open,
        "activating an action closes the dialog"
    );
    assert_eq!(dismiss_log(&dismissals), vec![DismissReason::Programmatic]);
}

/// WP-3: `spawn_with_content` mounts the host subtree inside the same
/// scrim/surface tree as the string sections (Flutter `Dialog(child:)`,
/// `dialog.dart:83`); the custom content counts as the content section,
/// so the title above it ends flush (bottom padding 0,
/// `dialog.dart:825-832`), and the subtree itself is unpadded (host-owned).
#[test]
fn dialog_spawn_with_content_mounts_custom_subtree_after_title() {
    let mut app = test_app();
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Custom")
            .actions([Md3DialogAction::new("OK")])
            .spawn_with_content(parent, theme, |content, _dialog| {
                content.spawn((
                    Node {
                        padding: UiRect::all(Val::Px(4.0)),
                        ..Node::default()
                    },
                    bevy::ui::widget::Text::new("Host body"),
                ));
            })
    });

    assert!(
        has_text(&app, dialog, "Host body"),
        "custom content subtree is mounted inside the dialog surface"
    );
    let sections = children_of(&app, dialog);
    assert_eq!(
        sections.len(),
        3,
        "title wrapper, shrinkable content wrapper, action row"
    );
    let title_node = app.world().get::<Node>(sections[0]).expect("title node");
    assert_eq!(
        title_node.padding.bottom,
        Val::Px(0.0),
        "title ends flush above custom content"
    );
    // WP-21-1/D3: custom content rides in the flexible content wrapper
    // (`min_height: 0`, `flex_shrink: 1` — Flutter's `Flexible` content,
    // `dialog.dart:920-931`) instead of directly on the surface.
    let wrapper_node = app
        .world()
        .get::<Node>(sections[1])
        .expect("content wrapper node");
    assert_eq!(wrapper_node.min_height, Val::Px(0.0));
    assert!(
        (wrapper_node.flex_shrink - 1.0).abs() < 1e-6,
        "content wrapper shrinks, got flex_shrink {}",
        wrapper_node.flex_shrink
    );
    let custom = children_of(&app, sections[1])
        .into_iter()
        .next()
        .expect("custom node inside the content wrapper");
    let custom_node = app.world().get::<Node>(custom).expect("custom node");
    assert_eq!(
        custom_node.padding,
        UiRect::all(Val::Px(4.0)),
        "custom content keeps the host's own padding (no section padding added)"
    );
}

/// WP-3/FE-`SimpleDialog`: options spawn as rows with the selected check
/// glyph, activation emits `Md3SimpleDialogSelected` on the surface (and
/// the stock `Activate` on the marked button), then dismisses; the
/// barrier gate behaves like a basic dialog.
#[test]
fn simple_dialog_options_selected_check_and_activation() {
    use std::sync::{Arc, Mutex};

    let mut app = test_app();
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SimpleDialog::new()
            .title("Select assignment")
            .options([
                Md3SimpleDialogOption::new("treasury", "Treasury department"),
                Md3SimpleDialogOption::new("state", "State department").selected(true),
            ])
            .spawn(parent, theme)
    });

    // Structure (WP-21-1/D2+D3): [title wrapper, shrinkable content
    // wrapper]; the content wrapper holds the scroll viewport pinned
    // below the (surface-level) title, and the viewport holds the options
    // column whose padding is the effective SimpleDialog contentPadding
    // (top 12 fixed with a title, bottom 16, sides 0 —
    // `dialog.dart:1171,1335-1343`).
    let sections = children_of(&app, dialog);
    assert_eq!(sections.len(), 2, "title wrapper + content wrapper");
    assert_eq!(
        app.world()
            .get::<Node>(sections[0])
            .expect("title node")
            .padding,
        UiRect::new(Val::Px(24.0), Val::Px(24.0), Val::Px(24.0), Val::Px(0.0)),
        "simple-dialog title ends flush above the options"
    );
    let viewport = children_of(&app, sections[1])
        .into_iter()
        .next()
        .expect("scroll viewport inside the content wrapper");
    assert!(
        app.world()
            .get::<bevy_ui_material::Md3ScrollViewport>(viewport)
            .is_some(),
        "options live in a foundation scroll viewport"
    );
    let viewport_node = app.world().get::<Node>(viewport).expect("viewport node");
    assert_eq!(viewport_node.overflow, bevy::ui::Overflow::scroll_y());
    assert_eq!(
        viewport_node.min_height,
        Val::Px(0.0),
        "viewport can shrink inside the capped dialog surface"
    );
    let column = children_of(&app, viewport)
        .into_iter()
        .next()
        .expect("options column inside the viewport");
    assert_eq!(
        app.world()
            .get::<Node>(column)
            .expect("column node")
            .padding,
        UiRect::new(Val::Px(0.0), Val::Px(0.0), Val::Px(12.0), Val::Px(16.0)),
        "contentPadding fromLTRB(0, 12, 0, 16)"
    );

    let rows = children_of(&app, column);
    assert_eq!(rows.len(), 2, "one row per option");
    assert_eq!(
        app.world().get::<Node>(rows[0]).expect("row node").padding,
        UiRect::new(Val::Px(24.0), Val::Px(24.0), Val::Px(8.0), Val::Px(8.0)),
        "SimpleDialogOption padding symmetric(vertical: 8, horizontal: 24)"
    );

    // Selected check: the second row's leading slot carries the check
    // glyph (`Icons.check`, U+E5CA); the first row's slot stays empty so
    // labels keep their alignment.
    let selected_slot = children_of(&app, rows[1])[0];
    let glyphs = children_of(&app, selected_slot);
    assert_eq!(glyphs.len(), 1, "selected option shows the check glyph");
    assert_eq!(
        app.world()
            .get::<bevy::ui::widget::Text>(glyphs[0])
            .expect("glyph text")
            .0,
        "\u{E5CA}"
    );
    // Issue #17: the check glyph is an icon text node too, so it needs the
    // same icon-font marker as the dialog icon section.
    assert_eq!(
        app.world()
            .get::<bevy_ui_material::Md3ButtonIcon>(glyphs[0])
            .expect("check icon marker")
            .icon,
        bevy_ui_material::Md3IconId::Check,
        "the selected-option check carries Md3ButtonIcon"
    );
    assert!(
        children_of(&app, children_of(&app, rows[0])[0]).is_empty(),
        "unselected option reserves the slot without a glyph"
    );

    // Option buttons in option order, identified by their marker.
    let mut buttons: Vec<(usize, String, bool, Entity)> = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Md3SimpleDialogOptionButton)>();
        query
            .iter(world)
            .map(|(entity, marker)| {
                (
                    marker.index,
                    marker.option_id.clone(),
                    marker.selected,
                    entity,
                )
            })
            .collect()
    };
    buttons.sort_by_key(|(index, ..)| *index);
    assert_eq!(buttons.len(), 2);
    assert_eq!(buttons[0].1, "treasury");
    assert!(!buttons[0].2);
    assert_eq!(buttons[1].1, "state");
    assert!(buttons[1].2, "second option spawned selected");

    let selected_log: Arc<Mutex<Vec<(String, usize)>>> = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&selected_log);
    app.world_mut()
        .entity_mut(dialog)
        .observe(move |event: On<Md3SimpleDialogSelected>| {
            log.lock()
                .expect("selected log mutex")
                .push((event.option_id.clone(), event.index));
        });
    let dismissals = observe_dismissed(&mut app, dialog);

    app.world_mut().trigger(Activate {
        entity: buttons[1].3,
    });
    app.update();

    assert_eq!(
        *selected_log.lock().expect("selected log mutex"),
        vec![("state".to_owned(), 1)],
        "activation emits Md3SimpleDialogSelected with the option id"
    );
    assert!(
        !app.world()
            .get::<Md3DialogState>(dialog)
            .expect("dialog state")
            .open,
        "activation dismisses by default (Navigator.pop analogue)"
    );
    assert_eq!(dismiss_log(&dismissals), vec![DismissReason::Programmatic]);

    // Barrier gate like a basic dialog: a non-dismissible simple dialog
    // ignores the scrim activation.
    let locked = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SimpleDialog::new()
            .title("Locked")
            .dismissible(false)
            .option(Md3SimpleDialogOption::new("only", "Only"))
            .spawn(parent, theme)
    });
    let locked_scrim = scrim_for(&mut app, locked);
    app.world_mut().trigger(Activate {
        entity: locked_scrim,
    });
    app.update();
    assert!(
        app.world()
            .get::<Md3DialogState>(locked)
            .expect("locked state")
            .open,
        "dismissible(false) blocks the barrier path for simple dialogs too"
    );
}

/// WP-3: a simple-dialog option with `closes_dialog(false)` emits the
/// selection event but keeps the dialog open (Flutter `onPressed`
/// decides, `dialog.dart:1055-1074,616`).
#[test]
fn simple_dialog_option_can_keep_dialog_open() {
    use std::sync::{Arc, Mutex};

    let mut app = test_app();
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SimpleDialog::new()
            .title("Pick")
            .option(Md3SimpleDialogOption::new("stay", "Stay open").closes_dialog(false))
            .spawn(parent, theme)
    });
    let button = {
        let world = app.world_mut();
        let mut query =
            world.query_filtered::<Entity, bevy::ecs::query::With<Md3SimpleDialogOptionButton>>();
        query.iter(world).next().expect("option button")
    };
    let selected_log: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&selected_log);
    app.world_mut()
        .entity_mut(dialog)
        .observe(move |event: On<Md3SimpleDialogSelected>| {
            log.lock()
                .expect("selected log mutex")
                .push(event.option_id.clone());
        });
    let dismissals = observe_dismissed(&mut app, dialog);

    app.world_mut().trigger(Activate { entity: button });
    app.update();

    assert_eq!(
        *selected_log.lock().expect("selected log mutex"),
        vec!["stay".to_owned()]
    );
    assert!(
        app.world()
            .get::<Md3DialogState>(dialog)
            .expect("dialog state")
            .open,
        "closes_dialog(false) keeps the dialog open"
    );
    assert!(dismiss_log(&dismissals).is_empty());
}

/// Re-audit F04 (same files as WP-3): dialog actions carry an id,
/// activation emits `Md3DialogActionActivated` before any dismissal,
/// and `closes_dialog(false)` keeps the dialog open for the host.
#[test]
fn dialog_action_id_and_closes_opt_out() {
    use std::sync::{Arc, Mutex};

    let mut app = test_app();
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Confirm")
            .actions([
                Md3DialogAction::new("Cancel")
                    .id("cancel")
                    .closes_dialog(false),
                Md3DialogAction::new("OK").id("ok"),
            ])
            .spawn(parent, theme)
    });

    let row = children_of(&app, dialog)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<bevy_ui_foundation::OverflowBarNode>(*child)
                .is_some()
        })
        .expect("action row");
    // M3 actions padding lands on the row (`dialog.dart:1993`).
    assert_eq!(
        app.world().get::<Node>(row).expect("row node").padding,
        UiRect::new(Val::Px(24.0), Val::Px(24.0), Val::Px(0.0), Val::Px(24.0))
    );
    let buttons = children_of(&app, row);
    assert_eq!(buttons.len(), 2);

    let activations: Arc<Mutex<Vec<(Option<String>, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&activations);
    app.world_mut()
        .entity_mut(dialog)
        .observe(move |event: On<Md3DialogActionActivated>| {
            log.lock()
                .expect("action log mutex")
                .push((event.action_id.clone(), event.label.clone()));
        });
    let dismissals = observe_dismissed(&mut app, dialog);

    // Cancel: identified, but the dialog stays open.
    app.world_mut().trigger(Activate { entity: buttons[0] });
    app.update();
    assert_eq!(
        *activations.lock().expect("action log mutex"),
        vec![(Some("cancel".to_owned()), "Cancel".to_owned())]
    );
    assert!(
        app.world()
            .get::<Md3DialogState>(dialog)
            .expect("dialog state")
            .open,
        "closes_dialog(false) keeps the dialog open"
    );
    assert!(dismiss_log(&dismissals).is_empty());

    // OK: default behaviour — event, then dismissal.
    app.world_mut().trigger(Activate { entity: buttons[1] });
    app.update();
    assert_eq!(
        activations.lock().expect("action log mutex").len(),
        2,
        "second activation also reported"
    );
    assert!(
        !app.world()
            .get::<Md3DialogState>(dialog)
            .expect("dialog state")
            .open,
        "default action closes the dialog"
    );
    assert_eq!(dismiss_log(&dismissals), vec![DismissReason::Programmatic]);
}

/// WP-21-1/D2: a long `SimpleDialog` option list lives in the scroll
/// viewport below the pinned title (Flutter's `Flexible` +
/// `SingleChildScrollView`, `dialog.dart:1336-1351`), so every option is
/// spawned and reachable instead of overflowing the scrim; the dialog
/// surface itself is height-capped (D3).
#[test]
fn simple_dialog_long_option_list_scrolls_below_pinned_title() {
    let mut app = test_app();
    let options: Vec<Md3SimpleDialogOption> = (0..30)
        .map(|index| Md3SimpleDialogOption::new(format!("opt-{index}"), format!("Option {index}")))
        .collect();
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SimpleDialog::new()
            .title("Pick one")
            .options(options)
            .spawn(parent, theme)
    });

    // D3 cap on the surface: basic dialogs never exceed the scrim box.
    let surface = app.world().get::<Node>(dialog).expect("dialog node");
    assert_eq!(surface.max_height, Val::Percent(100.0));
    assert_eq!(surface.min_height, Val::Px(0.0));

    // Title pinned at surface level (first child), viewport below it.
    let sections = children_of(&app, dialog);
    assert_eq!(sections.len(), 2, "title wrapper + content wrapper");
    let viewport = children_of(&app, sections[1])
        .into_iter()
        .next()
        .expect("scroll viewport");
    assert_eq!(
        app.world()
            .get::<Node>(viewport)
            .expect("viewport")
            .overflow,
        bevy::ui::Overflow::scroll_y()
    );
    let column = children_of(&app, viewport)
        .into_iter()
        .next()
        .expect("options column");
    assert_eq!(
        children_of(&app, column).len(),
        30,
        "every option row spawns inside the scrollable column"
    );

    let mut buttons = Vec::new();
    let world = app.world_mut();
    let mut query = world.query::<&Md3SimpleDialogOptionButton>();
    for marker in query.iter(world) {
        buttons.push(marker.index);
    }
    buttons.sort_unstable();
    assert_eq!(buttons, (0..30).collect::<Vec<_>>());
}

/// WP-21-1/D4 rest: `Md3SimpleDialog::theme_data` forwards the
/// `DialogThemeData` to the inner dialog (barrier colour resolves
/// widget/theme like `Md3Dialog`, `dialog_theme.dart:355-398`).
#[test]
fn simple_dialog_theme_data_reaches_the_scrim() {
    let mut app = test_app_with_step(Duration::from_millis(200));
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SimpleDialog::new()
            .title("Themed")
            .options([Md3SimpleDialogOption::new("a", "A")])
            .theme_data(bevy_ui_material::Md3DialogThemeData {
                barrier_color: Some(bevy::color::Color::BLACK.with_alpha(0.25)),
                ..bevy_ui_material::Md3DialogThemeData::default()
            })
            .spawn(parent, theme)
    });
    settle_frames(&mut app, 3);
    let scrim = scrim_for(&mut app, dialog);
    let alpha = background_alpha(&app, scrim);
    assert!(
        (alpha - 0.25).abs() < 1e-3,
        "theme barrier colour wins over the black54 default, got {alpha}"
    );
}
/// A settled default dialog scrim re-solves its alpha when the theme
/// flips light/dark (the solve is scheme-dependent: ~0.58 light,
/// ~0.40 dark), matching a fresh spawn in the new theme; an explicit
/// barrier colour stays verbatim across the switch.
#[test]
fn dialog_scrim_alpha_resolves_on_theme_switch() {
    use bevy_ui_material::foundations::theme::ThemeMode;

    let solved = |app: &bevy::app::App| {
        let scheme = current_theme(app).color_scheme();
        bevy_ui_material::foundations::state_layer::srgb_matched_alpha(
            scheme.color(SemanticToken::Scrim),
            scheme.surface,
            DIALOG_BARRIER_ALPHA,
        )
    };
    for from_dark in [false, true] {
        let mut app = test_app_with_step(Duration::from_millis(16));
        app.world_mut().resource_mut::<Md3Theme>().mode = if from_dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        let dialog = spawn_ui_frame(&mut app, |parent, theme| {
            Md3Dialog::new().title("Switch").spawn(parent, theme)
        });
        settle_frames(&mut app, 14);
        let scrim = scrim_for(&mut app, dialog);
        assert!(
            (background_alpha(&app, scrim) - solved(&app)).abs() < 1e-4,
            "spawn solves against the {from_dark} scheme"
        );

        app.world_mut().resource_mut::<Md3Theme>().mode = if from_dark {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
        settle_frames(&mut app, 4);
        let switched_alpha = background_alpha(&app, scrim);
        assert!(
            (switched_alpha - solved(&app)).abs() < 1e-4,
            "open dialog re-solves after the switch, got {switched_alpha}, want {}",
            solved(&app)
        );

        let fresh = spawn_ui_frame(&mut app, |parent, theme| {
            Md3Dialog::new().title("Fresh").spawn(parent, theme)
        });
        settle_frames(&mut app, 14);
        let fresh_scrim = scrim_for(&mut app, fresh);
        let fresh_alpha = background_alpha(&app, fresh_scrim);
        assert!(
            (switched_alpha - fresh_alpha).abs() < 1e-4,
            "switched dialog matches a fresh spawn in the new theme"
        );
    }

    // Explicit barrier colour: verbatim in both themes.
    let mut app = test_app_with_step(Duration::from_millis(16));
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Explicit")
            .barrier_color(bevy::color::Color::BLACK.with_alpha(0.25))
            .spawn(parent, theme)
    });
    settle_frames(&mut app, 14);
    let scrim = scrim_for(&mut app, dialog);
    app.world_mut().resource_mut::<Md3Theme>().mode = ThemeMode::Dark;
    settle_frames(&mut app, 4);
    assert!(
        (background_alpha(&app, scrim) - 0.25).abs() < 1e-4,
        "explicit barrier colour is not re-solved on theme switch"
    );
}
