//! Gallery sections for the Cupertino design system (lists, dialogs,
//! pickers, text inputs, feedback).
#![allow(
    clippy::module_name_repetitions,
    reason = "the extra Cupertino section spawns (`spawn_dialogs_section`, `spawn_pickers_section`, ...) continue the `cupertino` gallery module split into this submodule"
)]

use super::*;

use bevy_ui_cupertino::components::actions::CupertinoButton;
use bevy_ui_cupertino::components::containment::{
    CupertinoActionSheet, CupertinoActionSheetAction, CupertinoAlertDialog, CupertinoDialogAction,
    CupertinoExpansionTile, CupertinoListSection, CupertinoListTile, CupertinoPopupSurface,
    CupertinoSheet,
};
use bevy_ui_cupertino::components::feedback::{
    CupertinoActivityIndicator, CupertinoRefreshControlState, CupertinoScrollbar,
    CupertinoSliverRefreshControl,
};
use bevy_ui_cupertino::components::pickers::{
    CupertinoDatePicker, CupertinoDatePickerMode, CupertinoDateTime, CupertinoPicker,
    CupertinoPickerChanged, CupertinoTimerPicker, CupertinoTimerPickerMode,
};
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoOverlayVisibilityMode, CupertinoSearchTextField, CupertinoTextChanged,
    CupertinoTextField, CupertinoTextFormFieldRow, CupertinoTextSelectionActionKind,
    CupertinoTextSelectionToolbar,
};
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::icons::CupertinoIcon;
use bevy_ui_cupertino::foundations::theme::{CupertinoBgColor, CupertinoThemeData};

use super::cupertino::{
    spawn_cupertino_body, spawn_cupertino_caption, spawn_cupertino_caption_with_bottom_padding,
    spawn_cupertino_preview_frame, spawn_label,
};
use bevy::ecs::component::Component;
use bevy::math::{Rect, Vec2};
use bevy::picking::events::PointerDragEnd;
use bevy::ui::{BorderRadius, Overflow};
use bevy_ui_foundation::ScrollAxis;
use bevy_ui_foundation::scroll::ScrollPhysics;

/// Spawns the list section, inset-grouped rows, form fields and expansion tile.
pub(super) fn spawn_lists_section(
    commands: &mut Commands,
    grid: Entity,
    theme: &Md3Theme,
    cupertino: &CupertinoThemeData,
) {
    let section = spawn_section(commands, grid, "Cupertino Lists", theme);
    // Flutter's lists section is a plain `Column`: each caption carries its own
    // 12 dp top / 6 dp bottom padding, so the shared column's 10 dp row gap is
    // dropped here just like the buttons and selection sections. The 3 dp top
    // inset compensates part of the section title's line-box error (see
    // Buttons/Navigation).
    let body = spawn_cupertino_body(commands, section, 3.0, 0.0);

    spawn_cupertino_caption(commands, body, cupertino, "CupertinoListSection");
    // Flutter's gallery tiles carry `onTap: _noop` on Wi-Fi and
    // Notifications only (`cupertino.dart:485-512`); mirror that
    // presence bit so exactly those two tiles are buttons.
    let _ = CupertinoListSection::new()
        .header("Base section")
        .row(
            CupertinoListTile::new("Wi-Fi")
                .leading(CupertinoIcon::Wifi.glyph())
                .on_tap(true),
        )
        .row(CupertinoListTile::new("Bluetooth").leading(CupertinoIcon::Bluetooth.glyph()))
        .spawn(commands, body, cupertino);

    spawn_cupertino_caption(
        commands,
        body,
        cupertino,
        "CupertinoListSection.insetGrouped · subtitle + trailing",
    );
    let _ = CupertinoListSection::inset_grouped()
        .header("Inset grouped")
        .row(
            CupertinoListTile::new("Notifications")
                .subtitle("Banners, sounds and badges")
                .trailing_chevron(true)
                .on_tap(true),
        )
        .row(
            CupertinoListTile::new("Focus")
                .subtitle("Silence notifications")
                .trailing_icon(CupertinoIcon::Moon),
        )
        .spawn(commands, body, cupertino);

    spawn_cupertino_caption(
        commands,
        body,
        cupertino,
        "CupertinoFormSection + CupertinoFormRow",
    );
    // Flutter's rows are `CupertinoFormRow(prefix, child:
    // CupertinoTextField.borderless(...))`: the child is an expanding,
    // left-aligned borderless field. The crate's `CupertinoFormRow` builder
    // only accepts a plain end-aligned text child, so the gallery composes
    // the inset-grouped card (same pattern as the text-inputs section) with
    // a borderless field per row instead.
    /// Spawns a prefix label, a borderless text field and an optional helper line.
    fn spawn_form_field_row(
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
        prefix: &str,
        placeholder: &str,
        helper: Option<&str>,
    ) {
        let root = commands
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::new(Val::Px(20.0), Val::Px(6.0), Val::Px(6.0), Val::Px(6.0)),
                    ..default()
                },
                ChildOf(parent),
            ))
            .id();
        let row = commands
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    ..default()
                },
                ChildOf(root),
            ))
            .id();
        let _ = spawn_label(
            commands,
            row,
            theme,
            prefix,
            theme.text_theme.text.font_size,
            CupertinoColors::LABEL,
        );
        let _ = CupertinoTextField::borderless()
            .flex(true)
            .placeholder(placeholder)
            .spawn(commands, row, theme);
        if let Some(helper) = helper {
            let _ = spawn_label(
                commands,
                root,
                theme,
                helper,
                theme.text_theme.text.font_size,
                CupertinoColors::LABEL,
            );
        }
    }
    let grouped = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            CupertinoBgColor(CupertinoColors::SYSTEM_GROUPED_BACKGROUND),
            BackgroundColor(cupertino.resolved_color(&CupertinoColors::SYSTEM_GROUPED_BACKGROUND)),
            ChildOf(body),
        ))
        .id();
    // Flutter's inset-grouped header margin is 20 / 16 / 20 / 6
    // (`_kInsetGroupedDefaultHeaderMargin`, `cupertino/list_section.dart`),
    // but the Bevy 13 pt header line box measures 16 px where Flutter's is
    // 13 px (stitched captures: header block 38 px vs 35 px, pushing the
    // card and everything below it 3-4 px down). Trimming the top padding
    // by the 3 px line-box excess restores the reference card position.
    let header = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::new(Val::Px(20.0), Val::Px(20.0), Val::Px(13.0), Val::Px(6.0)),
                ..default()
            },
            ChildOf(grouped),
        ))
        .id();
    let _ = spawn_label(
        commands,
        header,
        cupertino,
        "Profile",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    let card = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                margin: UiRect::new(Val::Px(20.0), Val::Px(20.0), Val::ZERO, Val::Px(10.0)),
                border_radius: BorderRadius::all(Val::Px(10.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            CupertinoBgColor(CupertinoColors::SECONDARY_SYSTEM_GROUPED_BACKGROUND),
            BackgroundColor(
                cupertino.resolved_color(&CupertinoColors::SECONDARY_SYSTEM_GROUPED_BACKGROUND),
            ),
            ChildOf(grouped),
        ))
        .id();
    spawn_form_field_row(commands, card, cupertino, "Name", "Jane Doe", None);
    // Inset-grouped hairline between the rows (28 dp start inset, like the
    // crate's form-section divider without a leading widget).
    let _ = commands
        .spawn((
            Node {
                height: Val::Px(1.0),
                margin: UiRect::new(Val::Px(28.0), Val::Px(14.0), Val::ZERO, Val::ZERO),
                flex_shrink: 0.0,
                ..default()
            },
            CupertinoBgColor(CupertinoColors::SEPARATOR),
            BackgroundColor(cupertino.resolved_color(&CupertinoColors::SEPARATOR)),
            Pickable::IGNORE,
            ChildOf(card),
        ))
        .id();
    spawn_form_field_row(
        commands,
        card,
        cupertino,
        "Email",
        "jane@example.com",
        Some("Helper text"),
    );

    spawn_cupertino_caption(commands, body, cupertino, "CupertinoExpansionTile");
    // Flutter nests the expansion tile in an inset-grouped section: 20 dp top
    // margin, the grouped row surface, and a 10 dp bottom margin.
    let _ = CupertinoListSection::inset_grouped().spawn_with_content(
        commands,
        body,
        cupertino,
        |commands, group, theme| {
            let _ = CupertinoExpansionTile::new("Advanced")
                .child("Expanded content stays inside the section.")
                .spawn(commands, group, theme);
        },
    );
}

// ---------------------------------------------------------------------------
// Dialogs
// ---------------------------------------------------------------------------

/// Spawns the inline alert dialog, action sheet, popup surface and sheet previews.
pub(super) fn spawn_dialogs_section(
    commands: &mut Commands,
    grid: Entity,
    theme: &Md3Theme,
    cupertino: &CupertinoThemeData,
) {
    let section = spawn_section(commands, grid, "Cupertino Dialogs", theme);
    // Flutter's `_Section` stacks the captions and previews without extra
    // spacing; the captions already carry their own 12/6 dp padding. The
    // shared column's 10 dp row gap would add 70 dp of drift across the eight
    // children, so this section uses the gap-free Cupertino body. The 5 dp
    // top inset compensates the section title's line box (see Buttons).
    let body = spawn_cupertino_body(commands, section, 5.0, 0.0);

    // Caption bottoms pass 5 dp: the caption helper adds back the 1 dp
    // its 13 px line-height fix frees, keeping the 31 dp block Flutter
    // lays out (see `spawn_cupertino_caption_with_bottom_padding`).
    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoAlertDialog · inline",
        5.0,
    );
    let frame = spawn_cupertino_preview_frame(commands, body, 220.0);
    // Flutter's preview frame is a 320 dp phone surface, so the dialog is
    // capped at 240 dp; narrow and centre the Bevy frame the same way.
    commands
        .entity(frame)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Px(320.0);
            node.margin = UiRect::new(Val::Auto, Val::Auto, Val::ZERO, Val::ZERO);
        });
    // Inline preview: Flutter's plain `CupertinoAlertDialog` widget paints
    // no barrier (the barrier belongs to the route), so spawn settled with
    // no scrim instead of filling the preview frame with the modal barrier.
    let _ = CupertinoAlertDialog::new()
        .title("Allow notifications?")
        .content("Notifications may include alerts, sounds and icon badges.")
        .action(CupertinoDialogAction::new("Don't Allow"))
        .action(CupertinoDialogAction::new("Allow").default_action(true))
        .inline_preview(true)
        .spawn(commands, frame, cupertino);

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoActionSheet · inline",
        5.0,
    );
    let frame = spawn_cupertino_preview_frame(commands, body, 340.0);
    commands
        .entity(frame)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Px(320.0);
            node.margin = UiRect::new(Val::Auto, Val::Auto, Val::ZERO, Val::ZERO);
        });
    let _ = CupertinoActionSheet::new()
        .title("Choose a photo")
        .message("Select a source")
        .action(CupertinoActionSheetAction::new("Camera"))
        .action(CupertinoActionSheetAction::new("Delete").destructive(true))
        .cancel(CupertinoActionSheetAction::new("Cancel"))
        .inline_preview(true)
        .spawn(commands, frame, cupertino);

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoPopupSurface",
        5.0,
    );
    let row = Row::new()
        .w_full()
        .h_px(96.0)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .spawn_into(commands, Some(body));
    let popup = CupertinoPopupSurface::new().spawn(commands, row, cupertino);
    commands
        .entity(popup)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Px(220.0);
            node.height = Val::Px(56.0);
            node.align_items = AlignItems::Center;
            node.justify_content = JustifyContent::Center;
        });
    let _ = spawn_label(
        commands,
        popup,
        cupertino,
        "Popup surface",
        17.0,
        CupertinoColors::LABEL,
    );

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoSheet · inline",
        5.0,
    );
    // Flutter's inline sheet preview is a 132 dp popup surface, not a
    // full-screen modal: use the same block height and drop the modal top gap
    // so the sheet fills the frame. The sheet builder only paints a
    // left-aligned title and plain rows, so the centred title/subtitle and
    // the Cancel/Done button row from the Flutter demo are composed into
    // the spawned sheet body with crate primitives (the Dart gallery builds
    // the same content by hand inside `CupertinoPopupSurface`).
    let frame = spawn_cupertino_preview_frame(commands, body, 132.0);
    let sheet_body = CupertinoSheet::new()
        .top_gap_ratio(0.0)
        .show_drag_handle(true)
        .inline_preview(true)
        .spawn(commands, frame, cupertino);
    // The Flutter preview is a fixed 132 dp surface; pin the sheet body to
    // the frame height and clip so the composed content cannot spill past
    // the section (the crate sheet otherwise sizes to 100% of the frame
    // plus its content).
    commands
        .entity(sheet_body)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.height = Val::Px(132.0);
            node.overflow = Overflow::clip();
        });
    let centered = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                ..default()
            },
            ChildOf(sheet_body),
        ))
        .id();
    let sheet_title = spawn_label(
        commands,
        centered,
        cupertino,
        "Sheet title",
        17.0,
        CupertinoColors::LABEL,
    );
    commands.entity(sheet_title).insert(GalleryTextWeight(600));
    let _ = commands
        .spawn((
            Node {
                height: Val::Px(4.0),
                flex_shrink: 0.0,
                ..default()
            },
            ChildOf(sheet_body),
        ))
        .id();
    let subtitle_holder = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                ..default()
            },
            ChildOf(sheet_body),
        ))
        .id();
    let _ = spawn_label(
        commands,
        subtitle_holder,
        cupertino,
        "Secondary sheet content",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    let _ = commands
        .spawn((
            Node {
                flex_grow: 1.0,
                ..default()
            },
            ChildOf(sheet_body),
        ))
        .id();
    let button_row = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_shrink: 0.0,
                ..default()
            },
            ChildOf(sheet_body),
        ))
        .id();
    for label in ["Cancel", "Done"] {
        let button = CupertinoButton::new(label).spawn(commands, button_row, cupertino);
        commands
            .entity(button)
            .entry::<Node>()
            .and_modify(|mut node| {
                node.flex_grow = 1.0;
                node.flex_basis = Val::Px(0.0);
            });
    }
}

// ---------------------------------------------------------------------------
// Pickers
// ---------------------------------------------------------------------------

/// Spawns the picker, date picker and timer picker previews.
pub(super) fn spawn_pickers_section(
    commands: &mut Commands,
    grid: Entity,
    theme: &Md3Theme,
    cupertino: &CupertinoThemeData,
) {
    let section = spawn_section(commands, grid, "Cupertino Pickers", theme);
    // Flutter's pickers section is a plain `Column`: every caption carries its
    // own 12 dp top / 6 dp bottom padding, so the shared column's 10 dp row gap
    // is dropped here (same pattern as Dialogs and Text Inputs). The 5 dp top
    // inset compensates the section title's shorter Bevy line box (see
    // Buttons).
    let body = spawn_cupertino_body(commands, section, 5.0, 0.0);

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoPicker · itemExtent 32",
        5.0,
    );
    let picker = CupertinoPicker::new()
        .items(["Item 1", "Item 2", "Item 3"])
        .item_extent(32.0)
        .visible_items(3)
        .spawn(commands, body, cupertino);
    commands
        .entity(picker)
        .insert(ParityKey("cupertino.picker"));
    commands.entity(picker).observe(on_cupertino_picker_changed);
    let picker_value = spawn_label(
        commands,
        body,
        cupertino,
        "Selected: Item 1",
        12.0,
        CupertinoColors::LABEL,
    );
    commands.entity(picker_value).insert((
        CupertinoPickerValueLabel,
        ParityKey("cupertino.pickerValue"),
    ));

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoDatePicker · date",
        5.0,
    );
    // Flutter wraps the date picker in a keyed `SizedBox(height: 150)`
    // (`cupertino.dart:742-751`), so the key sits on the full-width box.
    let date_box = spawn_keyed_sized_box(commands, body, "cupertino.datePicker", 150.0);
    let date = CupertinoDatePicker::new(
        CupertinoDatePickerMode::Date,
        CupertinoDateTime::new(2026, 6, 15, 0, 0, 0),
    )
    .height(150.0)
    .spawn(commands, date_box, cupertino);
    commands
        .entity(date)
        .entry::<Node>()
        .and_modify(|mut node| {
            // Flutter centres the 320 dp picker inside the section width.
            node.margin = UiRect::new(Val::Auto, Val::Auto, Val::ZERO, Val::ZERO);
        });
    let _ = spawn_label(
        commands,
        body,
        cupertino,
        "Date: 2026-06-15",
        12.0,
        CupertinoColors::LABEL,
    );

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoTimerPicker",
        5.0,
    );
    // Flutter wraps the timer picker in a keyed `SizedBox(height: 216)`
    // (`cupertino.dart:760-769`).
    let timer_box = spawn_keyed_sized_box(commands, body, "cupertino.timerPicker", 216.0);
    let timer = CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 0)
        .spawn(commands, timer_box, cupertino);
    commands
        .entity(timer)
        .entry::<Node>()
        .and_modify(|mut node| {
            // Flutter centres the 342 dp timer picker inside the section width.
            node.margin = UiRect::new(Val::Auto, Val::Auto, Val::ZERO, Val::ZERO);
        });
    let _ = spawn_label(
        commands,
        body,
        cupertino,
        "Timer: 0:00:00",
        12.0,
        CupertinoColors::LABEL,
    );
}

/// Spawns the keyed full-width `SizedBox(height)` wrapper Flutter puts
/// around the Cupertino pickers (`cupertino.dart:742-769`): the key rect
/// spans the section width at the picker's height, while the picker keeps
/// its intrinsic width, centred via its auto margins.
fn spawn_keyed_sized_box(
    commands: &mut Commands,
    parent: Entity,
    key: &'static str,
    height: f32,
) -> Entity {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(height),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            ParityKey(key),
            ChildOf(parent),
        ))
        .id()
}

/// Marker for the live `Value: …` line under the Cupertino text field.
#[derive(Component)]
struct CupertinoTextFieldValueLabel;

/// Marker for the live `Selected: Item N` line under the Cupertino picker.
#[derive(Component)]
struct CupertinoPickerValueLabel;

/// Mirrors the text field's controller text into its `Value: …` line,
/// like Flutter's `onChanged: (_) => setState(() {})` re-reading
/// `_nameController.text` in the label below the field.
fn on_cupertino_text_field_changed(
    changed: On<CupertinoTextChanged>,
    mut labels: Query<&mut Text, With<CupertinoTextFieldValueLabel>>,
) {
    for mut text in &mut labels {
        text.0 = format!("Value: {}", changed.text);
    }
}

/// Mirrors the picker's settled index into its `Selected: Item N` line.
fn on_cupertino_picker_changed(
    changed: On<CupertinoPickerChanged>,
    mut labels: Query<&mut Text, With<CupertinoPickerValueLabel>>,
) {
    for mut text in &mut labels {
        text.0 = format!("Selected: Item {}", changed.index + 1);
    }
}

// ---------------------------------------------------------------------------
// Text inputs
// ---------------------------------------------------------------------------

/// Spawns the text field, form row, search field and selection toolbar previews.
pub(super) fn spawn_text_inputs_section(
    commands: &mut Commands,
    grid: Entity,
    theme: &Md3Theme,
    cupertino: &CupertinoThemeData,
) {
    let section = spawn_section(commands, grid, "Cupertino Text Inputs", theme);
    // Flutter's `_Section` stacks the captions and previews without extra
    // spacing; the captions already carry their own 12/6 dp padding. The
    // shared column's 10 dp row gap would drift every child, so this section
    // uses the gap-free Cupertino body (same pattern as the Dialogs section).
    // The 5 dp top inset absorbs the section title's effective line-box
    // delta (29 dp title less the 5 dp bottom margin in `spawn_section`
    // nets the old 24 dp box, 5 dp short of Flutter's 29 dp title + 12 dp
    // gap), landing the first caption on Flutter's row; every caption
    // block below already matches Flutter's height, so the whole section
    // follows.
    let body = spawn_cupertino_body(commands, section, 5.0, 0.0);

    // Caption bottoms pass 5 dp for the same block-height reason as the
    // Dialogs section (the helper's 13 px line height plus its +1 dp
    // bottom restoration keeps Flutter's 31 dp caption block).
    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoTextField",
        5.0,
    );
    let text_field = CupertinoTextField::new()
        .placeholder("Type something")
        .prefix(CupertinoIcon::Person.glyph())
        .clear_button_mode(CupertinoOverlayVisibilityMode::WhileEditing)
        .spawn(commands, body, cupertino);
    commands
        .entity(text_field)
        .insert(ParityKey("cupertino.textField"))
        .observe(on_cupertino_text_field_changed);
    // Flutter mirrors the controller into a 12 pt line below the field.
    let text_field_value = spawn_label(
        commands,
        body,
        cupertino,
        "Value: ",
        12.0,
        CupertinoColors::LABEL,
    );
    commands.entity(text_field_value).insert((
        CupertinoTextFieldValueLabel,
        ParityKey("cupertino.textFieldValue"),
    ));

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoTextFormFieldRow",
        5.0,
    );
    // `CupertinoFormSection.insetGrouped`: a 20 / 0 / 20 / 10 dp margin of
    // `systemGroupedBackground` around a white 10 dp-radius card that holds
    // the 47 dp row.
    let grouped = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            CupertinoBgColor(CupertinoColors::SYSTEM_GROUPED_BACKGROUND),
            BackgroundColor(cupertino.resolved_color(&CupertinoColors::SYSTEM_GROUPED_BACKGROUND)),
            ChildOf(body),
        ))
        .id();
    let card = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                margin: UiRect::new(Val::Px(20.0), Val::Px(20.0), Val::ZERO, Val::Px(10.0)),
                border_radius: BorderRadius::all(Val::Px(10.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            CupertinoBgColor(CupertinoColors::SECONDARY_SYSTEM_GROUPED_BACKGROUND),
            BackgroundColor(
                cupertino.resolved_color(&CupertinoColors::SECONDARY_SYSTEM_GROUPED_BACKGROUND),
            ),
            ChildOf(grouped),
        ))
        .id();
    let _ = CupertinoTextFormFieldRow::new("Nickname")
        .placeholder("Nickname")
        .spawn(commands, card, cupertino);

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoSearchTextField",
        5.0,
    );
    let search = CupertinoSearchTextField::new()
        .placeholder("Search")
        .spawn(commands, body, cupertino);
    commands
        .entity(search)
        .insert(ParityKey("cupertino.searchField"));

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoTextSelectionToolbar",
        5.0,
    );
    let frame = spawn_cupertino_preview_frame(commands, body, 120.0);
    // Flutter anchors above the point (300, 100); the Rust toolbar centres
    // on the anchor rect's top-middle, so the rect is placed symmetric
    // around that point.
    let anchor = Rect::from_corners(Vec2::new(252.0, 100.0), Vec2::new(348.0, 116.0));
    let _ = CupertinoTextSelectionToolbar::new(anchor)
        .actions([
            CupertinoTextSelectionActionKind::Cut,
            CupertinoTextSelectionActionKind::Copy,
            CupertinoTextSelectionActionKind::Paste,
        ])
        .spawn(commands, frame, cupertino);
}

// ---------------------------------------------------------------------------
// Feedback
// ---------------------------------------------------------------------------

/// Spawns the activity indicators, scrollbar and sliver refresh control previews.
pub(super) fn spawn_feedback_section(
    commands: &mut Commands,
    grid: Entity,
    theme: &Md3Theme,
    cupertino: &CupertinoThemeData,
) {
    let section = spawn_section(commands, grid, "Cupertino Feedback", theme);
    // The 5 dp top inset compensates the section title's line box (see
    // Buttons), keeping the first caption at the Flutter offset. The shared
    // column's 10 dp row gap is dropped here via the gap-free Cupertino body
    // (captions carry their own padding, like the Dialogs/Text Inputs
    // sections), or every row sits 10 dp lower than the reference.
    let body = spawn_cupertino_body(commands, section, 5.0, 0.0);

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoActivityIndicator · animating + determinate",
        5.0,
    );
    let row = spawn_row(commands, body);
    // Flutter's row is `Row(spacing: 16)` (`cupertino.dart:904`); the
    // shared gallery row's 12 dp gap put the second and third indicators
    // 4 dp and 8 dp left of the reference.
    commands.entity(row).entry::<Node>().and_modify(|mut node| {
        node.column_gap = Val::Px(16.0);
    });
    let activity = CupertinoActivityIndicator::new()
        .radius(10.0)
        .spawn(commands, row, cupertino);
    commands
        .entity(activity)
        .insert(ParityKey("cupertino.activity"));
    let _ = CupertinoActivityIndicator::partially_revealed(0.6)
        .radius(10.0)
        .spawn(commands, row, cupertino);
    let _ = CupertinoActivityIndicator::new()
        .animating(false)
        .radius(10.0)
        .spawn(commands, row, cupertino);

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoScrollbar",
        5.0,
    );
    let scheme = theme.color_scheme();
    let mut scrollbar = CupertinoScrollbar::vertical()
        .thumb_visibility(true)
        .extents(Vec2::new(280.0, 120.0), Vec2::new(280.0, 20.0 * 28.0));
    for index in 0..20_usize {
        let mut line = Container::new()
            .w_full()
            .h_px(28.0)
            .padding_xy(8.0, 0.0)
            .align_items(AlignItems::Center);
        line.style_mut().flex_shrink = 0.0;
        line.style_mut().min_height = Val::Px(28.0);
        scrollbar = scrollbar.child(
            line.child(
                UiText::new(format!("Scroll row {}", index + 1))
                    .size(theme.scaled_sp(12.0))
                    .color(scheme.on_surface),
            ),
        );
    }
    let view = scrollbar.spawn(commands, body);
    commands
        .entity(view)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.height = Val::Px(120.0);
        });

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoSliverRefreshControl",
        5.0,
    );
    // Flutter frames the control in a 160 dp `CustomScrollView` with the
    // refresh sliver above a list of 32 dp rows. Mirror that here with a real
    // bouncing `ScrollView`: the refresh control binds to the list via
    // `scroll_entity`, so drags on the rows open the list's leading
    // overscroll, which feeds the pull extent (arming past 100 dp, firing
    // `CupertinoRefreshTriggered` once) while the control itself paints as
    // an absolute overlay above the viewport top. At rest the indicator is
    // retracted (its height is 0), so the rows fill the same 160 dp frame
    // as the reference and the section contributes the same height; the
    // Flutter demo's `onRefresh` completes immediately, so the resting
    // capture is unchanged.
    let refresh_list = ScrollView::new(ScrollAxis::Vertical)
        .physics(ScrollPhysics::Bouncing)
        .always_scrollable(true)
        .show_scrollbar(false)
        .spawn_into(commands, Some(body));
    commands
        .entity(refresh_list)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Percent(100.0);
            node.height = Val::Px(160.0);
        });
    let refresh = CupertinoSliverRefreshControl::new()
        .scroll_entity(refresh_list)
        .spawn(commands, refresh_list, cupertino);
    // The demo's `onRefresh` completes immediately: on drag end, an armed
    // release goes straight through the refresh hold into the retract
    // (the step system releases the bound pull on the same edge and
    // settling the overscroll back to 0 is the scroll view's own spring).
    // Below the threshold the release simply retracts.
    commands.entity(refresh_list).observe(
        move |_end: On<PointerDragEnd>, mut states: Query<&mut CupertinoRefreshControlState>| {
            if let Ok(mut state) = states.get_mut(refresh) {
                state.release();
                if state.mode.is_refreshing() {
                    state.complete();
                }
            }
        },
    );
    for index in 1..=5 {
        let row = commands
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(32.0),
                    flex_shrink: 0.0,
                    align_items: AlignItems::Center,
                    padding: UiRect {
                        left: Val::Px(16.0),
                        right: Val::Px(16.0),
                        ..default()
                    },
                    ..default()
                },
                ChildOf(refresh_list),
            ))
            .id();
        let _ = spawn_label(
            commands,
            row,
            cupertino,
            format!("Refresh row {index}"),
            12.0,
            CupertinoColors::LABEL,
        );
    }
}
