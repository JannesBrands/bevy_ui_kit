//! Pressed-fill corner radii of dialog actions and action-sheet
//! rows: each fill takes the card clip radius only at the corners
//! it touches (first/last, side-by-side and stacked, single action,
//! RTL, sheet first/last row and Cancel).

#![allow(clippy::module_name_repetitions)]

use super::common::{containment_test_app, descendants_with};
use super::spawn_in_root;
use bevy::ecs::entity::Entity;
use bevy::ui::{Node, Val};
use bevy_ui_cupertino::components::containment::{
    ACTION_SHEET_CANCEL_CORNER_RADIUS_DP, ACTION_SHEET_CORNER_RADIUS_DP, CupertinoActionSheet,
    CupertinoActionSheetAction, CupertinoActionSheetActionButton, CupertinoAlertDialog,
    CupertinoDialogAction, CupertinoDialogActionButton, DIALOG_CLIP_RADIUS_DP,
};
use bevy_ui_cupertino::foundations::theme::{CupertinoTextDirection, CupertinoThemeData};

fn radii_of<M: bevy::ecs::component::Component>(
    app: &bevy::app::App,
    root: Entity,
) -> Vec<bevy::ui::BorderRadius> {
    descendants_with::<M>(app, root)
        .iter()
        .map(|entity| app.world().get::<Node>(*entity).unwrap().border_radius)
        .collect()
}

const fn corner(radius: f32) -> bevy::ui::CornerRadius {
    bevy::ui::CornerRadius::circular(Val::Px(radius))
}

const fn radii(tl: f32, tr: f32, br: f32, bl: f32) -> bevy::ui::BorderRadius {
    bevy::ui::BorderRadius {
        top_left: corner(tl),
        top_right: corner(tr),
        bottom_right: corner(br),
        bottom_left: corner(bl),
    }
}

#[test]
fn dialog_action_radii_match_card_corners() {
    // Two side-by-side actions under content (LTR): only the
    // bottom outer corners carry the card radius.
    let mut app = containment_test_app();
    let root = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .title("Title")
            .content("Body")
            .action(CupertinoDialogAction::new("One"))
            .action(CupertinoDialogAction::new("Two"))
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        radii_of::<CupertinoDialogActionButton>(&app, root),
        vec![
            radii(0.0, 0.0, 0.0, DIALOG_CLIP_RADIUS_DP),
            radii(0.0, 0.0, DIALOG_CLIP_RADIUS_DP, 0.0),
        ]
    );

    // RTL mirrors the row: the first action sits at the right.
    let mut app = containment_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = CupertinoTextDirection::Rtl;
    let root = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .title("Title")
            .action(CupertinoDialogAction::new("One"))
            .action(CupertinoDialogAction::new("Two"))
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        radii_of::<CupertinoDialogActionButton>(&app, root),
        vec![
            radii(0.0, 0.0, DIALOG_CLIP_RADIUS_DP, 0.0),
            radii(0.0, 0.0, 0.0, DIALOG_CLIP_RADIUS_DP),
        ],
        "RTL row start is the visual right"
    );

    // A single action takes both bottom corners (and both top
    // corners when no content sits above it).
    let mut app = containment_test_app();
    let root = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .title("Title")
            .action(CupertinoDialogAction::new("OK"))
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        radii_of::<CupertinoDialogActionButton>(&app, root),
        vec![radii(
            0.0,
            0.0,
            DIALOG_CLIP_RADIUS_DP,
            DIALOG_CLIP_RADIUS_DP
        )]
    );

    let mut app = containment_test_app();
    let root = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .action(CupertinoDialogAction::new("OK"))
            .spawn(commands, parent, theme)
    });
    let r = DIALOG_CLIP_RADIUS_DP;
    assert_eq!(
        radii_of::<CupertinoDialogActionButton>(&app, root),
        vec![radii(r, r, r, r)],
        "a lone action with no content fills the whole card"
    );

    // Stacked actions: only the last row touches the card bottom.
    let mut app = containment_test_app();
    let root = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .title("Title")
            .action(CupertinoDialogAction::new("One"))
            .action(CupertinoDialogAction::new("Two"))
            .action(CupertinoDialogAction::new("Three"))
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        radii_of::<CupertinoDialogActionButton>(&app, root),
        vec![
            bevy::ui::BorderRadius::ZERO,
            bevy::ui::BorderRadius::ZERO,
            radii(0.0, 0.0, r, r),
        ]
    );
}

#[test]
fn action_sheet_radii_match_card_corners() {
    // With content: first row square, last row takes the main
    // card's bottom corners, Cancel fills its own card.
    let mut app = containment_test_app();
    let root = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoActionSheet::new()
            .title("Title")
            .action(CupertinoActionSheetAction::new("One"))
            .action(CupertinoActionSheetAction::new("Two"))
            .cancel(CupertinoActionSheetAction::new("Cancel"))
            .spawn(commands, parent, theme)
    });
    let buttons = descendants_with::<CupertinoActionSheetActionButton>(&app, root);
    let radius_of = |entity: &Entity| app.world().get::<Node>(*entity).unwrap().border_radius;
    let main_r = ACTION_SHEET_CORNER_RADIUS_DP;
    let cancel_r = ACTION_SHEET_CANCEL_CORNER_RADIUS_DP;
    let cancel = buttons
        .iter()
        .find(|entity| {
            app.world()
                .get::<CupertinoActionSheetActionButton>(**entity)
                .is_some_and(|marker| marker.is_cancel)
        })
        .expect("cancel button");
    let mains: Vec<Entity> = buttons
        .iter()
        .copied()
        .filter(|entity| {
            !app.world()
                .get::<CupertinoActionSheetActionButton>(*entity)
                .is_some_and(|marker| marker.is_cancel)
        })
        .collect();
    assert_eq!(
        radius_of(cancel),
        radii(cancel_r, cancel_r, cancel_r, cancel_r)
    );
    assert_eq!(
        mains.iter().map(radius_of).collect::<Vec<_>>(),
        vec![
            bevy::ui::BorderRadius::ZERO,
            radii(0.0, 0.0, main_r, main_r)
        ]
    );

    // No content: the first row touches the card top.
    let mut app = containment_test_app();
    let root = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoActionSheet::new()
            .action(CupertinoActionSheetAction::new("One"))
            .action(CupertinoActionSheetAction::new("Two"))
            .spawn(commands, parent, theme)
    });
    let buttons = descendants_with::<CupertinoActionSheetActionButton>(&app, root);
    let got: Vec<bevy::ui::BorderRadius> = buttons
        .iter()
        .map(|entity| app.world().get::<Node>(*entity).unwrap().border_radius)
        .collect();
    assert_eq!(
        got,
        vec![
            radii(main_r, main_r, 0.0, 0.0),
            radii(0.0, 0.0, main_r, main_r)
        ]
    );
}
