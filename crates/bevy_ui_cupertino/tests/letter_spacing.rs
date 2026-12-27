//! Letter-spacing spawn parity for Cupertino widgets outside the
//! containment modals (dialog/sheet/action-sheet are covered in their
//! own suites).
//!
//! Each test hands the widget a theme whose bound style carries a
//! distinctive tracking value and asserts the spawned text carries
//! exactly that value, mirroring Flutter, where the widget's
//! `DefaultTextStyle` carries the theme style's `letterSpacing`
//! (`cupertino/text_theme.dart` defaults: `textStyle`/`action` -0.41,
//! `actionSmall` -0.23, `tabLabel` -0.24, `navTitle` -0.41,
//! `navLargeTitle` +0.38, `picker` -0.6, `dateTimePicker` +0.4).
//! The distinctive values below are deliberately not Flutter's
//! defaults, so a hard-coded constant cannot pass by accident.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::text::{EditableText, LetterSpacing};
use bevy::ui::widget::Text;

use bevy_ui_cupertino::components::actions::{
    CupertinoButton, CupertinoButtonSize, CupertinoContextMenu, CupertinoContextMenuAction,
};
use bevy_ui_cupertino::components::containment::{
    CupertinoExpansionTile, CupertinoFormRow, CupertinoFormRowText, CupertinoFormRowTextRole,
    CupertinoFormSection, CupertinoListSection, CupertinoListSectionText,
    CupertinoListSectionTextRole, CupertinoListTile, CupertinoListTileText,
    CupertinoListTileTextRole,
};
use bevy_ui_cupertino::components::navigation::{
    CupertinoContentText, CupertinoNavBarBackLabel, CupertinoNavBarLargeTitle,
    CupertinoNavBarTitle, CupertinoNavigationBar, CupertinoPageScaffold, CupertinoTabBar,
    CupertinoTabItem, CupertinoTabItemLabel,
};
use bevy_ui_cupertino::components::pickers::{
    CupertinoDatePicker, CupertinoDatePickerMode, CupertinoDateTime, CupertinoPicker,
    CupertinoTimerPicker, CupertinoTimerPickerMode, CupertinoWheelFontStyle,
    CupertinoWheelItemText,
};
use bevy_ui_cupertino::components::selection::{
    CupertinoSegmentedControl, CupertinoSlidingSegmentedControl,
};
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoSearchTextField, CupertinoTextField, CupertinoTextFieldPlaceholderText,
    CupertinoTextFieldPrefixText, CupertinoTextFieldSuffixText, CupertinoTextFieldValueText,
    CupertinoTextFormFieldErrorText, CupertinoTextFormFieldRow, CupertinoTextSelectionToolbar,
    TEXT_SELECTION_TOOLBAR_LETTER_SPACING_DP,
};
use bevy_ui_cupertino::foundations::icons::CupertinoIcon;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use common::{
    actions_test_app, containment_test_app, descendants, descendants_with, navigation_test_app,
    pickers_test_app, selection_test_app, single, spawn_widget, text_content, text_inputs_test_app,
    theme,
};

/// Replaces the app's theme tracking for the style named by `mutate`.
fn with_distinctive_tracking(app: &mut App, mutate: impl FnOnce(&mut CupertinoThemeData)) {
    let mut theme = theme(app);
    mutate(&mut theme);
    app.insert_resource(theme);
}

/// Every `LetterSpacing` carried by the given entities, in order.
fn spacings(app: &App, entities: &[Entity]) -> Vec<LetterSpacing> {
    entities
        .iter()
        .map(|entity| {
            *app.world()
                .get::<LetterSpacing>(*entity)
                .expect("spawned text carries a LetterSpacing")
        })
        .collect()
}

/// The spacing of the (unique) text descendant of `root` with `content`.
fn spacing_of_text(app: &App, root: Entity, content: &str) -> LetterSpacing {
    let entity = descendants(app, root)
        .into_iter()
        .find(|entity| text_content(app, *entity).as_deref() == Some(content))
        .unwrap_or_else(|| panic!("text descendant {content:?}"));
    *app.world()
        .get::<LetterSpacing>(entity)
        .expect("spawned text carries a LetterSpacing")
}

#[test]
fn button_label_letter_spacing_follows_action_styles() {
    // Flutter: the label resolves from `actionTextStyle` (or
    // `actionSmallTextStyle` for small buttons) wholesale
    // (`cupertino/button.dart:503-504`).
    let mut app = actions_test_app();
    with_distinctive_tracking(&mut app, |theme| {
        theme.text_theme.action.letter_spacing = 1.25;
        theme.text_theme.action_small.letter_spacing = -2.5;
    });
    let large = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoButton::new("Go").spawn(commands, parent, theme)
    });
    let small = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoButton::new("Tiny")
            .size(CupertinoButtonSize::Small)
            .spawn(commands, parent, theme)
    });
    assert_eq!(spacing_of_text(&app, large, "Go"), LetterSpacing::Px(1.25));
    assert_eq!(
        spacing_of_text(&app, small, "Tiny"),
        LetterSpacing::Px(-2.5)
    );
}

#[test]
fn tab_bar_label_letter_spacing_follows_tab_label_style() {
    // Flutter: labels resolve from `tabLabelTextStyle` in both states
    // (`cupertino/bottom_tab_bar.dart:181,272-273`).
    let mut app = navigation_test_app();
    with_distinctive_tracking(&mut app, |theme| {
        theme.text_theme.tab_label.letter_spacing = 0.75;
    });
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
        ])
        .spawn(commands, parent, theme)
    });
    let labels = descendants_with::<CupertinoTabItemLabel>(&app, bar);
    assert_eq!(labels.len(), 2);
    assert_eq!(
        spacings(&app, &labels),
        vec![LetterSpacing::Px(0.75), LetterSpacing::Px(0.75)]
    );
}

#[test]
fn nav_bar_letter_spacing_follows_bound_styles() {
    // Flutter: middle title `navTitleTextStyle`
    // (`cupertino/nav_bar.dart:1817-1818`), large title
    // `navLargeTitleTextStyle` (`nav_bar.dart:803-804`), back label
    // `navActionTextStyle` (`nav_bar.dart:2276,2292`).
    let mut app = navigation_test_app();
    with_distinctive_tracking(&mut app, |theme| {
        theme.text_theme.nav_title.letter_spacing = 1.25;
        theme.text_theme.nav_large_title.letter_spacing = 2.5;
        theme.text_theme.nav_action.letter_spacing = -1.25;
    });
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Title")
            .previous_page_title("Settings")
            .spawn(commands, parent, theme)
    });
    let title = single::<CupertinoNavBarTitle>(&mut app);
    assert_eq!(
        app.world().get::<LetterSpacing>(title),
        Some(&LetterSpacing::Px(1.25))
    );
    let back = single::<CupertinoNavBarBackLabel>(&mut app);
    assert_eq!(
        app.world().get::<LetterSpacing>(back),
        Some(&LetterSpacing::Px(-1.25))
    );
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::large("Library").spawn(commands, parent, theme)
    });
    let large_section = single::<CupertinoNavBarLargeTitle>(&mut app);
    assert_eq!(
        spacing_of_text(&app, large_section, "Library"),
        LetterSpacing::Px(2.5)
    );
}

#[test]
fn scaffold_content_letter_spacing_follows_text_style() {
    // Scaffold string content binds the theme `text` style size here;
    // Flutter reaches it through the ambient `DefaultTextStyle`
    // (`cupertino/app.dart:597` installs `textTheme.textStyle`).
    let mut app = navigation_test_app();
    with_distinctive_tracking(&mut app, |theme| {
        theme.text_theme.text.letter_spacing = 1.25;
    });
    let page = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoPageScaffold::new()
            .content("Body")
            .spawn(commands, parent, theme)
    });
    let content = descendants_with::<CupertinoContentText>(&app, page);
    assert_eq!(content.len(), 1);
    assert_eq!(spacings(&app, &content), vec![LetterSpacing::Px(1.25)]);
}

#[test]
fn segmented_labels_letter_spacing_follows_ambient_text_style() {
    // Flutter copies the ambient `DefaultTextStyle` for classic
    // segments (`cupertino/segmented_control.dart:473-474`) and
    // merges size/weight onto it for sliding segments
    // (`cupertino/sliding_segmented_control.dart:205-214`); the
    // ambient style is `textTheme.textStyle` (`cupertino/app.dart:597`).
    let mut app = selection_test_app();
    with_distinctive_tracking(&mut app, |theme| {
        theme.text_theme.text.letter_spacing = 1.25;
    });
    let classic = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSegmentedControl::new([(0, "One"), (1, "Two")], Some(0))
            .spawn(commands, parent, theme)
    });
    let sliding = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "B")], Some(10))
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        spacing_of_text(&app, classic, "One"),
        LetterSpacing::Px(1.25)
    );
    assert_eq!(spacing_of_text(&app, sliding, "A"), LetterSpacing::Px(1.25));
}

#[test]
fn list_tile_letter_spacing_follows_text_style() {
    // Flutter: title, subtitle, and additional info all resolve from
    // `textTheme.textStyle` (colour/size/weight merges aside,
    // `cupertino/list_tile.dart:276-292,347-360`).
    let mut app = containment_test_app();
    with_distinctive_tracking(&mut app, |theme| {
        theme.text_theme.text.letter_spacing = 1.25;
    });
    let tile = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoListTile::new("Title")
            .subtitle("Subtitle")
            .additional_info("Info")
            .spawn(commands, parent, theme)
    });
    for role in [
        CupertinoListTileTextRole::Title,
        CupertinoListTileTextRole::Subtitle,
        CupertinoListTileTextRole::AdditionalInfo,
    ] {
        let entity = descendants_with::<CupertinoListTileText>(&app, tile)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<CupertinoListTileText>(*entity)
                    .is_some_and(|text| text.role == role)
            })
            .expect("tile text role");
        assert_eq!(
            app.world().get::<LetterSpacing>(entity),
            Some(&LetterSpacing::Px(1.25)),
            "role {role:?}"
        );
    }
}

#[test]
fn expansion_tile_letter_spacing_follows_text_style() {
    // Flutter: the header is a `CupertinoListTile` title
    // (`cupertino/expansion_tile.dart:172-180`); body rows here bind
    // the theme `text` style and Flutter defaults them ambiently to
    // the same style (`cupertino/app.dart:597`).
    let mut app = containment_test_app();
    with_distinctive_tracking(&mut app, |theme| {
        theme.text_theme.text.letter_spacing = 1.25;
    });
    let tile = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoExpansionTile::new("Details")
            .child("Hidden row")
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        spacing_of_text(&app, tile, "Details"),
        LetterSpacing::Px(1.25)
    );
    assert_eq!(
        spacing_of_text(&app, tile, "Hidden row"),
        LetterSpacing::Px(1.25)
    );
}

#[test]
fn list_section_label_letter_spacing_follows_text_style() {
    // Flutter: every variant merges onto `textTheme.textStyle`
    // (`cupertino/list_section.dart:408-434`).
    let mut app = containment_test_app();
    with_distinctive_tracking(&mut app, |theme| {
        theme.text_theme.text.letter_spacing = 1.25;
    });
    let section = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoListSection::inset_grouped()
            .header("Header")
            .footer("Footer")
            .row(CupertinoListTile::new("Row"))
            .spawn(commands, parent, theme)
    });
    for role in [
        CupertinoListSectionTextRole::Header,
        CupertinoListSectionTextRole::Footer,
    ] {
        let entity = descendants_with::<CupertinoListSectionText>(&app, section)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<CupertinoListSectionText>(*entity)
                    .is_some_and(|text| text.role == role)
            })
            .expect("section label role");
        assert_eq!(
            app.world().get::<LetterSpacing>(entity),
            Some(&LetterSpacing::Px(1.25)),
            "role {role:?}"
        );
    }
}

#[test]
fn form_row_letter_spacing_and_form_section_zero_labels() {
    // Flutter: prefix/helper resolve from `textTheme.textStyle`
    // (`cupertino/form_row.dart:117-119,128,137`), while the error
    // style is a const with no tracking field (`form_row.dart:142-148`)
    // and form-section labels carry an inner style with no tracking
    // field (`cupertino/form_section.dart:206-230`) — both stay at the
    // default zero.
    let mut app = containment_test_app();
    with_distinctive_tracking(&mut app, |theme| {
        theme.text_theme.text.letter_spacing = 1.25;
    });
    let row = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoFormRow::new("Value")
            .prefix("Name")
            .helper("Hint")
            .error("Required")
            .spawn(commands, parent, theme)
    });
    let texts = descendants_with::<CupertinoFormRowText>(&app, row);
    let spacing_of_role = |role| {
        texts
            .iter()
            .copied()
            .find(|entity| {
                app.world()
                    .get::<CupertinoFormRowText>(*entity)
                    .is_some_and(|text| text.role == role)
            })
            .and_then(|entity| app.world().get::<LetterSpacing>(entity).copied())
    };
    assert_eq!(
        spacing_of_role(CupertinoFormRowTextRole::Prefix),
        Some(LetterSpacing::Px(1.25))
    );
    assert_eq!(
        spacing_of_role(CupertinoFormRowTextRole::Helper),
        Some(LetterSpacing::Px(1.25))
    );
    assert_eq!(
        spacing_of_role(CupertinoFormRowTextRole::Child),
        Some(LetterSpacing::Px(1.25))
    );
    assert_eq!(
        spacing_of_role(CupertinoFormRowTextRole::Error),
        Some(LetterSpacing::Px(0.0))
    );

    let section = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoFormSection::new()
            .header("Section header")
            .row(CupertinoFormRow::new("One"))
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        spacing_of_text(&app, section, "Section header"),
        LetterSpacing::Px(0.0)
    );
}

#[test]
fn picker_row_letter_spacing_follows_bound_styles() {
    // Flutter: plain rows use `pickerTextStyle`
    // (`cupertino/picker.dart:340,347`), date rows use explicit
    // `dateTimePickerTextStyle` item styles
    // (`cupertino/date_picker.dart:56-61,907`), timer rows use
    // `pickerTextStyle` via `_textStyleFrom`
    // (`date_picker.dart:2722-2728`), and the timer unit label
    // inherits that picker tracking (`date_picker.dart:2484-2487`
    // merged over the surrounding picker style at `:2924-2927`).
    let mut app = pickers_test_app();
    with_distinctive_tracking(&mut app, |theme| {
        theme.text_theme.picker.letter_spacing = -2.5;
        theme.text_theme.date_time_picker.letter_spacing = 1.25;
    });
    let plain = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoPicker::new()
            .items(["Alpha", "Beta"])
            .spawn(commands, parent, theme)
    });
    let plain_rows = descendants_with::<CupertinoWheelItemText>(&app, plain);
    assert_ne!(plain_rows.len(), 0, "plain_rows spawned");
    assert_eq!(
        spacings(&app, &plain_rows),
        vec![LetterSpacing::Px(-2.5); plain_rows.len()]
    );

    let initial = CupertinoDateTime::new(2024, 6, 15, 0, 0, 0);
    let date = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoDatePicker::new(CupertinoDatePickerMode::Date, initial)
            .spawn(commands, parent, theme)
    });
    let date_rows: Vec<Entity> = descendants_with::<CupertinoWheelItemText>(&app, date)
        .into_iter()
        .filter(|entity| {
            app.world()
                .get::<CupertinoWheelItemText>(*entity)
                .is_some_and(|item| item.font_style == CupertinoWheelFontStyle::DateTimePicker)
        })
        .collect();
    assert_ne!(date_rows.len(), 0, "date_rows spawned");
    assert_eq!(
        spacings(&app, &date_rows),
        vec![LetterSpacing::Px(1.25); date_rows.len()]
    );

    let timer = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 3_661)
            .spawn(commands, parent, theme)
    });
    let timer_rows = descendants_with::<CupertinoWheelItemText>(&app, timer);
    assert_ne!(timer_rows.len(), 0, "timer_rows spawned");
    assert_eq!(
        spacings(&app, &timer_rows),
        vec![LetterSpacing::Px(-2.5); timer_rows.len()],
        "timer rows follow the picker style, not the bound date-time style"
    );
    assert_eq!(
        spacing_of_text(&app, timer, "min."),
        LetterSpacing::Px(-2.5),
        "timer unit label inherits the picker tracking"
    );
}

#[test]
fn context_menu_preview_letter_spacing_and_action_row_zero() {
    // Flutter: action rows use `_kActionSheetActionStyle`, which sets
    // no tracking and does not inherit
    // (`cupertino/context_menu_action.dart:58-66`) — the default zero.
    // The preview binds the theme `text` style here; Flutter reaches
    // the same value ambiently (`cupertino/app.dart:597`).
    let mut app = actions_test_app();
    with_distinctive_tracking(&mut app, |theme| {
        theme.text_theme.text.letter_spacing = 1.25;
    });
    let menu = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Copy")])
            .preview("File")
            .spawn(commands, parent, theme)
    });
    assert_eq!(spacing_of_text(&app, menu, "File"), LetterSpacing::Px(1.25));
    // Action rows spawn when the menu opens; they keep the default
    // zero tracking pinned above.
    app.world_mut()
        .trigger(bevy_ui_cupertino::foundation::GestureLongPressed { entity: menu });
    app.update();
    for _ in 0..12 {
        common::tick(&mut app, std::time::Duration::from_millis(100));
    }
    // The portal subtree is not a descendant of the menu root, so
    // search the whole world for the row label.
    let copy_row = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Text)>();
        query
            .iter(world)
            .find(|(_, text)| text.0 == "Copy")
            .map(|(entity, _)| entity)
            .expect("action row spawned on open")
    };
    assert_eq!(
        app.world().get::<LetterSpacing>(copy_row),
        Some(&LetterSpacing::Px(0.0))
    );
}

#[test]
fn text_field_letter_spacing_follows_text_style() {
    // Flutter: value, placeholder, prefix, and suffix all resolve
    // from `textTheme.textStyle` merged with the field style
    // (`cupertino/text_field.dart:1493-1505`); the search field
    // delegates to `CupertinoTextField`
    // (`cupertino/search_field.dart:565-578`).
    let mut app = text_inputs_test_app();
    with_distinctive_tracking(&mut app, |theme| {
        theme.text_theme.text.letter_spacing = 1.25;
    });
    let field = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .placeholder("Type something")
            .prefix("P")
            .suffix("S")
            .spawn(commands, parent, theme)
    });
    let placeholder = descendants_with::<CupertinoTextFieldPlaceholderText>(&app, field);
    assert_eq!(placeholder.len(), 1);
    assert_eq!(
        spacings(&app, &placeholder),
        vec![LetterSpacing::Px(1.25)],
        "placeholder"
    );
    assert_eq!(
        spacing_of_text(&app, field, "P"),
        LetterSpacing::Px(1.25),
        "prefix"
    );
    assert_eq!(
        spacing_of_text(&app, field, "S"),
        LetterSpacing::Px(1.25),
        "suffix"
    );

    let search = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSearchTextField::new()
            .placeholder("Search")
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        spacing_of_text(&app, search, "Search"),
        LetterSpacing::Px(1.25),
        "search placeholder"
    );

    // The form-field row label is the form-row prefix (same `text`
    // resolution); its error text mirrors the const zero-tracking
    // error style (`cupertino/form_row.dart:142-148`).
    let row = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextFormFieldRow::new("Email")
            .placeholder("you@example.com")
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        spacing_of_text(&app, row, "Email"),
        LetterSpacing::Px(1.25),
        "form row label"
    );
    let error = single::<CupertinoTextFormFieldErrorText>(&mut app);
    assert_eq!(
        app.world().get::<LetterSpacing>(error),
        Some(&LetterSpacing::Px(0.0)),
        "form row error"
    );

    // Every value text (field, search field, and the form row's inner
    // field) carries the same bound tracking.
    let values = descendants_with::<CupertinoTextFieldValueText>(&app, field);
    assert_ne!(values.len(), 0, "values spawned");
    assert_eq!(
        spacings(&app, &values),
        vec![LetterSpacing::Px(1.25); values.len()]
    );
    let prefixes = descendants_with::<CupertinoTextFieldPrefixText>(&app, field);
    assert_eq!(spacings(&app, &prefixes), vec![LetterSpacing::Px(1.25)]);
    let suffixes = descendants_with::<CupertinoTextFieldSuffixText>(&app, field);
    assert_eq!(spacings(&app, &suffixes), vec![LetterSpacing::Px(1.25)]);

    // The native editor renders through its own style set, which
    // Bevy syncs from `TextFont` without the tracking component; the
    // spawn seeds the same bound tracking there, so the
    // native-pipeline render matches the span pipeline.
    for value in &values {
        let mut editable = app
            .world_mut()
            .get_mut::<EditableText>(*value)
            .expect("value carries the native editor buffer");
        let styles = format!("{:?}", editable.editor_mut().edit_styles());
        assert!(
            styles.contains("LetterSpacing(1.25)"),
            "editor styles carry the bound tracking: {styles}"
        );
    }
}

#[test]
fn toolbar_label_letter_spacing_is_the_flutter_const() {
    // Flutter: `_kToolbarButtonFontStyle` is `inherit: false`, 15 pt
    // with -0.15 tracking (`cupertino/text_selection_toolbar_button.dart:17-22`).
    assert_eq!(TEXT_SELECTION_TOOLBAR_LETTER_SPACING_DP, -0.15);
    let mut app = text_inputs_test_app();
    let anchor = bevy::math::Rect::from_corners(
        bevy::math::Vec2::new(100.0, 200.0),
        bevy::math::Vec2::new(180.0, 220.0),
    );
    let toolbar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextSelectionToolbar::new(anchor).spawn(commands, parent, theme)
    });
    let labels: Vec<Entity> = descendants(&app, toolbar)
        .into_iter()
        .filter(|entity| app.world().get::<Text>(*entity).is_some())
        .collect();
    assert!(!labels.is_empty(), "toolbar button labels spawned");
    assert_eq!(
        spacings(&app, &labels),
        vec![LetterSpacing::Px(-0.15); labels.len()]
    );
}
