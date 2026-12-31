use super::common::{activate, children_of, current_theme, node, px, root, settle, test_app};
use super::descendants;

use bevy::prelude::{Node, Text};
use bevy::ui::Val;

use bevy_ui_material::components::selection::{
    Md3CheckboxListTile, Md3CheckboxState, Md3Chip, Md3ChipBorderOverlay, Md3ChipKind,
    Md3ChipState, Md3DropdownMenu, Md3ListTileControlAffinity, Md3MenuItem, Md3RadioGroupState,
    Md3RadioListTile, Md3SwitchListTile,
};

use bevy_ui_material::components::text_inputs::{
    Md3TextFieldLabelText, Md3TextFieldState, Md3TextFieldSupportingText,
};
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::core::assets::{Md3IconId, material_symbol_glyph};

use bevy_ui_material::core::states::Md3Selected;

use bevy_ui_material::foundations::color::SemanticToken;

use bevy_ui_material::foundations::theme::{
    ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor,
};

/// Ports `filter_chip_test.dart` -> '`FilterChip` can be tapped'.
#[test]
fn filter_chip_toggles_on_activation() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Outdoor", Md3ChipKind::Filter).spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    activate(&mut app, entity);
    let selected = app
        .world()
        .entity(entity)
        .get::<Md3ChipState>()
        .expect("chip state")
        .selected;
    assert!(selected);
    assert!(app.world().entity(entity).get::<Md3Selected>().is_some());
    // The background binding lives on the 32 dp paint child.
    let paint = children_of(&app, entity)[0];
    assert_eq!(
        app.world()
            .entity(paint)
            .get::<ThemeBackgroundColor>()
            .expect("chip background token")
            .0,
        SemanticToken::SecondaryContainer
    );

    activate(&mut app, entity);
    let deselected = app
        .world()
        .entity(entity)
        .get::<Md3ChipState>()
        .expect("chip state")
        .selected;
    assert!(!deselected);
    assert!(app.world().entity(entity).get::<Md3Selected>().is_none());
}

/// Ports `action_chip_test.dart` -> '`ActionChip` can be tapped'.
#[test]
fn assist_chip_does_not_toggle() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Add", Md3ChipKind::Assist).spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    activate(&mut app, entity);
    let state = app
        .world()
        .entity(entity)
        .get::<Md3ChipState>()
        .expect("chip state");
    assert!(!state.selected);
    assert!(app.world().entity(entity).get::<Md3Selected>().is_none());
}

/// Ports `filter_chip_test.dart` -> '`Material3` - `FilterChip` defaults'
/// (unselected side).
#[test]
fn chip_unselected_border_is_outline_variant() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Outdoor", Md3ChipKind::Filter).spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    let paint = children_of(&app, entity)[0];
    // The border binds on the foreground overlay child that paints it
    // over the ink (Flutter's chip `Material` paints its shape border
    // over the ink); the paint node's own border colour stays
    // transparent so the ring blends exactly once.
    let overlay = *children_of(&app, paint)
        .last()
        .expect("chip border overlay is the paint node's last child");
    assert!(
        app.world()
            .entity(overlay)
            .contains::<Md3ChipBorderOverlay>(),
        "border rides the foreground overlay"
    );
    assert_eq!(
        app.world()
            .entity(overlay)
            .get::<ThemeBorderColor>()
            .expect("chip border token")
            .0,
        SemanticToken::OutlineVariant
    );
    assert!(
        app.world()
            .entity(paint)
            .get::<ThemeBorderColor>()
            .is_none(),
        "the paint node carries no border binding of its own"
    );
}

/// Ports `chip_test.dart` -> `RawChip` content padding.
///
/// A chip insets its label 17 dp from the painted edge at text scale 1:
/// Flutter `padding` all(8) (`chip.dart:2543`) plus `labelPadding`
/// horizontal 8 (`chip.dart:2554-2562`), composed at the label offset in
/// `chip.dart:2084`, plus the ink decoration's 1 dp frame. The paint
/// Node carries 16 dp of padding inside its 1 dp border (16 + 1 = 17).
/// An avatar starts at the 8 dp padding (8 dp Node padding inside the
/// border, 9 dp from the painted edge) with `labelPadding` as the gap
/// to the label (`chip.dart:2083-2084`).
#[test]
fn chip_content_padding_matches_raw_chip() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let plain = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Assist", Md3ChipKind::Assist).spawn(&mut commands, parent, &theme)
    };
    let avatar = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Input", Md3ChipKind::Input)
            .avatar()
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    // Padding/geometry live on the painted child (38 dp at standard
    // density); the root carries the 48 dp tap target.
    let plain_root = node(&app, plain);
    assert!((px(plain_root.min_height) - 48.0).abs() < 1e-3);
    let plain_paint = children_of(&app, plain)[0];
    let plain_node = node(&app, plain_paint);
    assert!((px(plain_node.padding.left) - 16.0).abs() < 1e-3);
    assert!((px(plain_node.padding.right) - 16.0).abs() < 1e-3);
    assert!((px(plain_node.column_gap) - 8.0).abs() < 1e-3);
    assert!((px(plain_node.min_height) - 38.0).abs() < 1e-3);

    let avatar_paint = children_of(&app, avatar)[0];
    let avatar_node = node(&app, avatar_paint);
    assert!((px(avatar_node.padding.left) - 8.0).abs() < 1e-3);
    assert!((px(avatar_node.padding.right) - 16.0).abs() < 1e-3);
    assert!((px(avatar_node.column_gap) - 8.0).abs() < 1e-3);
}

/// WP-5/Z-12: a chip publishes `selected` only, never `toggled`
/// (Flutter `RawChip` reports `selected` natively, `chip.dart:1503-1515`;
/// `checked` is a web-only addition there).
#[test]
fn selected_filter_chip_publishes_selected_without_toggled() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Outdoor", Md3ChipKind::Filter)
            .selected(true)
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    let meta = app
        .world()
        .entity(entity)
        .get::<Md3A11yMeta>()
        .expect("chip a11y meta");
    assert!(meta.selected);
    assert_eq!(meta.toggled, None);

    activate(&mut app, entity);
    settle(&mut app);
    let meta = app
        .world()
        .entity(entity)
        .get::<Md3A11yMeta>()
        .expect("chip a11y meta");
    assert!(!meta.selected);
    assert_eq!(meta.toggled, None);
}

/// WP-5/Z-11: `showCheckmark=false` keeps the avatar mounted on a
/// selected chip instead of drawing the checkmark over the leading slot
/// (`chip.dart:1363-1364`, `1808`).
#[test]
fn input_chip_show_checkmark_false_keeps_avatar() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Anna", Md3ChipKind::Input)
            .selected(true)
            .avatar()
            .show_checkmark(false)
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    let paint = children_of(&app, entity)[0];
    let slots = children_of(&app, paint);
    let checkmark = slots[0];
    let avatar = slots[1];
    // Over an avatar the stroke plate layers under the avatar node.
    let plate = children_of(&app, avatar)[2];
    let short_stroke = children_of(&app, plate)[0];
    assert_eq!(
        app.world()
            .entity(short_stroke)
            .get::<bevy::ui::BackgroundColor>()
            .expect("short stroke")
            .0,
        bevy::color::Color::NONE,
        "no checkmark stroke is drawn"
    );
    assert_eq!(
        node(&app, checkmark).display,
        bevy::ui::Display::None,
        "the checkmark slot stays unmounted"
    );
    assert_eq!(
        node(&app, avatar).display,
        bevy::ui::Display::Flex,
        "the avatar stays mounted in the leading slot"
    );
    assert!(
        descendants(&app, avatar).into_iter().any(|child| {
            app.world()
                .get::<Text>(child)
                .is_some_and(|text| text.0 == material_symbol_glyph(&Md3IconId::Person))
        }),
        "the avatar glyph remains rendered"
    );
}

/// Ports `filter_chip_test.dart` -> '`Material3` - `FilterChip` defaults'
/// (unselected label colour is `onSurfaceVariant`, `filter_chip.dart:332-338`;
/// the gallery's `onSurface` override is not the framework default).
#[test]
fn chip_unselected_label_uses_on_surface_variant() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Outdoor", Md3ChipKind::Filter).spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    let label = descendants(&app, entity)
        .into_iter()
        .find(|child| {
            app.world()
                .entity(*child)
                .get::<Text>()
                .is_some_and(|text| text.0 == "Outdoor")
        })
        .expect("chip label");
    assert_eq!(
        app.world()
            .entity(label)
            .get::<ThemeTextColor>()
            .expect("label token")
            .0,
        SemanticToken::OnSurfaceVariant
    );
}

/// Ports `dropdown_menu_test.dart` -> '`leadingIcon` is forwarded to the text
/// field prefix'.
#[test]
fn dropdown_trigger_shows_selected_leading_icon() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Account")
            .items([
                Md3MenuItem::new("person", "Account").leading_icon("person"),
                Md3MenuItem::new("settings", "Preferences").leading_icon("settings"),
            ])
            .selected_index(1)
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    let trigger = children_of(&app, entity)
        .into_iter()
        .find(|child| {
            matches!(
                node(&app, *child).min_height,
                Val::Px(height) if (height - 56.0).abs() < 1e-3
            )
        })
        .expect("dropdown trigger");
    // WP-8/DD2: the trigger is the inner Md3TextField shell (56 dp
    // min-height, found above); its content row carries the affixes.
    assert!((px(node(&app, trigger).min_height) - 56.0).abs() < 1e-3);
    let settings_glyph = material_symbol_glyph(&Md3IconId::Settings);
    assert!(
        descendants(&app, trigger).into_iter().any(|child| {
            app.world()
                .entity(child)
                .get::<Text>()
                .is_some_and(|text| text.0 == settings_glyph)
        }),
        "the selected entry's leading icon is rendered in the trigger"
    );
}

/// Ports `checkbox_list_tile_test.dart` -> leading slot width.
///
/// `ListTile` uses `minLeadingWidth` 40 dp for a shrink-wrapped checkbox and
/// the full 60 dp switch box for a `SwitchListTile`
/// (`list_tile.dart:1597-1599`, `switch_list_tile.dart:608-612`).
#[test]
fn selection_list_tiles_reserve_flutter_control_slots() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let checkbox_tile = {
        let mut commands = app.world_mut().commands();
        Md3CheckboxListTile::new("Remember")
            .control_affinity(Md3ListTileControlAffinity::Trailing)
            .spawn(&mut commands, parent, &theme)
    };
    let switch_tile = {
        let mut commands = app.world_mut().commands();
        Md3SwitchListTile::new("Wi-Fi").spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    let checkbox_slot = *children_of(&app, checkbox_tile)
        .last()
        .expect("checkbox slot");
    assert!((px(node(&app, checkbox_slot).width) - 40.0).abs() < 1e-3);
    let switch_slot = *children_of(&app, switch_tile).last().expect("switch slot");
    assert!((px(node(&app, switch_slot).width) - 60.0).abs() < 1e-3);
}

/// Ports the `secondary` slot placement of the selection list tiles:
/// Flutter puts `secondary` opposite the control
/// (`checkbox_list_tile.dart:595-596`, `radio_list_tile.dart:720-721`),
/// and dense tiles take the compact tier heights from the shared
/// `Md3ListItemLines` table (`list_tile.dart:1497-1499`).
#[test]
fn selection_list_tiles_place_secondary_opposite_the_control() {
    use bevy::text::{FontSize, TextFont};
    use bevy::ui::Val;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    // Checkbox trails by platform default, so its secondary leads.
    let checkbox_tile = {
        let mut commands = app.world_mut().commands();
        Md3CheckboxListTile::new("Remember")
            .secondary_icon(Md3IconId::Home)
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    let children = children_of(&app, checkbox_tile);
    assert_eq!(children.len(), 3, "secondary slot, text, control slot");
    let secondary_slot = children[0];
    let home_glyph = material_symbol_glyph(&Md3IconId::Home);
    assert!(
        descendants(&app, secondary_slot).iter().any(|entity| app
            .world()
            .get::<Text>(*entity)
            .is_some_and(|text| text.0 == home_glyph)),
        "the leading secondary slot renders the home glyph"
    );
    assert_eq!(
        node(&app, secondary_slot).min_width,
        Val::Px(24.0),
        "a leading secondary reserves the 24 dp minLeadingWidth floor"
    );
    assert!(
        descendants(&app, *children.last().expect("control slot"))
            .iter()
            .any(|entity| app.world().get::<Md3CheckboxState>(*entity).is_some()),
        "the control stays in the trailing slot"
    );

    // Radio leads by platform default, so its secondary trails.
    let group = app.world_mut().spawn(Md3RadioGroupState::new(2)).id();
    let radio_tile = {
        let mut commands = app.world_mut().commands();
        Md3RadioListTile::new("Standard", 0, group)
            .dense(true)
            .secondary("NEW")
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    let radio_children = children_of(&app, radio_tile);
    assert_eq!(
        radio_children.len(),
        3,
        "control slot, text, secondary slot"
    );
    let secondary_slot = *radio_children.last().expect("secondary slot");
    let secondary_text = descendants(&app, secondary_slot)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Text>(*entity)
                .is_some_and(|text| text.0 == "NEW")
        })
        .expect("secondary text");
    let font_size = app
        .world()
        .get::<TextFont>(secondary_text)
        .expect("secondary font")
        .font_size;
    assert!(
        matches!(font_size, FontSize::Px(size) if (size - 11.0).abs() < 1e-3),
        "secondary text paints in labelSmall (11 sp), got {font_size:?}"
    );
    assert_eq!(
        node(&app, radio_tile).min_height,
        Val::Px(48.0),
        "a dense one-line radio tile takes the 48 dp tier"
    );

    // Dense with a subtitle takes the two-line dense tier (64 dp).
    let dense_checkbox = {
        let mut commands = app.world_mut().commands();
        Md3CheckboxListTile::new("Dense")
            .dense(true)
            .subtitle("Two lines")
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);
    assert_eq!(node(&app, dense_checkbox).min_height, Val::Px(64.0));
}

/// Ports `input_chip_test.dart` ->
/// '`Material3` - Input chip has correct selected color when enabled'
/// (check mark branch).
#[test]
fn input_chip_selected_shows_primary_checkmark() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Tag", Md3ChipKind::Input)
            .selected(true)
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    let paint = children_of(&app, entity)[0];
    let checkmark = children_of(&app, paint)
        .first()
        .copied()
        .expect("chip leading slot");
    let plate = children_of(&app, checkmark)[0];
    let long_stroke = children_of(&app, plate)[1];
    assert!(
        matches!(
            app.world()
                .entity(long_stroke)
                .get::<Node>()
                .expect("long stroke node")
                .width,
            Val::Px(width) if width > 8.0
        ),
        "the full long stroke is drawn"
    );
    assert_eq!(
        app.world()
            .entity(long_stroke)
            .get::<bevy::ui::BackgroundColor>()
            .expect("check mark colour")
            .0,
        scheme.primary
    );
}

/// Supporting text sits below the trigger box, not inside it:
/// Flutter's `InputDecorator` paints helper/error below the border
/// (`input_decorator.dart` subtext), and the gallery dropdown theme
/// adds `supportingTextPadding` top 10 over a 14 dp line
/// (`selection.dart:1217-1229`), so the root composes
/// 56 + 10 + 14 = 80 dp. Delegating to the `Md3TextField` footer put
/// the line inside the outline instead.
#[test]
fn dropdown_supporting_text_sits_below_the_trigger() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let helper = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("")
            .items([Md3MenuItem::new("check", "Choice A")])
            .selected_index(0)
            .helper_text("Helper text")
            .spawn(&mut commands, parent, &theme)
    };
    let error = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("")
            .items([Md3MenuItem::new("error", "Invalid A")])
            .selected_index(0)
            .error_text("Error text")
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    for (dropdown, support, is_error) in
        [(helper, "Helper text", false), (error, "Error text", true)]
    {
        let line = descendants(&app, dropdown)
            .into_iter()
            .find(|child| {
                app.world()
                    .entity(*child)
                    .get::<Text>()
                    .is_some_and(|text| text.0 == support)
            })
            .expect("supporting text line");
        // The line is a direct child of the dropdown root (below the
        // field), 10 dp top gap over a fixed 14 dp line.
        let line_parent = app
            .world()
            .entity(line)
            .get::<bevy::ecs::hierarchy::ChildOf>()
            .expect("supporting line parent")
            .parent();
        assert_eq!(
            line_parent, dropdown,
            "{support} sits below the trigger, not in a field footer"
        );
        assert_eq!(node(&app, line).margin.top, Val::Px(10.0));
        assert_eq!(node(&app, line).height, Val::Px(14.0));
        // No in-field footer/label rows at all: the trigger field
        // carries neither a supporting-text footer nor (empty
        // floating label, gallery shape) a label row.
        let all_descendants = descendants(&app, dropdown);
        assert!(
            !all_descendants.iter().any(|child| {
                app.world()
                    .entity(*child)
                    .contains::<Md3TextFieldSupportingText>()
            }),
            "{support} must not delegate to the Md3TextField footer"
        );
        assert!(
            !all_descendants.iter().any(|child| {
                app.world()
                    .entity(*child)
                    .contains::<Md3TextFieldLabelText>()
            }),
            "empty floating label spawns no label row"
        );
        let trigger = children_of(&app, dropdown)
            .into_iter()
            .find(|child| {
                matches!(
                    node(&app, *child).min_height,
                    Val::Px(height) if (height - 56.0).abs() < 1e-3
                )
            })
            .expect("dropdown trigger");
        assert_eq!(node(&app, trigger).min_height, Val::Px(56.0));
        // The caret stays centred on the 56 dp trigger box (top inset
        // 28 - 12 margin), not on the taller root with its supporting
        // row below the field.
        let caret = descendants(&app, dropdown)
            .into_iter()
            .find(|child| {
                app.world()
                    .entity(*child)
                    .get::<Text>()
                    .is_some_and(|text| text.0 == "\u{E5C5}")
            })
            .expect("dropdown caret");
        assert_eq!(node(&app, caret).top, Val::Px(28.0));
        // The error state (border/label colour source) is mirrored
        // onto the field state; the helper case leaves it clean.
        let field_state = app
            .world()
            .entity(trigger)
            .get::<Md3TextFieldState>()
            .expect("trigger field state");
        assert_eq!(field_state.is_error(), is_error);
        if is_error {
            assert_eq!(field_state.error_text, "Error text");
        }
        assert_eq!(field_state.supporting_text, "");
        assert_eq!(
            field_state.value,
            if is_error { "Invalid A" } else { "Choice A" }
        );
    }
}
