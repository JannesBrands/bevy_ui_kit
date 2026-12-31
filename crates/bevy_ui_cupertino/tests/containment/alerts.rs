//! Alerts tests, split from `containment`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::{PointerPress, PointerRelease};
use bevy::picking::pointer::PointerButton;
use bevy::text::{
    Font, FontSize, FontSource, FontWeight, Justify, TextColor, TextFont, TextLayout,
};
use bevy::ui::{BackgroundColor, FlexDirection, JustifyContent, Node, UiTransform, Val};

use bevy_ui_cupertino::components::containment::{
    ACTION_SHEET_BACKGROUND_COLOR, ACTION_SHEET_CANCEL_COLOR, ACTION_SHEET_CANCEL_CORNER_RADIUS_DP,
    ACTION_SHEET_CANCEL_GAP_DP, ACTION_SHEET_CONTENT_TEXT_COLOR, ACTION_SHEET_CORNER_RADIUS_DP,
    ACTION_SHEET_EDGE_PADDING_DP, CUPERTINO_MODAL_BARRIER_COLOR, CupertinoActionSheet,
    CupertinoActionSheetAction, CupertinoActionSheetActionButton, CupertinoActionSheetActionLabel,
    CupertinoActionSheetBarrier, CupertinoActionSheetCancel, CupertinoActionSheetCancelGap,
    CupertinoActionSheetGroup, CupertinoActionSheetRoot, CupertinoActionSheetState,
    CupertinoActionSheetText, CupertinoActionSheetTextRole, CupertinoAlertDialog,
    CupertinoAlertDialogRoot, CupertinoAlertDialogState, CupertinoAlertDialogSurface,
    CupertinoAlertDialogText, CupertinoAlertDialogTextRole, CupertinoDialogAction,
    CupertinoDialogActionActivated, CupertinoDialogActionButton, CupertinoDialogActionDivider,
    CupertinoDialogActionLabel, CupertinoDialogActionOrientation, CupertinoDialogActions,
    CupertinoPopupSurface, CupertinoPopupSurfaceRoot, DIALOG_ACTION_FONT_SIZE,
    DIALOG_ACTION_MIN_HEIGHT_DP, DIALOG_ACTION_PRESSED_COLOR, DIALOG_CLIP_RADIUS_DP,
    DIALOG_DIVIDER_THICKNESS_DP, DIALOG_ENTRY_SCALE, DIALOG_SURFACE_COLOR, DIALOG_WIDTH_DP,
    POPUP_SURFACE_CORNER_RADIUS_DP, POPUP_SURFACE_DEFAULT_BLUR_SIGMA, dialog_action_orientation,
};
use bevy_ui_cupertino::foundation::UiOpacity;
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::theme::{CupertinoBgColor, CupertinoThemeData};

use super::common::{
    children_of, containment_test_app, descendants, descendants_with, find_component,
    find_descendant_with, text_content, theme, tick,
};
use super::{activate, pointer, spawn_in_root};

/// Settles a presented dialog's entry spring (WP-5/A-07: the bundled
/// foundation opacity propagation dims descendants by the entry
/// progress, so colour asserts must run after the fade completes).
fn settle_dialog(app: &mut bevy::app::App) {
    for _ in 0..25 {
        tick(app, Duration::from_millis(100));
    }
}

/// Collects every event of type `$event` triggered on `$target`.
macro_rules! collect_events {
    ($app:ident, $target:expr, $event:ty) => {{
        let sink: Arc<Mutex<Vec<$event>>> = Arc::new(Mutex::new(Vec::new()));
        let handle = Arc::clone(&sink);
        $app.world_mut()
            .entity_mut($target)
            .observe(move |event: On<$event>| {
                handle.lock().unwrap().push((*event).clone());
            });
        sink
    }};
}

// ---------------------------------------------------------------------------
// Alert dialogs
// ---------------------------------------------------------------------------

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "single cohesive end-to-end scenario; splitting would thread fixtures through helpers"
)]
fn dialog_two_actions_are_horizontal() {
    let mut app = containment_test_app();
    let surface = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .title("Title")
            .content("Content")
            .action(CupertinoDialogAction::new("Cancel"))
            .action(CupertinoDialogAction::new("OK").default_action(true))
            .spawn(commands, parent, theme)
    });
    settle_dialog(&mut app);

    assert!(
        app.world()
            .get::<CupertinoAlertDialogSurface>(surface)
            .is_some()
    );
    let node = app.world().get::<Node>(surface).unwrap();
    assert_eq!(node.width, Val::Px(DIALOG_WIDTH_DP));
    assert_eq!(
        app.world()
            .get::<Node>(surface)
            .unwrap()
            .border_radius
            .top_left
            .x,
        // Effective clip radius 13 (CupertinoPopupSurface), not the
        // nominal 14 (`cupertino/dialog.dart:577`).
        Val::Px(DIALOG_CLIP_RADIUS_DP)
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(surface).unwrap().0,
        theme(&app).resolved_color(
            &bevy_ui_cupertino::components::containment::solved_dialog_surface_color(
                &theme(&app),
                false
            )
        )
    );
    // The presenting route owns the scrim: the barrier starts fully
    // transparent at progress 0 and fades in with the entry spring
    // (`route.dart` barrier `0x33000000`); settled above, it carries
    // the full barrier alpha (51/255 = 0.2).
    let overlay = app.world().get::<ChildOf>(surface).unwrap().parent();
    assert!(
        app.world()
            .get::<CupertinoAlertDialogRoot>(overlay)
            .is_some()
    );
    // The settled barrier is the 0x33 scrim exact-solved against
    // the white scaffold (Flutter's sRGB blend lands on 204 grey;
    // the linear solve lands there at alpha 0.3962...).
    let solved_barrier_alpha = bevy_ui_cupertino::foundation::srgb_exact_color(
        Color::srgba_u8(0, 0, 0, 0x33),
        theme(&app).resolved_scaffold_background_color(),
        f32::from(0x33_u8) / 255.0,
    )
    .alpha();
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(overlay)
            .unwrap()
            .0
            .alpha(),
        solved_barrier_alpha,
        "settled barrier alpha (0x33 solved on the scaffold)"
    );

    let actions = find_descendant_with::<CupertinoDialogActions>(&app, surface).unwrap();
    assert_eq!(
        app.world()
            .get::<CupertinoDialogActions>(actions)
            .unwrap()
            .orientation,
        CupertinoDialogActionOrientation::Horizontal
    );
    assert_eq!(
        app.world().get::<Node>(actions).unwrap().flex_direction,
        FlexDirection::Row
    );
    assert_eq!(
        app.world().get::<Node>(actions).unwrap().border.top,
        Val::Px(DIALOG_DIVIDER_THICKNESS_DP)
    );
    assert_eq!(
        descendants_with::<CupertinoDialogActionButton>(&app, actions).len(),
        2
    );
    let dividers = descendants_with::<CupertinoDialogActionDivider>(&app, actions);
    assert_eq!(dividers.len(), 1);
    assert!(
        app.world()
            .get::<CupertinoDialogActionDivider>(dividers[0])
            .unwrap()
            .vertical
    );

    let title = descendants_with::<CupertinoAlertDialogText>(&app, surface)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<CupertinoAlertDialogText>(*entity)
                .unwrap()
                .role
                == CupertinoAlertDialogTextRole::Title
        })
        .unwrap();
    assert_eq!(text_content(&app, title).unwrap_or_default(), "Title");
    assert_eq!(
        app.world().get::<TextFont>(title).unwrap().font_size,
        FontSize::Px(17.0)
    );
    let content = descendants_with::<CupertinoAlertDialogText>(&app, surface)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<CupertinoAlertDialogText>(*entity)
                .unwrap()
                .role
                == CupertinoAlertDialogTextRole::Content
        })
        .unwrap();
    assert_eq!(text_content(&app, content).unwrap_or_default(), "Content");
    assert_eq!(
        app.world().get::<TextFont>(content).unwrap().font_size,
        FontSize::Px(13.0)
    );
    // Flutter centres dialog title and message text
    // (`_CupertinoAlertContentSection` in `cupertino/dialog.dart` sets
    // `textAlign: TextAlign.center` on both).
    assert_eq!(
        app.world().get::<TextLayout>(title).unwrap().justify,
        Justify::Center
    );
    assert_eq!(
        app.world().get::<TextLayout>(content).unwrap().justify,
        Justify::Center
    );
}

#[test]
fn dialog_two_actions_row_mirrors_in_rtl() {
    // #375: Flutter lays the first horizontal action slot at the
    // right in RTL (`cupertino/dialog.dart:2549-2570`), so the
    // actions row is `RowReverse` in RTL and `Row` in LTR; a
    // runtime direction flip re-mirrors it. Before the fix the row
    // was always `Row` while the corner radii already assumed the
    // mirrored row.
    let mut app = containment_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = bevy_ui_cupertino::foundations::theme::CupertinoTextDirection::Rtl;
    let surface = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .title("Title")
            .action(CupertinoDialogAction::new("One"))
            .action(CupertinoDialogAction::new("Two"))
            .spawn(commands, parent, theme)
    });
    let actions = find_descendant_with::<CupertinoDialogActions>(&app, surface).unwrap();
    assert_eq!(
        app.world().get::<Node>(actions).unwrap().flex_direction,
        FlexDirection::RowReverse,
        "RTL two-action row starts at the right"
    );
    app.update();
    assert_eq!(
        app.world().get::<Node>(actions).unwrap().flex_direction,
        FlexDirection::RowReverse,
        "stepped RTL row stays mirrored"
    );
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = bevy_ui_cupertino::foundations::theme::CupertinoTextDirection::Ltr;
    app.update();
    assert_eq!(
        app.world().get::<Node>(actions).unwrap().flex_direction,
        FlexDirection::Row,
        "flipping back to LTR un-mirrors the row"
    );
}

#[test]
fn dialog_three_actions_are_vertical() {
    let mut app = containment_test_app();
    let surface = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .action(CupertinoDialogAction::new("One"))
            .action(CupertinoDialogAction::new("Two"))
            .action(CupertinoDialogAction::new("Three"))
            .spawn(commands, parent, theme)
    });
    let actions = find_descendant_with::<CupertinoDialogActions>(&app, surface).unwrap();
    assert_eq!(
        app.world()
            .get::<CupertinoDialogActions>(actions)
            .unwrap()
            .orientation,
        CupertinoDialogActionOrientation::Vertical
    );
    assert_eq!(
        app.world().get::<Node>(actions).unwrap().flex_direction,
        FlexDirection::Column
    );
    assert_eq!(
        descendants_with::<CupertinoDialogActionButton>(&app, actions).len(),
        3
    );
    let dividers = descendants_with::<CupertinoDialogActionDivider>(&app, actions);
    assert_eq!(dividers.len(), 2);
    assert!(dividers.iter().all(|entity| {
        !app.world()
            .get::<CupertinoDialogActionDivider>(*entity)
            .unwrap()
            .vertical
    }));

    assert_eq!(
        dialog_action_orientation(1),
        CupertinoDialogActionOrientation::Horizontal
    );
    assert_eq!(
        dialog_action_orientation(2),
        CupertinoDialogActionOrientation::Horizontal
    );
    assert_eq!(
        dialog_action_orientation(3),
        CupertinoDialogActionOrientation::Vertical
    );
}

#[test]
fn dialog_action_styles() {
    let mut app = containment_test_app();
    let surface = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .action(CupertinoDialogAction::new("Default").default_action(true))
            .action(CupertinoDialogAction::new("Delete").destructive(true))
            .action(CupertinoDialogAction::new("Later"))
            .spawn(commands, parent, theme)
    });
    settle_dialog(&mut app);
    let theme = theme(&app);
    let actions = find_descendant_with::<CupertinoDialogActions>(&app, surface).unwrap();
    let buttons = descendants_with::<CupertinoDialogActionButton>(&app, actions);

    let label_of = |button: Entity| {
        descendants_with::<CupertinoDialogActionLabel>(&app, button)
            .first()
            .copied()
            .unwrap()
    };

    let default = buttons
        .iter()
        .copied()
        .find(|button| {
            app.world()
                .get::<CupertinoDialogActionButton>(*button)
                .unwrap()
                .is_default_action
        })
        .unwrap();
    assert_eq!(
        text_content(&app, label_of(default)).unwrap_or_default(),
        "Default"
    );
    assert_eq!(
        app.world()
            .get::<TextFont>(label_of(default))
            .unwrap()
            .weight,
        FontWeight::SEMIBOLD
    );
    assert_eq!(
        app.world().get::<Node>(default).unwrap().min_height,
        Val::Px(DIALOG_ACTION_MIN_HEIGHT_DP)
    );

    let destructive = buttons
        .iter()
        .copied()
        .find(|button| {
            app.world()
                .get::<CupertinoDialogActionButton>(*button)
                .unwrap()
                .is_destructive_action
        })
        .unwrap();
    assert_eq!(
        app.world()
            .get::<TextColor>(label_of(destructive))
            .unwrap()
            .0,
        theme.resolved_color(&CupertinoColors::SYSTEM_RED)
    );

    let regular = buttons
        .iter()
        .copied()
        .find(|button| {
            let marker = app
                .world()
                .get::<CupertinoDialogActionButton>(*button)
                .unwrap();
            !marker.is_default_action && !marker.is_destructive_action
        })
        .unwrap();
    assert_eq!(
        app.world().get::<TextColor>(label_of(regular)).unwrap().0,
        theme.resolved_primary_color()
    );
    assert_eq!(
        app.world()
            .get::<TextFont>(label_of(regular))
            .unwrap()
            .font_size,
        FontSize::Px(DIALOG_ACTION_FONT_SIZE)
    );
}

#[test]
fn dialog_action_pressed_fill_paints_on_press_and_restores_on_release() {
    let mut app = containment_test_app();
    let surface = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .action(CupertinoDialogAction::new("OK"))
            .spawn(commands, parent, theme)
    });
    settle_dialog(&mut app);
    let action = find_descendant_with::<CupertinoDialogActionButton>(&app, surface).unwrap();
    let theme = theme(&app);
    let hit = HitData::new(Entity::PLACEHOLDER, 0.0, None, None);

    assert_eq!(
        app.world().get::<BackgroundColor>(action).unwrap().0,
        Color::NONE,
        "an idle dialog action is transparent"
    );

    app.world_mut().trigger(PointerPress {
        entity: action,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit.clone(),
        count: 1,
    });
    app.update();
    assert_eq!(
        app.world().get::<BackgroundColor>(action).unwrap().0,
        theme.resolved_color(&DIALOG_ACTION_PRESSED_COLOR),
        "pressing paints the pressed fill"
    );
    assert_eq!(
        app.world().get::<CupertinoBgColor>(action).unwrap().0,
        DIALOG_ACTION_PRESSED_COLOR,
        "the semantic binding follows the painted fill"
    );

    app.world_mut().trigger(PointerRelease {
        entity: action,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit,
    });
    app.update();
    assert_eq!(
        app.world().get::<BackgroundColor>(action).unwrap().0,
        Color::NONE,
        "release restores the transparent idle fill"
    );
}

#[test]
fn dialog_action_emits_event() {
    let mut app = containment_test_app();
    let surface = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .action(CupertinoDialogAction::new("OK"))
            .spawn(commands, parent, theme)
    });
    let action = find_descendant_with::<CupertinoDialogActionButton>(&app, surface).unwrap();
    let events = collect_events!(app, action, CupertinoDialogActionActivated);

    activate(&mut app, action);

    let events = events.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].entity, action);
}

// ---------------------------------------------------------------------------
// Action sheets
// ---------------------------------------------------------------------------

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "single cohesive end-to-end scenario; splitting would thread fixtures through helpers"
)]
fn action_sheet_cancel_is_separated() {
    let mut app = containment_test_app();
    let root = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoActionSheet::new()
            .title("Choose")
            .message("Pick one")
            .action(CupertinoActionSheetAction::new("One"))
            .action(CupertinoActionSheetAction::new("Two").destructive(true))
            .cancel(CupertinoActionSheetAction::new("Cancel"))
            .spawn(commands, parent, theme)
    });
    let theme = theme(&app);

    let group = find_component::<CupertinoActionSheetGroup>(&mut app);
    let cancel = find_component::<CupertinoActionSheetCancel>(&mut app);
    assert_eq!(
        app.world()
            .get::<Node>(group)
            .unwrap()
            .border_radius
            .top_left
            .x,
        Val::Px(ACTION_SHEET_CORNER_RADIUS_DP)
    );
    assert_eq!(
        app.world()
            .get::<Node>(cancel)
            .unwrap()
            .border_radius
            .top_left
            .x,
        // The Cancel card keeps the nominal 14 dp radius
        // (`cupertino/dialog.dart:1688`); the main card clips at 12.
        Val::Px(ACTION_SHEET_CANCEL_CORNER_RADIUS_DP)
    );
    // The translucent sheet fill is exact-solved against the
    // barrier-dimmed scaffold at spawn.
    let dimmed = CUPERTINO_MODAL_BARRIER_COLOR.blend_over(theme.scaffold_background_color);
    let solved_sheet_background = ACTION_SHEET_BACKGROUND_COLOR
        .solved_against_backdrop(&dimmed, |fg, bg, _brightness| {
            bevy_ui_cupertino::foundation::srgb_exact_color(fg, bg, fg.alpha())
        });
    assert_eq!(
        app.world().get::<BackgroundColor>(group).unwrap().0,
        theme.resolved_color(&solved_sheet_background)
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(cancel).unwrap().0,
        theme.resolved_color(&ACTION_SHEET_CANCEL_COLOR)
    );
    assert!(!descendants(&app, group).contains(&cancel));

    let layout = app.world().get::<ChildOf>(cancel).unwrap().parent();
    let layout_children = children_of(&app, layout);
    let group_index = layout_children
        .iter()
        .position(|entity| *entity == group)
        .unwrap();
    let cancel_index = layout_children
        .iter()
        .position(|entity| *entity == cancel)
        .unwrap();
    assert!(group_index < cancel_index);
    assert_eq!(
        app.world().get::<Node>(layout).unwrap().padding.left,
        Val::Px(ACTION_SHEET_EDGE_PADDING_DP)
    );

    let gap = find_component::<CupertinoActionSheetCancelGap>(&mut app);
    let gap_node = app.world().get::<Node>(gap).unwrap();
    assert_eq!(gap_node.height, Val::Px(ACTION_SHEET_CANCEL_GAP_DP));
    let gap_index = children_of(&app, layout)
        .iter()
        .position(|entity| *entity == gap)
        .unwrap();
    assert!(group_index < gap_index && gap_index < cancel_index);

    let cancel_action = descendants_with::<CupertinoActionSheetActionButton>(&app, cancel)
        .into_iter()
        .next()
        .unwrap();
    assert!(
        app.world()
            .get::<CupertinoActionSheetActionButton>(cancel_action)
            .unwrap()
            .is_cancel
    );

    let content = descendants_with::<CupertinoActionSheetText>(&app, group);
    assert_eq!(content.len(), 2);
    assert!(content.iter().any(|entity| {
        app.world()
            .get::<CupertinoActionSheetText>(*entity)
            .unwrap()
            .role
            == CupertinoActionSheetTextRole::Title
    }));
    assert!(content.iter().any(|entity| {
        app.world()
            .get::<CupertinoActionSheetText>(*entity)
            .unwrap()
            .role
            == CupertinoActionSheetTextRole::Message
    }));
    // The content colour is exact-solved against the effective
    // (flattened) sheet background at spawn.
    let effective_sheet_background = solved_sheet_background.blend_over(dimmed);
    let solved_content_color = ACTION_SHEET_CONTENT_TEXT_COLOR
        .solved_against_backdrop(&effective_sheet_background, |fg, bg, _brightness| {
            bevy_ui_cupertino::foundation::srgb_exact_color(fg, bg, fg.alpha())
        });
    for entity in &content {
        assert_eq!(
            app.world().get::<TextColor>(*entity).unwrap().0,
            theme.resolved_color(&solved_content_color)
        );
    }

    assert!(app.world().get::<CupertinoActionSheetRoot>(root).is_some());
    // Flutter's action sheet widget paints no modal barrier (its route does),
    // and it hugs the bottom edge of the available space. The node's required
    // background stays transparent.
    assert_eq!(
        app.world().get::<BackgroundColor>(root).unwrap().0,
        Color::NONE
    );
    let root_node = app.world().get::<Node>(root).unwrap();
    assert_eq!(root_node.flex_direction, FlexDirection::Column);
    assert_eq!(root_node.justify_content, JustifyContent::FlexEnd);
}

#[test]
fn action_sheet_action_emits_event() {
    let mut app = containment_test_app();
    let _root = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoActionSheet::new()
            .action(CupertinoActionSheetAction::new("One"))
            .spawn(commands, parent, theme)
    });
    let action = find_component::<CupertinoActionSheetActionButton>(&mut app);
    let events = collect_events!(app, action, CupertinoDialogActionActivated);

    activate(&mut app, action);

    let events = events.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].entity, action);
}

// ---------------------------------------------------------------------------
// Popup surface
// ---------------------------------------------------------------------------

#[test]
#[allow(
    deprecated,
    reason = "asserts the stored-but-unrendered blur_sigma parity field"
)]
fn popup_surface_fill_and_radius() {
    let mut app = containment_test_app();
    let painted = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoPopupSurface::new().spawn(commands, parent, theme)
    });
    let unpainted = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoPopupSurface::unpainted().spawn(commands, parent, theme)
    });
    let theme = theme(&app);

    assert_eq!(
        app.world().get::<BackgroundColor>(painted).unwrap().0,
        theme.resolved_color(&DIALOG_SURFACE_COLOR)
    );
    assert_eq!(
        app.world()
            .get::<Node>(painted)
            .unwrap()
            .border_radius
            .top_left
            .x,
        Val::Px(POPUP_SURFACE_CORNER_RADIUS_DP)
    );
    let marker = app
        .world()
        .get::<CupertinoPopupSurfaceRoot>(painted)
        .unwrap();
    assert!(marker.surface_painted);
    assert_eq!(marker.blur_sigma, POPUP_SURFACE_DEFAULT_BLUR_SIGMA);

    assert_eq!(
        app.world().get::<BackgroundColor>(unpainted).unwrap().0,
        Color::NONE
    );
    assert!(
        !app.world()
            .get::<CupertinoPopupSurfaceRoot>(unpainted)
            .unwrap()
            .surface_painted
    );
}

#[test]
fn alert_dialog_entry_springs_scale_and_barrier() {
    let mut app = containment_test_app();
    let surface = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .title("Title")
            .action(CupertinoDialogAction::new("OK"))
            .spawn(commands, parent, theme)
    });
    let overlay = app.world().get::<ChildOf>(surface).unwrap().parent();
    let state = app
        .world()
        .get::<CupertinoAlertDialogState>(overlay)
        .unwrap();
    assert_eq!(state.progress(), 0.0);
    assert_eq!(state.scale(), DIALOG_ENTRY_SCALE);
    assert_eq!(state.barrier().alpha(), 0.0);
    // The stored barrier colour is the 0x33 scrim exact-solved
    // against the scaffold so its linear blend over the page lands
    // on Flutter's sRGB 204 grey.
    let solved_barrier = CUPERTINO_MODAL_BARRIER_COLOR.solved_against_backdrop(
        &theme(&app).scaffold_background_color,
        |fg, bg, _brightness| bevy_ui_cupertino::foundation::srgb_exact_color(fg, bg, fg.alpha()),
    );
    assert_eq!(
        state.barrier_color,
        theme(&app).resolved_color(&solved_barrier)
    );

    tick(&mut app, Duration::from_millis(100));

    let state = app
        .world()
        .get::<CupertinoAlertDialogState>(overlay)
        .unwrap();
    assert!(
        (0.4..0.85).contains(&state.progress()),
        "progress {}",
        state.progress()
    );
    assert!(state.scale() > 1.0 && state.scale() < DIALOG_ENTRY_SCALE);
    // Flutter drives the barrier through `ModalRoute.barrierCurve`
    // (`Curves.ease`): alpha follows ease(progress), ahead of the
    // raw spring value the card fade uses.
    let eased = bevy_ui_cupertino::foundation::EasingCurve::Ease.ease(state.progress());
    assert!(
        state
            .barrier_color
            .alpha()
            .mul_add(-eased, state.barrier().alpha())
            .abs()
            < 1e-4,
        "barrier alpha {} vs eased {}",
        state.barrier().alpha(),
        state.barrier_color.alpha() * eased
    );
    assert!(state.barrier().alpha() > 0.0);
    let transform = app.world().get::<UiTransform>(surface).unwrap();
    assert!(transform.scale.x > 1.0 && transform.scale.x < DIALOG_ENTRY_SCALE);
    let opacity = app.world().get::<UiOpacity>(surface).unwrap();
    // The painted opacity is the spring progress solved for the
    // label ink over the dimmed scaffold (linear-space fade).
    let dimmed = CUPERTINO_MODAL_BARRIER_COLOR.blend_over(theme(&app).scaffold_background_color);
    let expected_opacity = bevy_ui_cupertino::foundation::srgb_matched_alpha(
        Color::BLACK,
        theme(&app).resolved_color(&dimmed),
        state.progress(),
    );
    assert!(
        (opacity.0 - expected_opacity).abs() < 1e-4,
        "solved fade opacity {} vs expected {} at progress {}",
        opacity.0,
        expected_opacity,
        state.progress()
    );
    assert!(
        app.world()
            .get::<BackgroundColor>(overlay)
            .unwrap()
            .0
            .alpha()
            > 0.0,
        "barrier fades in with progress"
    );
}

#[test]
fn alert_dialog_inline_preview_has_no_barrier_and_spawns_settled() {
    let mut app = containment_test_app();
    let surface = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .title("Title")
            .action(CupertinoDialogAction::new("OK"))
            .inline_preview(true)
            .spawn(commands, parent, theme)
    });
    let overlay = app.world().get::<ChildOf>(surface).unwrap().parent();
    let state = app
        .world()
        .get::<CupertinoAlertDialogState>(overlay)
        .unwrap();
    // A plain `CupertinoAlertDialog` widget paints no barrier: the barrier
    // belongs to the route, so the inline preview resolves transparent and
    // spawns at its resting presentation (no entry spring).
    assert_eq!(state.barrier_color, Color::NONE);
    assert_eq!(state.barrier().alpha(), 0.0);
    assert_eq!(state.progress(), 1.0);
    assert_eq!(state.scale(), 1.0);
    assert_eq!(
        app.world().get::<UiTransform>(surface).unwrap().scale,
        Vec2::ONE
    );
    assert_eq!(app.world().get::<UiOpacity>(surface).unwrap().0, 1.0);
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(overlay)
            .unwrap()
            .0
            .alpha(),
        0.0
    );

    // An explicit barrier colour still wins over the inline default.
    let mut app = containment_test_app();
    let explicit = Color::srgba(1.0, 0.0, 0.0, 0.25);
    let surface = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .title("Title")
            .barrier_color(explicit)
            .inline_preview(true)
            .spawn(commands, parent, theme)
    });
    let overlay = app.world().get::<ChildOf>(surface).unwrap().parent();
    let state = app
        .world()
        .get::<CupertinoAlertDialogState>(overlay)
        .unwrap();
    assert_eq!(state.barrier_color, explicit);
    assert!(
        CupertinoAlertDialog::new()
            .inline_preview(true)
            .is_inline_preview()
    );
    assert!(!CupertinoAlertDialog::new().is_inline_preview());
}

#[test]
fn action_sheet_entry_slides_up_on_the_standard_spring() {
    let mut app = containment_test_app();
    let root = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoActionSheet::new()
            .title("Choose")
            .action(CupertinoActionSheetAction::new("One"))
            .spawn(commands, parent, theme)
    });
    let state = app.world().get::<CupertinoActionSheetState>(root).unwrap();
    assert_eq!(state.progress(), 0.0);
    assert_eq!(state.translate_y_percent(), 100.0);
    let layout = state.layout;
    let barrier = state.barrier;
    assert!(
        app.world()
            .get::<CupertinoActionSheetBarrier>(barrier)
            .is_some()
    );

    tick(&mut app, Duration::from_millis(100));

    let state = app.world().get::<CupertinoActionSheetState>(root).unwrap();
    assert!(
        (0.4..0.85).contains(&state.progress()),
        "progress {}",
        state.progress()
    );
    assert!(state.translate_y_percent() > 10.0 && state.translate_y_percent() < 70.0);
    let translation = app
        .world()
        .get::<UiTransform>(layout)
        .unwrap()
        .translation
        .y;
    assert_eq!(translation, Val::Percent(state.translate_y_percent()));
    assert!(
        app.world()
            .get::<BackgroundColor>(barrier)
            .unwrap()
            .0
            .alpha()
            > 0.0,
        "barrier fades in with the slide"
    );
}

#[test]
fn action_sheet_inline_preview_has_no_barrier_and_spawns_settled() {
    let mut app = containment_test_app();
    let root = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoActionSheet::new()
            .title("Choose")
            .message("Pick one")
            .action(CupertinoActionSheetAction::new("One"))
            .inline_preview(true)
            .spawn(commands, parent, theme)
    });
    let state = app.world().get::<CupertinoActionSheetState>(root).unwrap();
    // A plain `CupertinoActionSheet` widget paints no barrier (the barrier
    // belongs to `CupertinoModalPopupRoute`) and spawns settled instead of
    // sliding up.
    assert_eq!(state.barrier_color, Color::NONE);
    assert_eq!(state.barrier().alpha(), 0.0);
    assert_eq!(state.progress(), 1.0);
    assert_eq!(state.translate_y_percent(), 0.0);
    assert_eq!(
        app.world()
            .get::<UiTransform>(state.layout)
            .unwrap()
            .translation
            .y,
        Val::Percent(0.0)
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(state.barrier)
            .unwrap()
            .0
            .alpha(),
        0.0
    );
    assert!(
        CupertinoActionSheet::new()
            .inline_preview(true)
            .is_inline_preview()
    );
    assert!(!CupertinoActionSheet::new().is_inline_preview());

    // Title and message are centred, like the shared content section in
    // Flutter's `cupertino/dialog.dart`.
    let texts = descendants_with::<CupertinoActionSheetText>(&app, root);
    assert_eq!(texts.len(), 2);
    for text in texts {
        assert_eq!(
            app.world().get::<TextLayout>(text).unwrap().justify,
            Justify::Center
        );
    }
}

/// The dialog font sync binds the registry font onto title and
/// action-label texts spawned after the registry landed (spawns
/// cannot reach the resource), then stays write-free on idle
/// frames.
#[test]
fn dialog_texts_bind_registry_font_and_stay_idle() {
    let mut app = containment_test_app();
    app.world_mut().init_resource::<bevy::asset::Assets<Font>>();
    let handle: bevy::asset::Handle<Font> = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<Font>>()
        .add(Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Inter-Variable.ttf").to_vec(),
        ));
    app.world_mut().insert_resource(
        bevy_ui_cupertino::foundations::font_registry::CupertinoFontRegistry::new()
            .with_system_fonts(handle.clone(), handle.clone()),
    );
    // Consume the startup theme change so only the Added gate can
    // project after the spawn.
    app.update();
    app.update();
    let surface = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .title("Title")
            .content("Body")
            .action(CupertinoDialogAction::new("OK").default_action(true))
            .spawn(commands, parent, theme)
    });
    app.update();
    let title = find_descendant_with::<CupertinoAlertDialogText>(&app, surface).expect("title");
    let label = find_descendant_with::<CupertinoDialogActionLabel>(&app, surface).expect("label");
    for entity in [title, label] {
        assert_eq!(
            app.world().get::<TextFont>(entity).unwrap().font,
            FontSource::Handle(handle.clone())
        );
    }
    let ticks = |app: &bevy::app::App| {
        (
            app.world()
                .entity(title)
                .get_change_ticks::<TextFont>()
                .unwrap()
                .changed,
            app.world()
                .entity(label)
                .get_change_ticks::<TextFont>()
                .unwrap()
                .changed,
        )
    };
    let settled = ticks(&app);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(settled, ticks(&app), "idle frames must not rewrite fonts");
}

/// The action-sheet font sync binds the registry font onto content
/// texts and action labels, then stays write-free on idle frames.
#[test]
fn action_sheet_texts_bind_registry_font_and_stay_idle() {
    let mut app = containment_test_app();
    app.world_mut().init_resource::<bevy::asset::Assets<Font>>();
    let handle: bevy::asset::Handle<Font> = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<Font>>()
        .add(Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Inter-Variable.ttf").to_vec(),
        ));
    app.world_mut().insert_resource(
        bevy_ui_cupertino::foundations::font_registry::CupertinoFontRegistry::new()
            .with_system_fonts(handle.clone(), handle.clone()),
    );
    // Consume the startup theme change so only the Added gate can
    // project after the spawn.
    app.update();
    app.update();
    let root = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoActionSheet::new()
            .title("Title")
            .message("Body")
            .action(CupertinoActionSheetAction::new("OK"))
            .cancel(CupertinoActionSheetAction::new("Cancel"))
            .spawn(commands, parent, theme)
    });
    app.update();
    let title = descendants_with::<CupertinoActionSheetText>(&app, root)
        .into_iter()
        .next()
        .expect("sheet title");
    let label = find_descendant_with::<CupertinoActionSheetActionLabel>(&app, root).expect("label");
    for entity in [title, label] {
        assert_eq!(
            app.world().get::<TextFont>(entity).unwrap().font,
            FontSource::Handle(handle.clone())
        );
    }
    let ticks = |app: &bevy::app::App| {
        (
            app.world()
                .entity(title)
                .get_change_ticks::<TextFont>()
                .unwrap()
                .changed,
            app.world()
                .entity(label)
                .get_change_ticks::<TextFont>()
                .unwrap()
                .changed,
        )
    };
    let settled = ticks(&app);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(settled, ticks(&app), "idle frames must not rewrite fonts");
}
