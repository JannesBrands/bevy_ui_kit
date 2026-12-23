//! Gallery section: selection. Owned by one worker; add variants freely.

use super::shared::spawn_caption;
use super::*;

use bevy::ecs::observer::Observer;
use bevy::picking::events::PointerClick;
use bevy::ui_widgets::Button as UiWidgetButton;

use bevy_ui_material::components::actions::{Md3SegmentedButton, Md3SegmentedButtonState};
use bevy_ui_material::components::containment::Md3DialogState;
use bevy_ui_material::components::selection::{
    Md3CheckboxListTile, Md3CheckboxValue, Md3ChipDeleted, Md3DatePickerMode, Md3DatePickerState,
    Md3DropdownMenu, Md3ListTileControlAffinity, Md3MenuDensity, Md3MenuStyle, Md3RadioGroupState,
    Md3RadioListTile, Md3SliderOrientation, Md3SwitchListTile, Md3TimePickerMode,
    Md3TimePickerState,
};
use bevy_ui_material::core::events::{Activate, Md3Date, Md3TimePicked};
use bevy_ui_material::{Md3DatePicker, Md3PopupMenuButton, Md3TimePicker};

/// Spawns the Selection category: checkboxes, radio buttons, switches, chips,
/// sliders, menus, date and time pickers, and segmented buttons.
pub(super) fn spawn_selection_section(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    // One global Activate observer opens the time-picker dialog for taps on
    // the dial preview cards: button descendants stop PointerClick
    // propagation and Activate is targeted (non-bubbling), so neither a
    // root PointerClick nor a root Activate observer can see field-button
    // taps. The handler walks the event target's ancestors for the dial
    // ParityKeys. Registered once per process (section respawns on driver
    // resets must not accumulate observers).
    static TIME_PICKER_OPENER_REGISTERED: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);
    if !TIME_PICKER_OPENER_REGISTERED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        commands.spawn(Observer::new(open_time_picker_dialog_global));
    }
    // ------------------------------------------------------------------
    // Overview
    // ------------------------------------------------------------------
    let section = spawn_section(commands, grid, "Selection", theme);
    let body = spawn_column(commands, section);

    let toggles = spawn_row(commands, body);
    let _checkbox = Md3Checkbox::checked()
        .label("Remember me")
        .spawn(commands, toggles, theme);
    let _switch = Md3Switch::new(true)
        .with_icons()
        .label("Notifications")
        .spawn(commands, toggles, theme);
    let _radio_a = Md3RadioButton::new(0)
        .selected(true)
        .label("Option A")
        .spawn(commands, toggles, theme);
    let _radio_b = Md3RadioButton::new(1)
        .label("Option B")
        .spawn(commands, toggles, theme);
    commands
        .entity(toggles)
        .insert(Md3RadioGroupState::new(2).with_selected(0));

    // ------------------------------------------------------------------
    // Checkboxes
    // ------------------------------------------------------------------
    let section = spawn_section(commands, grid, "Checkboxes", theme);
    let body = spawn_column(commands, section);
    let row = spawn_row(commands, body);
    commands
        .entity(row)
        .insert(ParityKey("selection-checkbox-row"));
    for (label, checkbox) in [
        ("Checked", Md3Checkbox::checked()),
        ("Unchecked", Md3Checkbox::new()),
        ("Indeterminate", Md3Checkbox::indeterminate()),
        ("Error", Md3Checkbox::checked().error()),
        ("Error empty", Md3Checkbox::new().error()),
        ("Disabled checked", Md3Checkbox::checked().disabled()),
        ("Disabled unchecked", Md3Checkbox::new().disabled()),
    ] {
        let _ = checkbox.label(label).spawn(commands, row, theme);
    }

    // Checkbox list tiles: the whole 56/72 dp row is the tab stop and toggles
    // the embedded 48 dp checkbox, exactly like Flutter's `CheckboxListTile`
    // (`checkbox_list_tile.dart:527-564`).
    spawn_caption(commands, body, theme, "Checkbox list tiles", 11.0);
    let tiles = spawn_column(commands, body);
    commands
        .entity(tiles)
        .insert(ParityKey("selection-checkbox-tiles"));
    // Flutter paints this block lifted by `_selectionBodyLift` (6 dp,
    // `Transform.translate` in `_liftedBody`) without changing its layout
    // height, so its section container ends ~5 dp below the painted tiles.
    // The 5 dp bottom margin keeps the Bevy section height identical without
    // moving any painted row.
    commands
        .entity(tiles)
        .entry::<Node>()
        .and_modify(|mut node| node.margin.bottom = Val::Px(5.0));
    let _ = Md3CheckboxListTile::new("Leading checkbox")
        .subtitle("ControlAffinity.leading")
        .value(Md3CheckboxValue::Checked)
        .control_affinity(Md3ListTileControlAffinity::Leading)
        .spawn(commands, tiles, theme);
    let _ = Md3CheckboxListTile::new("Trailing checkbox")
        .subtitle("ControlAffinity.trailing")
        .value(Md3CheckboxValue::Unchecked)
        .control_affinity(Md3ListTileControlAffinity::Trailing)
        .spawn(commands, tiles, theme);
    let _ = Md3CheckboxListTile::new("Tristate")
        .subtitle("Cycles null, false, true")
        .value(Md3CheckboxValue::Indeterminate)
        .tristate(true)
        .spawn(commands, tiles, theme);
    let _ = Md3CheckboxListTile::new("Disabled checkbox")
        .subtitle("Row ignores taps")
        .value(Md3CheckboxValue::Checked)
        .disabled()
        .spawn(commands, tiles, theme);

    // ------------------------------------------------------------------
    // Radio buttons
    // ------------------------------------------------------------------
    let section = spawn_section(commands, grid, "Radio buttons", theme);
    let body = spawn_column(commands, section);

    // Flutter nests each keyed `Wrap`/`Column` inside a keyed `RadioGroup`
    // (`selection-radio-enabled-group` → `selection-radio-enabled`, and so
    // on). The outer entity owns the `Md3RadioGroupState`; the buttons name
    // it explicitly through `.group(...)` because the builder otherwise
    // defaults the group owner to the immediate parent (the inner wrap).
    spawn_caption(commands, body, theme, "Enabled", 11.0);
    let enabled_group = spawn_column(commands, body);
    commands
        .entity(enabled_group)
        .insert(ParityKey("selection-radio-enabled-group"));
    let enabled = spawn_row(commands, enabled_group);
    commands
        .entity(enabled)
        .insert(ParityKey("selection-radio-enabled"));
    for (index, label) in ["Option A", "Option B", "Option C"].into_iter().enumerate() {
        let _ = Md3RadioButton::new(index)
            .group(enabled_group)
            .selected(index == 0)
            .label(label)
            .spawn(commands, enabled, theme);
    }
    commands
        .entity(enabled_group)
        .insert(Md3RadioGroupState::new(3).with_selected(0));

    spawn_caption(commands, body, theme, "Disabled", 11.0);
    let disabled_group = spawn_column(commands, body);
    commands
        .entity(disabled_group)
        .insert(ParityKey("selection-radio-disabled-group"));
    let disabled = spawn_row(commands, disabled_group);
    commands
        .entity(disabled)
        .insert(ParityKey("selection-radio-disabled"));
    let _ = Md3RadioButton::new(0)
        .group(disabled_group)
        .selected(true)
        .disabled()
        .label("Disabled selected")
        .spawn(commands, disabled, theme);
    let _ = Md3RadioButton::new(1)
        .group(disabled_group)
        .disabled()
        .label("Disabled")
        .spawn(commands, disabled, theme);
    commands
        .entity(disabled_group)
        .insert(Md3RadioGroupState::new(2).with_selected(0).with_disabled());

    // Radio list tiles share one group: the whole row is the tab stop while the
    // embedded radio leads (platform default) or trails.
    spawn_caption(commands, body, theme, "Radio list tiles", 11.0);
    let tile_group = spawn_column(commands, body);
    commands
        .entity(tile_group)
        .insert(ParityKey("selection-radio-tile-group"));
    let tiles = spawn_column(commands, tile_group);
    commands
        .entity(tiles)
        .insert(ParityKey("selection-radio-tiles"));
    commands
        .entity(tile_group)
        .insert(Md3RadioGroupState::new(4).with_selected(0));
    let _ = Md3RadioListTile::new("Leading radio", 0, tile_group)
        .subtitle("ControlAffinity.leading")
        .selected(true)
        .control_affinity(Md3ListTileControlAffinity::Leading)
        .spawn(commands, tiles, theme);
    let _ = Md3RadioListTile::new("Trailing radio", 1, tile_group)
        .subtitle("ControlAffinity.trailing")
        .control_affinity(Md3ListTileControlAffinity::Trailing)
        .spawn(commands, tiles, theme);
    let _ = Md3RadioListTile::new("Option C", 2, tile_group)
        .subtitle("RadioGroup member")
        .spawn(commands, tiles, theme);
    let _ = Md3RadioListTile::new("Disabled radio", 3, tile_group)
        .subtitle("Row ignores taps")
        .disabled()
        .spawn(commands, tiles, theme);

    // ------------------------------------------------------------------
    // Switches
    // ------------------------------------------------------------------
    let section = spawn_section(commands, grid, "Switches", theme);
    let body = spawn_column(commands, section);
    let row = spawn_row(commands, body);
    commands
        .entity(row)
        .insert(ParityKey("selection-switch-row"));
    // Paint-only lift mirroring Flutter's `_liftedBody(..., extra: 8)` on
    // the switch row (`selection.dart` › `_buildSwitches`): Flutter paints
    // the row 14 dp above its layout box (the switch's 48 dp semantics box
    // centres a 32 dp track, 8 dp past the shared 6 dp body lift), while
    // the crate's section body already sits 5 dp above Flutter's layout
    // box (the section title's -5 dp bottom margin), so an 8 dp relative
    // lift lands the painted row 1 dp from the Flutter rect without
    // changing the section's layout height.
    commands.entity(row).entry::<Node>().and_modify(|mut node| {
        node.position_type = PositionType::Relative;
        node.top = Val::Px(-8.0);
    });
    for (label, switch) in [
        ("Wi-Fi", Md3Switch::new(true)),
        ("Bluetooth", Md3Switch::new(false)),
        ("Icons on", Md3Switch::new(true).with_icons()),
        ("Icons off", Md3Switch::new(false).with_icons()),
        ("Error", Md3Switch::new(true).error()),
        ("Disabled on", Md3Switch::new(true).disabled()),
        ("Disabled off", Md3Switch::new(false).disabled()),
    ] {
        let _ = switch.label(label).spawn(commands, row, theme);
    }

    // Switch list tiles: 72 dp with a subtitle, 56 dp without. Flutter
    // paints this block with the shared `_liftedBody` 6 dp lift (no extra;
    // the extra 8 dp belongs to the switch row above), and the painted
    // gap from the lifted row to the caption is 18 dp: the row's layout
    // bottom plus the caption's 10 dp top padding, repainted at -14 dp
    // (row) and -6 dp (caption block). Against the crate's column (row
    // painted 8 dp up, caption wrapper 16 dp below the 10 dp row gap) a
    // further 16 dp relative lift on the caption wrapper and the tiles
    // column below lands both painted rects 1 dp from Flutter's, with no
    // layout-height change.
    let switch_tiles_caption = commands
        .spawn((
            Node {
                position_type: PositionType::Relative,
                top: Val::Px(-16.0),
                margin: UiRect::top(Val::Px(16.0)),
                ..default()
            },
            ChildOf(body),
        ))
        .id();
    spawn_caption(
        commands,
        switch_tiles_caption,
        theme,
        "Switch list tiles",
        11.0,
    );
    let tiles = spawn_column(commands, body);
    commands
        .entity(tiles)
        .insert(ParityKey("selection-switch-tiles"));
    // Same paint-only lift as the checkbox tiles above (`_liftedBody`): the
    // Flutter container ends ~5 dp below the painted tiles, matched here by
    // a 5 dp bottom margin that leaves every painted row in place. The
    // -16 dp relative lift matches the caption wrapper above (see the
    // switches layout note there).
    commands
        .entity(tiles)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.margin.bottom = Val::Px(5.0);
            node.position_type = PositionType::Relative;
            node.top = Val::Px(-16.0);
        });
    let _ = Md3SwitchListTile::new("Leading switch")
        .subtitle("ControlAffinity.leading")
        .checked(true)
        .control_affinity(Md3ListTileControlAffinity::Leading)
        .spawn(commands, tiles, theme);
    let _ = Md3SwitchListTile::new("Trailing switch")
        .subtitle("ControlAffinity.trailing")
        .checked(false)
        .control_affinity(Md3ListTileControlAffinity::Trailing)
        .spawn(commands, tiles, theme);
    let _ = Md3SwitchListTile::new("Disabled switch on")
        .subtitle("Row ignores taps")
        .checked(true)
        .disabled()
        .spawn(commands, tiles, theme);
    let _ = Md3SwitchListTile::new("Disabled switch off")
        .subtitle("Row ignores taps")
        .checked(false)
        .disabled()
        .spawn(commands, tiles, theme);

    // ------------------------------------------------------------------
    // Chips
    // ------------------------------------------------------------------
    let section = spawn_section(commands, grid, "Chips", theme);
    let body = spawn_column(commands, section);
    let row = spawn_row(commands, body);
    let _ = Md3Chip::new("Assist", Md3ChipKind::Assist)
        .leading_icon("add")
        .spawn(commands, row, theme);
    let _ = Md3Chip::new("Filter", Md3ChipKind::Filter).spawn(commands, row, theme);
    let _ = Md3Chip::new("Filter selected", Md3ChipKind::Filter)
        .selected(true)
        .checkmark()
        .spawn(commands, row, theme);
    let _ = Md3Chip::new("Input", Md3ChipKind::Input)
        .avatar()
        .spawn(commands, row, theme);
    let _ = Md3Chip::new("Input icon", Md3ChipKind::Input)
        .leading_icon("person")
        .spawn(commands, row, theme);
    let removable = Md3Chip::new("Input removable", Md3ChipKind::Input)
        .avatar()
        .trailing_remove()
        .spawn(commands, row, theme);
    // The crate reports the delete affordance through `Md3ChipDeleted`; the
    // host removes the chip from its data set.
    commands
        .entity(removable)
        .observe(|deleted: On<Md3ChipDeleted>, mut commands: Commands| {
            commands.entity(deleted.entity).despawn();
        });
    let _ = Md3Chip::new("Suggestion", Md3ChipKind::Suggestion).spawn(commands, row, theme);
    let _ = Md3Chip::new("Elevated", Md3ChipKind::Assist)
        .elevated()
        .spawn(commands, row, theme);
    let _ = Md3Chip::new("Disabled", Md3ChipKind::Assist)
        .disabled()
        .spawn(commands, row, theme);

    // ------------------------------------------------------------------
    // Sliders
    // ------------------------------------------------------------------
    let section = spawn_section(commands, grid, "Sliders", theme);
    let body = spawn_column(commands, section);

    spawn_caption(commands, body, theme, "Continuous", 11.0);
    let _ = Md3Slider::new()
        .bounds(0.0, 100.0)
        .value(40.0)
        .spawn(commands, body, theme);

    spawn_caption(commands, body, theme, "Discrete", 11.0);
    let _ = Md3Slider::new()
        .bounds(0.0, 100.0)
        .value(40.0)
        .steps(Some(5))
        .spawn(commands, body, theme);

    spawn_caption(commands, body, theme, "Range", 11.0);
    let _ = Md3Slider::range()
        .bounds(0.0, 100.0)
        .value(20.0)
        .range_end(80.0)
        .spawn(commands, body, theme);

    spawn_caption(commands, body, theme, "Range discrete", 11.0);
    let _ = Md3Slider::range()
        .bounds(0.0, 100.0)
        .value(20.0)
        .range_end(80.0)
        .steps(Some(5))
        .value_label()
        .spawn(commands, body, theme);

    spawn_caption(commands, body, theme, "Centered", 11.0);
    let _ = Md3Slider::centered()
        .bounds(-1.0, 1.0)
        .value(0.35)
        .spawn(commands, body, theme);

    spawn_caption(commands, body, theme, "With icon", 11.0);
    let _ = Md3Slider::new()
        .bounds(0.0, 100.0)
        .value(60.0)
        .inset_icon()
        .label("Volume")
        .spawn(commands, body, theme);

    spawn_caption(commands, body, theme, "Value indicator (discrete)", 11.0);
    let _ = Md3Slider::new()
        .bounds(0.0, 100.0)
        .value(64.0)
        .steps(Some(10))
        .value_label()
        .spawn(commands, body, theme);

    spawn_caption(commands, body, theme, "Disabled", 11.0);
    let _ = Md3Slider::new()
        .bounds(0.0, 100.0)
        .value(30.0)
        .disabled()
        .spawn(commands, body, theme);

    spawn_caption(commands, body, theme, "Vertical", 11.0);
    let vertical = spawn_row(commands, body);
    let _ = Md3Slider::new()
        .orientation(Md3SliderOrientation::Vertical)
        .bounds(0.0, 100.0)
        .value(65.0)
        .spawn(commands, vertical, theme);

    spawn_caption(commands, body, theme, "Value indicator (continuous)", 11.0);
    let _ = Md3Slider::new()
        .bounds(0.0, 100.0)
        .value(72.0)
        .value_label()
        .spawn(commands, body, theme);

    // ------------------------------------------------------------------
    // Menus
    // ------------------------------------------------------------------
    let section = spawn_section(commands, grid, "Menus", theme);
    let body = spawn_column(commands, section);

    // Dropdown menus: a text-field trigger with a trailing caret that opens the
    // attached menu and writes the chosen label back
    // (`dropdown_menu.dart:154-230,1536-1544`). The Flutter gallery passes
    // no `label` to `DropdownMenu` (only `initialSelection`,
    // `selection.dart:1201-1232` in the vendored gallery), so the Bevy
    // builder gets an empty floating label and the selected entry as the
    // field value — passing the value as the label rendered a duplicate
    // floating-label row and inflated every field by its 22 dp row.
    let dropdowns_caption = spawn_caption(commands, body, theme, "Dropdown menus", 11.0);
    shrink_wrap_caption(commands, dropdowns_caption);
    let dropdown_row = spawn_row(commands, body);

    let enabled = spawn_column(commands, dropdown_row);
    let enabled_caption = spawn_caption(commands, enabled, theme, "Enabled", 11.0);
    shrink_wrap_caption(commands, enabled_caption);
    let enabled_dropdown = Md3DropdownMenu::new("")
        .items([
            Md3MenuItem::new("circle", "Alpha"),
            Md3MenuItem::new("square", "Beta"),
            Md3MenuItem::new("star", "Gamma"),
        ])
        .selected_index(0)
        .spawn(commands, enabled, theme);
    commands
        .entity(enabled_dropdown)
        .insert(ParityKey("selection-dropdown-enabled"));

    let leading = spawn_column(commands, dropdown_row);
    let leading_caption = spawn_caption(commands, leading, theme, "Leading icon", 11.0);
    shrink_wrap_caption(commands, leading_caption);
    let leading_dropdown = Md3DropdownMenu::new("")
        .items([
            Md3MenuItem::new("person", "Account").leading_icon("person"),
            Md3MenuItem::new("settings", "Preferences").leading_icon("settings"),
            Md3MenuItem::new("logout", "Sign out").leading_icon("logout"),
        ])
        .selected_index(0)
        .spawn(commands, leading, theme);
    commands
        .entity(leading_dropdown)
        .insert(ParityKey("selection-dropdown-leading"));

    let helper = spawn_column(commands, dropdown_row);
    let helper_caption = spawn_caption(commands, helper, theme, "Helper", 11.0);
    shrink_wrap_caption(commands, helper_caption);
    let helper_dropdown = Md3DropdownMenu::new("")
        .items([
            Md3MenuItem::new("check", "Choice A"),
            Md3MenuItem::new("close", "Choice B"),
        ])
        .selected_index(0)
        .helper_text("Helper text")
        .spawn(commands, helper, theme);
    commands
        .entity(helper_dropdown)
        .insert(ParityKey("selection-dropdown-helper"));
    let invalid = spawn_column(commands, dropdown_row);
    let error_caption = spawn_caption(commands, invalid, theme, "Error", 11.0);
    shrink_wrap_caption(commands, error_caption);
    let error_dropdown = Md3DropdownMenu::new("")
        .items([
            Md3MenuItem::new("error", "Invalid A"),
            Md3MenuItem::new("warning", "Invalid B"),
        ])
        .selected_index(0)
        .error_text("Error text")
        .spawn(commands, invalid, theme);
    commands
        .entity(error_dropdown)
        .insert(ParityKey("selection-dropdown-error"));

    let disabled = spawn_column(commands, dropdown_row);
    let disabled_caption = spawn_caption(commands, disabled, theme, "Disabled", 11.0);
    shrink_wrap_caption(commands, disabled_caption);
    let disabled_dropdown = Md3DropdownMenu::new("")
        .items([
            Md3MenuItem::new("block", "Unavailable"),
            Md3MenuItem::new("lock", "Blocked"),
        ])
        .selected_index(0)
        .disabled()
        .spawn(commands, disabled, theme);
    commands
        .entity(disabled_dropdown)
        .insert(ParityKey("selection-dropdown-disabled"));

    let row = spawn_row(commands, body);

    // The caption row is the open/close toggle and the panel follows below
    // it, mirroring Flutter's `_SelectionMenu` (`selection-menu-toggle-<name>`
    // on the caption `InkWell`, `selection-menu-panel-<name>` on the panel).
    // Flutter pins the panel to a fixed 280 dp `SizedBox`
    // (`selection.dart:2515-2517`), matching the 280 dp dropdown field width
    // above it, while an inline (parent-anchored) `Md3Menu` panel sizes to
    // its column — so each preview panel is pinned to 280 dp below.
    let standard = spawn_column(commands, row);
    let _standard_toggle = spawn_menu_toggle(
        commands,
        standard,
        theme,
        "Dropdown menu",
        "selection-menu-toggle-Dropdown menu",
    );
    let standard_menu = Md3Menu::new()
        .opened()
        .items([
            Md3MenuItem::new("new", "New window").selected(),
            Md3MenuItem::new("open", "Open"),
            Md3MenuItem::new("save", "Save"),
            Md3MenuItem::new("delete", "Delete").disabled(),
        ])
        .spawn(commands, standard, theme);
    commands
        .entity(standard_menu)
        .insert(ParityKey("selection-menu-panel-Dropdown menu"));
    pin_menu_preview_width(commands, standard_menu);
    // Flutter's preview divider is a plain 1 dp `Divider` between the rows
    // (`selection.dart:2542-2550`), not the widget's 16 dp popup-divider box
    // (`divider_after`, F35) meant for real popup menus: the spanned box
    // inflated this panel by 15 dp and pushed every preview below it down
    // by the same amount. The gallery therefore inserts its own 1 dp
    // hairline after the "Save" row (index 3, before "Delete") instead of
    // using `.divider_after()`.
    let scheme = theme.color_scheme();
    let divider = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(1.0),
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(scheme.outline_variant),
            ThemeBackgroundColor::new(SemanticToken::OutlineVariant),
            Pickable::IGNORE,
        ))
        .id();
    commands
        .entity(standard_menu)
        .insert_children(3, &[divider]);

    let vibrant = spawn_column(commands, row);
    let _vibrant_toggle = spawn_menu_toggle(
        commands,
        vibrant,
        theme,
        "Vibrant menu",
        "selection-menu-toggle-Vibrant menu",
    );
    let vibrant_menu = Md3Menu::new()
        .opened()
        .style(Md3MenuStyle::Vibrant)
        .items([
            Md3MenuItem::new("cut", "Cut"),
            Md3MenuItem::new("copy", "Copy"),
            Md3MenuItem::new("paste", "Paste"),
        ])
        .spawn(commands, vibrant, theme);
    commands
        .entity(vibrant_menu)
        .insert(ParityKey("selection-menu-panel-Vibrant menu"));
    pin_menu_preview_width(commands, vibrant_menu);

    let expressive = spawn_column(commands, row);
    let _expressive_toggle = spawn_menu_toggle(
        commands,
        expressive,
        theme,
        "Expressive menu",
        "selection-menu-toggle-Expressive menu",
    );
    let expressive_menu = Md3Menu::new()
        .opened()
        .density(Md3MenuDensity::VerticalExpressive)
        .items([
            Md3MenuItem::new("home", "Home"),
            Md3MenuItem::new("profile", "Profile"),
            Md3MenuItem::new("settings", "Settings"),
        ])
        .spawn(commands, expressive, theme);
    commands
        .entity(expressive_menu)
        .insert(ParityKey("selection-menu-panel-Expressive menu"));
    pin_menu_preview_width(commands, expressive_menu);

    // PopupMenuButton composite (WP-9 gallery acceptance): the icon button
    // toggles a popup-kind menu; one entry carries a submenu.
    let popup = spawn_column(commands, row);
    let _popup_toggle = spawn_menu_toggle(
        commands,
        popup,
        theme,
        "Popup menu",
        "selection-menu-toggle-Popup menu",
    );
    let (_popup_button, popup_menu) = Md3PopupMenuButton::new()
        .tooltip("Popup menu")
        .items([
            Md3MenuItem::new("share", "Share").submenu_items([
                Md3MenuItem::new("link", "Copy link"),
                Md3MenuItem::new("code", "Copy code"),
            ]),
            Md3MenuItem::new("delete", "Delete"),
        ])
        .spawn(commands, popup, theme);
    commands
        .entity(popup_menu)
        .insert(ParityKey("selection-menu-panel-Popup menu"));

    // ------------------------------------------------------------------
    // Date pickers
    // ------------------------------------------------------------------
    let section = spawn_section(commands, grid, "Date pickers", theme);
    let body = spawn_column(commands, section);

    spawn_caption(commands, body, theme, "Docked", 11.0);
    let docked_card = spawn_keyed_picker_card(commands, body, "selection-date-docked");
    let _docked_picker = Md3DatePicker::new(Md3DatePickerState::new_single(
        Md3DatePickerMode::Docked,
        Md3Date::new(2026, 6, 15),
    ))
    .spawn(commands, docked_card, theme);

    spawn_caption(commands, body, theme, "Modal", 11.0);
    let modal_card = spawn_keyed_picker_card(commands, body, "selection-date-modal");
    // WP-22-7: the modal presentation composes its dialog absolutely
    // inside the card, so the card keeps the legacy surface height
    // (440 dp settled calendar, `DATE_PICKER_CALENDAR_HEIGHT_DP`) as
    // its stage instead of collapsing to the caption.
    commands.entity(modal_card).insert(Node {
        width: Val::Percent(100.0),
        height: Val::Px(440.0),
        flex_direction: FlexDirection::Column,
        ..default()
    });
    let _modal_picker = Md3DatePicker::new(Md3DatePickerState::new_single(
        Md3DatePickerMode::Modal,
        Md3Date::new(2026, 6, 15),
    ))
    .spawn(commands, modal_card, theme);

    spawn_caption(commands, body, theme, "Range", 11.0);
    let range_card = spawn_keyed_picker_card(commands, body, "selection-date-range");
    // Same stage treatment for the range dialog (legacy 720x560
    // fallback surface without a viewport snapshot).
    commands.entity(range_card).insert(Node {
        width: Val::Percent(100.0),
        height: Val::Px(560.0),
        flex_direction: FlexDirection::Column,
        ..default()
    });
    let _range_picker = Md3DatePicker::new(Md3DatePickerState::new_range(
        Md3DatePickerMode::Modal,
        Md3Date::new(2026, 6, 10),
        Some(Md3Date::new(2026, 6, 18)),
    ))
    .spawn(commands, range_card, theme);

    // ------------------------------------------------------------------
    // Time pickers
    // ------------------------------------------------------------------
    let section = spawn_section(commands, grid, "Time pickers", theme);
    let body = spawn_column(commands, section);
    let row = spawn_row(commands, body);

    let dial = spawn_column(commands, row);
    spawn_caption(commands, dial, theme, "Dial", 11.0);
    let dial_card = spawn_keyed_picker_card(commands, dial, "selection-time-dial");
    let dial_picker = Md3TimePicker::new(10, 30, false)
        .mode(Md3TimePickerMode::Dial)
        .spawn(commands, dial_card, theme);
    attach_time_picker_dialog_opener(commands, dial_picker);
    // Tapping the dial preview opens the landscape time-picker dialog,
    // mirroring the Flutter gallery card (`selection.dart:2020-2040,2098`).
    commands
        .entity(dial_picker)
        .observe(open_time_picker_dialog_on_click);

    let dial24 = spawn_column(commands, row);
    spawn_caption(commands, dial24, theme, "24-hour dial", 11.0);
    let dial24_card = spawn_keyed_picker_card(commands, dial24, "selection-time-dial-24h");
    let dial24_picker = Md3TimePicker::new(14, 45, true)
        .mode(Md3TimePickerMode::Dial)
        .spawn(commands, dial24_card, theme);
    attach_time_picker_dialog_opener(commands, dial24_picker);
    commands
        .entity(dial24_picker)
        .observe(open_time_picker_dialog_on_click);

    let input = spawn_column(commands, row);
    spawn_caption(commands, input, theme, "Input", 11.0);
    let input_card = spawn_keyed_picker_card(commands, input, "selection-time-input");
    let _input_picker = Md3TimePicker::new(9, 15, false)
        .mode(Md3TimePickerMode::Input)
        .spawn(commands, input_card, theme);

    let disabled = spawn_column(commands, row);
    spawn_caption(commands, disabled, theme, "Disabled", 11.0);
    let disabled_card = spawn_keyed_picker_card(commands, disabled, "selection-time-disabled");
    let _disabled_picker = Md3TimePicker::new(7, 0, true)
        .mode(Md3TimePickerMode::Input)
        .disabled()
        .spawn(commands, disabled_card, theme);

    // ------------------------------------------------------------------
    // Segmented buttons
    // ------------------------------------------------------------------
    let section = spawn_section(commands, grid, "Segmented buttons", theme);
    let body = spawn_column(commands, section);

    spawn_caption(commands, body, theme, "Single select", 11.0);
    let _ = Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
        .segment_with_icon(Md3IconId::Favorite, "Favourite")
        .segment_with_icon(Md3IconId::Share, "Share")
        .segment("More")
        .selected([0])
        .spawn(commands, body, theme);

    spawn_caption(commands, body, theme, "Multi select", 11.0);
    let _ = Md3SegmentedButton::new(Md3SegmentedButtonState::Multi)
        .segment("Bold")
        .segment("Italic")
        .segment("Underline")
        .selected([0, 2])
        .spawn(commands, body, theme);
}

/// Spawns a menu-preview toggle: a shrink-wrapped wrapper with the parity key.
///
/// The caption text sits inside the wrapper, mirroring Flutter's keyed
/// `InkWell` around the caption `Text` (`selection.dart:2468-2496`). The
/// wrapper shrink-wraps to the text width (the `InkWell` rect), so the keyed
/// node's rect matches Flutter's while the caption stays a plain unkeyed
/// `Text` leaf beneath it.
///
/// The wrapper still reports the generic `node` kind: naming it `InkWell` is
/// an emitter-side promotion (the Cupertino sized-box precedent in the
/// driver's `sole_picker_child_kind`), deliberately not forced from the
/// gallery layer.
fn spawn_menu_toggle(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    label: &str,
    key: &'static str,
) -> Entity {
    let wrapper = commands
        .spawn((
            Node {
                align_self: AlignSelf::FlexStart,
                ..default()
            },
            ParityKey(key),
            ChildOf(parent),
        ))
        .id();
    let _ = spawn_caption(commands, wrapper, theme, label, 11.0);
    wrapper
}

/// Shrink-wraps a menu-toggle caption to its text width.
///
/// Flutter keys the caption `InkWell`, whose rect is the text width
/// (`selection.dart:2468-2496`), while the gallery column would otherwise
/// stretch the `Text` node to the full section width.
fn shrink_wrap_caption(commands: &mut Commands, caption: Entity) {
    commands.entity(caption).insert(Node {
        align_self: AlignSelf::FlexStart,
        ..default()
    });
}

/// Pins an inline menu preview panel to Flutter's fixed 280 dp width.
///
/// Flutter wraps the panel in `SizedBox(width: 280)`
/// (`selection.dart:2515-2517`): the 8 dp panel padding then leaves the
/// 264 dp rows Flutter builds (`selection.dart:2513,2567`), and the panel
/// matches the 280 dp dropdown fields above it. An inline `Md3Menu` panel
/// otherwise stretches to its full-width column.
///
/// The menu display sync only rewrites `height` while animating and
/// `min_width` for popup-anchored panels, so the pinned width survives for
/// these parent-anchored previews.
fn pin_menu_preview_width(commands: &mut Commands, panel: Entity) {
    commands
        .entity(panel)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Px(280.0);
            node.align_self = AlignSelf::FlexStart;
        });
}

/// Spawns the full-width keyed card wrapper around a picker preview.
///
/// Mirrors Flutter's `_SelectionDatePickerCard`/`_SelectionTimePickerCard`
/// (`Align(centerLeft)` around the fixed-width picker in
/// `selection.dart:1687-1699,2089-2102`): the `ValueKey` sits on the card,
/// which spans the section width, and the picker keeps its intrinsic width,
/// left-aligned inside it.
fn spawn_keyed_picker_card(commands: &mut Commands, parent: Entity, key: &'static str) -> Entity {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            ParityKey(key),
            ChildOf(parent),
        ))
        .id()
}

/// Returns `true` when the subtree below `target` carries a `Cancel`/`OK`
/// action label (the inline picker's own action row must not open a dialog).
fn subtree_has_picker_action(
    target: Entity,
    texts: &Query<&Text>,
    children: &Query<&Children>,
) -> bool {
    let mut stack = vec![target];
    let mut visited = 0_usize;
    while let Some(entity) = stack.pop() {
        visited += 1;
        if visited > 64 {
            break;
        }
        if let Ok(text) = texts.get(entity) {
            let label = text.0.trim();
            if label == "Cancel" || label == "OK" {
                return true;
            }
        }
        if let Ok(children) = children.get(entity) {
            for child in children.iter() {
                stack.push(child);
            }
        }
    }
    false
}

/// Opens the landscape time-picker dialog for a tapped dial preview.
///
/// The Flutter gallery card wraps the preview in an `InkWell` whose tap
/// calls `showTimePicker` (`selection.dart:2020-2040,2098-2099`). The Bevy
/// gallery wires the same tap (any click on the card except its own
/// `Cancel`/`OK` actions) to a modal landscape [`Md3TimePicker`] at the
/// gallery root (WP-22-7: `.modal(true)` composes the hosting dialog, 572 dp
/// wide with the 16/24 dp inset, `time_picker.dart:2666-2673`, inside the
/// picker's own spawn).
///
/// `Cancel` restores and dismisses, `OK` commits the dialog time back into
/// the preview and dismisses, both through the picker's own modal handlers.
fn open_time_picker_dialog(
    picker_entity: Entity,
    target: Entity,
    roots: Query<Entity, With<GalleryRoot>>,
    dialogs: Query<(Entity, &Md3DialogState)>,
    parents: Query<&ChildOf>,
    pickers: Query<&Md3TimePickerState>,
    texts: Query<&Text>,
    children: Query<&Children>,
    theme: Res<Md3Theme>,
    mut commands: Commands,
) {
    let Ok(state) = pickers.get(picker_entity) else {
        return;
    };
    if state.disabled || state.mode != Md3TimePickerMode::Dial {
        return;
    }
    if target != picker_entity && subtree_has_picker_action(target, &texts, &children) {
        return;
    }
    let Some(root) = roots.iter().next() else {
        return;
    };
    // Only a dialog opened at the gallery root counts as already presented:
    // inline dialog previews elsewhere in the gallery spawn with
    // `Md3DialogState.open == true` by design and must not block this.
    let already_open = dialogs.iter().any(|(dialog_entity, dialog)| {
        dialog.open
            && parents
                .get(dialog_entity)
                .is_ok_and(|parent| parent.parent() == root)
    });
    if already_open {
        return;
    }
    let (hour, minute, use_24h) = (state.hour, state.minute, state.use_24h);
    // WP-22-7: `.modal(true)` composes the hosting dialog itself
    // (572 dp wide: the 24 dp content padding around the 524 dp
    // landscape content, `time_picker.dart:2409,2666-2673,3791`) and
    // the picker's OK/Cancel handlers dismiss it — only the
    // copy-back into the inline preview stays gallery wiring.
    let dialog_picker = Md3TimePicker::new(hour, minute, use_24h)
        .mode(Md3TimePickerMode::Dial)
        .landscape_dial()
        .modal(true)
        .spawn(&mut commands, root, &theme);
    commands.entity(dialog_picker).observe(
        move |picked: On<Md3TimePicked>, mut inline_pickers: Query<&mut Md3TimePickerState>| {
            if let Ok(mut inline) = inline_pickers.get_mut(picker_entity) {
                inline.hour = picked.hour;
                inline.minute = picked.minute;
            }
        },
    );
}

/// Global `Activate` handler for the dial time-picker previews.
///
/// A tap on any button inside a dial preview card (headline fields, dial
/// digits, period badge) opens the landscape dialog, mirroring the Flutter
/// gallery card's `InkWell`.
fn open_time_picker_dialog_global(
    activate: On<Activate>,
    roots: Query<Entity, With<GalleryRoot>>,
    dialogs: Query<(Entity, &Md3DialogState)>,
    parents: Query<&ChildOf>,
    keys: Query<&ParityKey>,
    pickers: Query<&Md3TimePickerState>,
    texts: Query<&Text>,
    children: Query<&Children>,
    theme: Res<Md3Theme>,
    commands: Commands,
) {
    let mut picker_entity = None;
    let mut current = activate.entity;
    for _ in 0..16 {
        if let Ok(key) = keys.get(current)
            && (key.0 == "selection-time-dial" || key.0 == "selection-time-dial-24h")
        {
            // The key sits on the full-width card wrapper; the picker state
            // lives on the picker root the wrapper contains.
            if let Ok(card_children) = children.get(current) {
                picker_entity = card_children
                    .iter()
                    .find(|child| pickers.get(*child).is_ok());
            }
            break;
        }
        let Ok(parent) = parents.get(current) else {
            break;
        };
        current = parent.parent();
    }
    let Some(picker_entity) = picker_entity else {
        return;
    };
    open_time_picker_dialog(
        picker_entity,
        activate.entity,
        roots,
        dialogs,
        parents,
        pickers,
        texts,
        children,
        theme,
        commands,
    );
}

/// Spawns the transparent tap overlay behind a dial preview card's content.
///
/// The overlay is the `InkWell` equivalent: as the first child it sits under
/// every real button, so headline/digit/action taps keep their own behaviour,
/// while taps on the card's empty areas (padding, gaps, dial background) land
/// on the overlay and open the landscape dialog.
///
/// Button descendants stop `PointerClick` propagation
/// (`bevy_ui_widgets::Button`), so neither the root observer nor a root
/// `Activate` observer (targeted, non-bubbling) can see those taps; the
/// overlay's own `Activate` is the reliable path.
fn attach_time_picker_dialog_opener(commands: &mut Commands, card: Entity) {
    let overlay = commands
        .spawn((
            UiWidgetButton,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                ..default()
            },
            BackgroundColor(Color::NONE),
        ))
        .id();
    commands.entity(card).insert_children(0, &[overlay]);
    commands
        .entity(overlay)
        .observe(open_time_picker_dialog_on_overlay_activate);
}

/// Activate entry point for the tap overlay: the picker is its parent card.
fn open_time_picker_dialog_on_overlay_activate(
    activate: On<Activate>,
    roots: Query<Entity, With<GalleryRoot>>,
    dialogs: Query<(Entity, &Md3DialogState)>,
    parents: Query<&ChildOf>,
    pickers: Query<&Md3TimePickerState>,
    texts: Query<&Text>,
    children: Query<&Children>,
    theme: Res<Md3Theme>,
    commands: Commands,
) {
    let Ok(parent) = parents.get(activate.entity) else {
        return;
    };
    open_time_picker_dialog(
        parent.parent(),
        activate.entity,
        roots,
        dialogs,
        parents,
        pickers,
        texts,
        children,
        theme,
        commands,
    );
}

/// PointerClick entry point: taps on non-button card areas (dial surface,
/// headline separators) bubble here.
fn open_time_picker_dialog_on_click(
    click: On<PointerClick>,
    roots: Query<Entity, With<GalleryRoot>>,
    dialogs: Query<(Entity, &Md3DialogState)>,
    parents: Query<&ChildOf>,
    pickers: Query<&Md3TimePickerState>,
    texts: Query<&Text>,
    children: Query<&Children>,
    theme: Res<Md3Theme>,
    commands: Commands,
) {
    open_time_picker_dialog(
        click.entity,
        click.original_event_target(),
        roots,
        dialogs,
        parents,
        pickers,
        texts,
        children,
        theme,
        commands,
    );
}

/// Convenience used by the overview group only: `Md3RadioGroupState` has no
/// chained selection constructor, so this keeps the call site readable.
trait SelectedRadioGroup {
    /// Sets the selected index of a fresh group.
    fn with_selected(self, index: usize) -> Self;
}

impl SelectedRadioGroup for Md3RadioGroupState {
    fn with_selected(mut self, index: usize) -> Self {
        let _ = self.select(index);
        self
    }
}
