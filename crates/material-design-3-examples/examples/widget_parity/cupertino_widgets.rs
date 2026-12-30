//! The Cupertino widget of each Cupertino case, spawned exactly as a
//! kit user would write it with builder defaults. Sizes and colours
//! are never adjusted towards the Flutter picture: differences are
//! what this test has to find.

use bevy::asset::Handle;
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontSource, FontWeight, LetterSpacing, TextFont};
use bevy::ui::PositionType;

use bevy_ui_cupertino::{
    CupertinoActionSheet, CupertinoActionSheetAction, CupertinoActionSheetState,
    CupertinoActivated, CupertinoActivityIndicator, CupertinoAlertDialog,
    CupertinoAlertDialogState, CupertinoButton, CupertinoCheckbox, CupertinoClearButtonMode,
    CupertinoColors, CupertinoDatePicker, CupertinoDatePickerMode, CupertinoDateTime,
    CupertinoDialogAction, CupertinoDialogActionActivated, CupertinoIcon, CupertinoListSection,
    CupertinoListTile, CupertinoNavigationBar, CupertinoPageScaffold, CupertinoPicker,
    CupertinoRadio, CupertinoSearchTextField, CupertinoSegmentedControl, CupertinoSlider,
    CupertinoSlidingSegmentedControl, CupertinoSwitch, CupertinoTabBar, CupertinoTabItem,
    CupertinoTextField, CupertinoThemeData, CupertinoTimerPicker, CupertinoTimerPickerMode,
    CupertinoWidgetContent,
};

/// Spawns the Cupertino case widget as a child of the case root.
///
/// Returns `false` for an unknown id.
#[allow(
    clippy::too_many_lines,
    reason = "one match arm per parity case; each arm is a few lines of builder calls"
)]
pub(crate) fn spawn_cupertino_widget(
    commands: &mut Commands<'_, '_>,
    root: Entity,
    case_id: &str,
    theme: &CupertinoThemeData,
    font: &Handle<Font>,
) -> bool {
    match case_id {
        "control_cupertino_text" => {
            // Flutter: Text('Hamburgefonstiv 123',
            // style: CupertinoTheme.of(context).textTheme.textStyle).
            // The kit spelling is a plain Text node in the theme's
            // text style metrics and its label colour, with the same
            // Inter file the Flutter side registered under
            // `CupertinoSystemText`.
            let style = &theme.text_theme.text;
            commands.entity(root).with_children(|parent| {
                parent.spawn((
                    Text::new("Hamburgefonstiv 123"),
                    TextFont {
                        font: FontSource::Handle(font.clone()),
                        font_size: FontSize::Px(theme.scaled_style_size(style)),
                        weight: FontWeight(style.font_weight),
                        ..default()
                    },
                    LetterSpacing::Px(style.letter_spacing),
                    TextColor(
                        theme.resolved_color(
                            &style
                                .resolved_binding_color()
                                .unwrap_or(CupertinoColors::LABEL),
                        ),
                    ),
                    Node::default(),
                ));
            });
        }
        // Flutter: CupertinoButton(onPressed: () {}, child: Text('Save')).
        "cupertino_button_plain" => {
            let _ = CupertinoButton::new("Save").spawn(commands, root, theme);
        }
        // Flutter: CupertinoButton.filled(onPressed: () {}, ...).
        "cupertino_button_filled" => {
            let _ = CupertinoButton::filled("Save").spawn(commands, root, theme);
        }
        // Flutter: CupertinoButton.tinted(onPressed: () {}, ...).
        "cupertino_button_tinted" => {
            let _ = CupertinoButton::tinted("Save").spawn(commands, root, theme);
        }
        // Flutter: CupertinoButton.filled(onPressed: null, ...).
        "cupertino_button_disabled" => {
            let _ = CupertinoButton::filled("Save")
                .disabled(true)
                .spawn(commands, root, theme);
        }
        // Flutter: CupertinoSwitch(value: false, onChanged:) held by a
        // StatefulBuilder, so a click toggles it. The kit switch
        // toggles its own state on click.
        "cupertino_switch" => {
            let _ = CupertinoSwitch::new(false).spawn(commands, root, theme);
        }
        // Flutter: CupertinoCheckbox(value: false, onChanged:) held by
        // a StatefulBuilder.
        "cupertino_checkbox" => {
            let _ = CupertinoCheckbox::unchecked().spawn(commands, root, theme);
        }
        // Flutter: RadioGroup<int>(groupValue: null, child:
        // CupertinoRadio<int>(value: 0)) held by a StatefulBuilder, so
        // a click selects it. The kit radio's group owner is its
        // spawn parent by default, like Flutter's RadioGroup ancestor.
        // Flutter: CupertinoCheckbox(value: true, onChanged: null)
        // — a disabled checked box, whose translucent check stroke
        // exposes any double-blending at the check joint.
        "cupertino_checkbox_disabled_checked" => {
            let _ = CupertinoCheckbox::checked()
                .disabled()
                .spawn(commands, root, theme);
        }
        "cupertino_radio" => {
            let _ = CupertinoRadio::new(0).spawn(commands, root, theme);
        }
        // Flutter: CupertinoActivityIndicator() with its defaults.
        "cupertino_activity_indicator" => {
            let _ = CupertinoActivityIndicator::new().spawn(commands, root, theme);
        }
        // Flutter: CupertinoListSection with base CupertinoListTiles
        // (leading Icon(CupertinoIcons.wifi/bluetooth), title, subtitle,
        // additionalInfo and CupertinoListTileChevron trailing, onTap).
        "cupertino_list_base" => {
            let section = CupertinoListSection::new()
                .header("Connectivity")
                .row(
                    CupertinoListTile::new("Wi-Fi")
                        .leading(CupertinoIcon::Wifi.glyph())
                        .subtitle("Home network")
                        .additional_info("On")
                        .trailing_chevron(true)
                        .on_tap(true),
                )
                .row(
                    CupertinoListTile::new("Bluetooth")
                        .leading(CupertinoIcon::Bluetooth.glyph())
                        .additional_info("Off")
                        .trailing_chevron(true)
                        .on_tap(true),
                );
            let _ = spawn_section_filled(commands, root, theme, &section);
        }
        // Flutter: CupertinoListSection.insetGrouped with notched
        // CupertinoListTile.notched tiles in the same slots.
        "cupertino_list_inset_grouped" => {
            let section = CupertinoListSection::inset_grouped()
                .footer("Changes apply immediately")
                .row(
                    CupertinoListTile::notched("General")
                        .leading(CupertinoIcon::Settings.glyph())
                        .subtitle("Software Update")
                        .additional_info("On")
                        .trailing_chevron(true)
                        .on_tap(true),
                )
                .row(
                    CupertinoListTile::notched("Privacy & Security")
                        .leading(CupertinoIcon::Lock.glyph())
                        .subtitle("Location, Tracking")
                        .trailing_chevron(true)
                        .on_tap(true),
                );
            let _ = spawn_section_filled(commands, root, theme, &section);
        }
        // Flutter: CupertinoPageScaffold(navigationBar:
        // CupertinoNavigationBar(middle: Text('Settings'),
        // previousPageTitle: 'Home', trailing: Icon(CupertinoIcons.plus)))
        // on a route that can pop, so the implied back button shows.
        // The kit trailing slot takes a pre-spawned entity: the same
        // plus glyph at the slot's 32 dp icon size in the primary
        // colour (Flutter's trailing `IconTheme` merge, size 32).
        "cupertino_navigation_bar" => {
            let trailing = CupertinoWidgetContent::icon(CupertinoIcon::Plus).spawn_into(
                commands,
                root,
                theme,
                32.0,
                FontWeight::NORMAL,
                0.0,
                theme.primary_color,
            );
            let bar = CupertinoNavigationBar::new("Settings")
                .previous_page_title("Home")
                .trailing(trailing);
            let _ = CupertinoPageScaffold::new()
                .navigation_bar(bar)
                .spawn(commands, root, theme);
        }
        // Flutter: CupertinoTabBar held by a StatefulBuilder, so a tap
        // switches currentIndex; the kit bar switches its own state.
        "cupertino_tab_bar" => {
            let _ = CupertinoTabBar::new([
                CupertinoTabItem::new(CupertinoIcon::Home, "Home")
                    .active_icon(CupertinoIcon::HouseFill),
                CupertinoTabItem::new(CupertinoIcon::Map, "Map")
                    .active_icon(CupertinoIcon::MapFill),
                CupertinoTabItem::new(CupertinoIcon::Bell, "Alerts")
                    .active_icon(CupertinoIcon::BellFill),
            ])
            .spawn(commands, root, theme);
        }
        // Flutter: CupertinoSlider(value: 0.5, onChanged:) held by a
        // StatefulBuilder, so a drag moves the thumb.
        "cupertino_slider" => {
            let _ = CupertinoSlider::new(0.5).spawn(commands, root, theme);
        }
        // Flutter: CupertinoSlider(value: 0.5, onChanged: null).
        "cupertino_slider_disabled" => {
            let _ = CupertinoSlider::new(0.5)
                .disabled()
                .spawn(commands, root, theme);
        }
        // Flutter: CupertinoSegmentedControl<int>(children: One/Two/Three,
        // groupValue: 0, onValueChanged:) held by a StatefulBuilder.
        "cupertino_segmented" => {
            let _ = CupertinoSegmentedControl::new([(0, "One"), (1, "Two"), (2, "Three")], Some(0))
                .spawn(commands, root, theme);
        }
        // Flutter: the same control with every child in disabledChildren.
        "cupertino_segmented_disabled" => {
            let _ = CupertinoSegmentedControl::new([(0, "One"), (1, "Two"), (2, "Three")], Some(0))
                .disabled()
                .spawn(commands, root, theme);
        }
        // Flutter: CupertinoSlidingSegmentedControl<int>(children:
        // One/Two/Three, groupValue: 0, onValueChanged:) held by a
        // StatefulBuilder.
        "cupertino_sliding_segmented" => {
            let _ = CupertinoSlidingSegmentedControl::new(
                [(0, "One"), (1, "Two"), (2, "Three")],
                Some(0),
            )
            .spawn(commands, root, theme);
        }
        // Flutter: the same control with every child in disabledChildren.
        "cupertino_sliding_segmented_disabled" => {
            let _ = CupertinoSlidingSegmentedControl::new(
                [(0, "One"), (1, "Two"), (2, "Three")],
                Some(0),
            )
            .disabled()
            .spawn(commands, root, theme);
        }
        // Flutter: a plain CupertinoButton 'Show dialog' that calls
        // showCupertinoDialog with a CupertinoAlertDialog (title,
        // content, a default Cancel and a destructive Delete). The
        // kit button presents the same dialog on activation, so its
        // entry spring starts on the tap frame.
        "cupertino_alert_dialog" => {
            spawn_presenter_button(
                commands,
                root,
                theme,
                "Show dialog",
                |commands, host, theme| {
                    let _ = CupertinoAlertDialog::new()
                        .title("Delete this file?")
                        .content("This action cannot be undone.")
                        .action(CupertinoDialogAction::new("Cancel").default_action(true))
                        .action(CupertinoDialogAction::new("Delete").destructive(true))
                        .spawn(commands, host, theme);
                },
            );
        }
        // Flutter: the same button presenting an alert whose three
        // actions stack vertically.
        "cupertino_alert_dialog_stacked" => {
            spawn_presenter_button(
                commands,
                root,
                theme,
                "Show dialog",
                |commands, host, theme| {
                    let _ = CupertinoAlertDialog::new()
                        .title("Discard this draft?")
                        .content("Your changes will be lost.")
                        .action(CupertinoDialogAction::new("Discard Draft").destructive(true))
                        .action(CupertinoDialogAction::new("Keep Draft").default_action(true))
                        .action(CupertinoDialogAction::new("Cancel"))
                        .spawn(commands, host, theme);
                },
            );
        }
        // Flutter: a plain CupertinoButton 'Show sheet' that calls
        // showCupertinoModalPopup with a CupertinoActionSheet
        // (title, message, two actions and a Cancel cancel button).
        "cupertino_action_sheet" => {
            spawn_presenter_button(
                commands,
                root,
                theme,
                "Show sheet",
                |commands, host, theme| {
                    let _ = CupertinoActionSheet::new()
                        .title("Share this file")
                        .message("Choose how to send it.")
                        .action(CupertinoActionSheetAction::new("AirDrop"))
                        .action(CupertinoActionSheetAction::new("Messages"))
                        .cancel(CupertinoActionSheetAction::new("Cancel"))
                        .spawn(commands, host, theme);
                },
            );
        }
        // Flutter: CupertinoTextField(placeholder: 'Email address',
        // clearButtonMode: editing) with its defaults otherwise.
        "cupertino_text_field" => {
            let _ = CupertinoTextField::new()
                .placeholder("Email address")
                .clear_button_mode(CupertinoClearButtonMode::WhileEditing)
                .spawn(commands, root, theme);
        }
        // Flutter: CupertinoTextField(controller: 'ada@example.com',
        // placeholder: 'Email address', enabled: false).
        "cupertino_text_field_disabled" => {
            let _ = CupertinoTextField::new()
                .value("ada@example.com")
                .placeholder("Email address")
                .disabled(true)
                .spawn(commands, root, theme);
        }
        // Flutter: CupertinoSearchTextField() with its defaults (the
        // stock "Search" placeholder included).
        "cupertino_search_text_field" => {
            let _ = CupertinoSearchTextField::new().spawn(commands, root, theme);
        }
        // Flutter: CupertinoPicker(itemExtent: 32, children: fruit names)
        // with a FixedExtentScrollController held by a StatefulBuilder
        // at initial item 4.
        "cupertino_picker" => {
            let _ = CupertinoPicker::new()
                .items(PICKER_FRUITS)
                .item_extent(32.0)
                .initial_index(4)
                .spawn(commands, root, theme);
        }
        // Flutter: the same picker with useMagnifier: true and
        // magnification: 1.1.
        "cupertino_picker_magnifier" => {
            let _ = CupertinoPicker::new()
                .items(PICKER_FRUITS)
                .item_extent(32.0)
                .initial_index(4)
                .use_magnifier(true)
                .magnification(1.1)
                .spawn(commands, root, theme);
        }
        // Flutter: the magnifier picker at magnification 1.5 with
        // the "May" descender directly above the selection (rest
        // band-clip coverage).
        "cupertino_picker_magnifier_rest" => {
            let _ = CupertinoPicker::new()
                .items(["May", "June", "July"])
                .item_extent(32.0)
                .initial_index(1)
                .use_magnifier(true)
                .magnification(1.5)
                .spawn(commands, root, theme);
        }
        // Flutter: CupertinoDatePicker(mode: date, initialDateTime:
        // 2024-06-15 12:30) held by a StatefulBuilder.
        "cupertino_date_picker" => {
            let _ = CupertinoDatePicker::new(
                CupertinoDatePickerMode::Date,
                CupertinoDateTime::new(2024, 6, 15, 12, 30, 0),
            )
            .spawn(commands, root, theme);
        }
        // Flutter: CupertinoDatePicker(mode: time, initialDateTime:
        // 2024-06-15 14:30) held by a StatefulBuilder.
        "cupertino_date_picker_time" => {
            let _ = CupertinoDatePicker::new(
                CupertinoDatePickerMode::Time,
                CupertinoDateTime::new(2024, 6, 15, 14, 30, 0),
            )
            .spawn(commands, root, theme);
        }
        // Flutter: CupertinoDatePicker(mode: dateAndTime,
        // initialDateTime: 2024-06-15 14:30) held by a StatefulBuilder.
        "cupertino_date_picker_datetime" => {
            let _ = CupertinoDatePicker::new(
                CupertinoDatePickerMode::DateAndTime,
                CupertinoDateTime::new(2024, 6, 15, 14, 30, 0),
            )
            .spawn(commands, root, theme);
        }
        // Flutter: CupertinoTimerPicker(mode: hms, initialTimerDuration:
        // 1h 23m 45s) held by a StatefulBuilder.
        "cupertino_timer_picker" => {
            let _ = CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 3_600 + 23 * 60 + 45)
                .spawn(commands, root, theme);
        }
        _ => return false,
    }
    true
}

/// Spawns a plain button that presents a modal (dialog or sheet)
/// over the whole case canvas on activation, like Flutter's
/// `showCupertinoDialog` / `showCupertinoModalPopup` routes over the
/// page. The button spawns before the full-canvas host so the
/// presented modal's barrier paints over it; the host itself must
/// not block picking to the button underneath it.
fn spawn_presenter_button<F>(
    commands: &mut Commands<'_, '_>,
    root: Entity,
    theme: &CupertinoThemeData,
    label: &str,
    present: F,
) where
    F: Fn(&mut Commands<'_, '_>, Entity, &CupertinoThemeData) + Send + Sync + 'static,
{
    let button = CupertinoButton::new(label).spawn(commands, root, theme);
    let mut host = Entity::PLACEHOLDER;
    commands.entity(root).with_children(|parent| {
        host = parent
            .spawn((
                Pickable::IGNORE,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
            ))
            .id();
    });
    let theme = theme.clone();
    commands.entity(button).observe(
        move |_: On<CupertinoActivated>, mut commands: Commands<'_, '_>| {
            present(&mut commands, host, &theme);
        },
    );
    // The Flutter actions pop the route from their `onPressed`; the
    // kit side dismisses the presented modal when one of its
    // actions activates (the host's job, as in the gallery samples).
    commands.add_observer(dismiss_on_action_activated);
}

/// Dismisses the presented dialog or sheet an activated action
/// belongs to, walking up from the action button to its modal root.
fn dismiss_on_action_activated(
    event: On<CupertinoDialogActionActivated>,
    parents: Query<&ChildOf>,
    mut dialogs: Query<&mut CupertinoAlertDialogState>,
    mut sheets: Query<&mut CupertinoActionSheetState>,
) {
    let mut current = event.entity;
    loop {
        if let Ok(mut state) = dialogs.get_mut(current) {
            state.dismiss();
            return;
        }
        if let Ok(mut state) = sheets.get_mut(current) {
            state.dismiss();
            return;
        }
        match parents.get(current) {
            Ok(parent) => current = parent.parent(),
            Err(_) => return,
        }
    }
}
/// Fruit labels of the `cupertino_picker` cases, in order.
const PICKER_FRUITS: [&str; 12] = [
    "Apple",
    "Banana",
    "Cherry",
    "Date",
    "Elderberry",
    "Fig",
    "Grape",
    "Honeydew",
    "Kiwi",
    "Lemon",
    "Mango",
    "Nectarine",
];

/// Spawns a list section inside a wrapper that fills the offered
/// height with the section background colour.
///
/// Flutter's section `Column` takes the max height of its loose
/// constraints, so the grouped background paints to the bottom of
/// the case canvas; the kit section sizes to its content (stacked
/// sections must not each claim the full height), so the harness
/// supplies the filling wrapper a host page would.
fn spawn_section_filled(
    commands: &mut Commands<'_, '_>,
    root: Entity,
    theme: &CupertinoThemeData,
    section: &CupertinoListSection,
) -> Entity {
    let wrapper = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(theme.resolved_color(&CupertinoColors::SYSTEM_GROUPED_BACKGROUND)),
            ChildOf(root),
        ))
        .id();
    section.spawn(commands, wrapper, theme)
}
