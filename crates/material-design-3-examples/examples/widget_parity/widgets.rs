//! The widget of each case, spawned exactly as a kit user would write it
//! with builder defaults. Sizes and colours are never adjusted towards
//! the Flutter picture: differences are what this test has to find.

use bevy::asset::Handle;
use bevy::color::Color;
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontSource, LetterSpacing, LineHeight, TextFont};
use bevy::ui::{BorderColor, BorderRadius, BoxShadow, ShadowStyle, UiRect, Val};

use bevy_ui_material::{
    Md3Card, Md3Chip, Md3ChipKind, Md3CommonButton, Md3ExtendedFab, Md3Fab, Md3IconId,
    Md3SegmentedButton, Md3TextField, Md3Theme, TypeScaleToken,
    components::actions::{Md3FabSize, Md3SegmentedButtonState},
    components::navigation::Md3Tabs,
    components::navigation::destinations::Md3TabSpec,
    components::text_inputs::Md3TextFieldVariant,
    md_elevated_button, md_filled_button, md_icon_button, md_outlined_button, md_text_button,
    md_tonal_button,
};

/// Spawns the case widget as a child of the case root.
///
/// Returns `false` for an unknown id.
#[allow(
    clippy::too_many_lines,
    reason = "one match arm per parity case; each arm is a few lines of builder calls"
)]
pub(crate) fn spawn_widget(
    commands: &mut Commands<'_, '_>,
    root: Entity,
    case_id: &str,
    theme: &Md3Theme,
    font: &Handle<Font>,
) -> bool {
    match case_id {
        "control_box" => {
            // Flutter: Container(width: 80, height: 40, decoration:
            // BoxDecoration(color: 0xFF6750A4, borderRadius: circular(12),
            // border: Border.all(color: 0xFF1D1B20, width: 2))).
            commands.entity(root).with_children(|parent| {
                parent.spawn((
                    Node {
                        width: Val::Px(80.0),
                        height: Val::Px(40.0),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(12.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba_u8(0x67, 0x50, 0xA4, 0xFF)),
                    BorderColor::all(Color::srgba_u8(0x1D, 0x1B, 0x20, 0xFF)),
                ));
            });
        }
        "control_text" => {
            // Flutter: Text('Hamburgefonstiv 123',
            // style: Theme.of(context).textTheme.bodyLarge). The kit
            // spelling is a plain Text node in the theme's bodyLarge
            // metrics and its on-surface colour.
            let style = theme.resolved_text_style(TypeScaleToken::BodyLarge);
            let scheme = theme.color_scheme();
            commands.entity(root).with_children(|parent| {
                parent.spawn((
                    Text::new("Hamburgefonstiv 123"),
                    TextFont {
                        font: FontSource::Handle(font.clone()),
                        font_size: FontSize::Px(style.size_sp),
                        weight: style.font_weight(),
                        ..default()
                    },
                    LineHeight::Px(style.line_height_sp),
                    LetterSpacing::Px(style.tracking_sp),
                    TextColor(scheme.on_surface),
                    Node::default(),
                ));
            });
        }
        "control_shadow" => {
            // Flutter: Container(width: 80, height: 40, decoration:
            // BoxDecoration(color: white, boxShadow: [BoxShadow(
            // color: 0x33000000, offset: Offset(0, 4), blurRadius: 8)])).
            //
            // Bevy's blur radius is the standard deviation of the blur.
            // Flutter derives that value from its radius
            // (`Shadow.convertRadiusToSigma`). Bevy also blends in linear
            // space, where black needs more alpha for the same tone.
            commands.entity(root).with_children(|parent| {
                parent.spawn((
                    Node {
                        width: Val::Px(80.0),
                        height: Val::Px(40.0),
                        ..default()
                    },
                    BackgroundColor(Color::WHITE),
                    BoxShadow(vec![ShadowStyle {
                        color: Color::BLACK.with_alpha(1.0 - 0.8_f32.powf(2.2)),
                        x_offset: Val::Px(0.0),
                        y_offset: Val::Px(4.0),
                        spread_radius: Val::ZERO,
                        blur_radius: Val::Px(8.0_f32.mul_add(0.577_35, 0.5)),
                    }]),
                ));
            });
        }
        // Flutter: FilledButton(onPressed: () {}, child: Text('Save'))
        // and the same button for the focus case.
        "button_filled" | "button_filled_focus" => {
            let _ = md_filled_button(commands, root, theme, "Save");
        }
        // Flutter: ElevatedButton(onPressed: () {}, child: Text('Save')).
        "button_elevated" => {
            let _ = md_elevated_button(commands, root, theme, "Save");
        }
        // Flutter: Card(elevation: 6|12, child: SizedBox(80x40)). The
        // elevation is the variable under test on both sides.
        "card_elevation_6" => spawn_elevation_card(commands, root, theme, 6.0),
        "card_elevation_12" => spawn_elevation_card(commands, root, theme, 12.0),
        // Flutter: FilledButton.tonal, OutlinedButton and TextButton with
        // (onPressed: () {}, child: Text('Save')).
        "button_tonal" => {
            let _ = md_tonal_button(commands, root, theme, "Save");
        }
        "button_outlined" => {
            let _ = md_outlined_button(commands, root, theme, "Save");
        }
        "button_text" => {
            let _ = md_text_button(commands, root, theme, "Save");
        }
        // Flutter: DefaultTabController(length: 3, child: TabBar(
        // tabs: [Tab(text: 'One'), Tab(text: 'Two'), Tab(text: 'Three')])).
        // A fresh strip starts on the first tab, like the controller.
        "tabs_primary" => {
            commands.entity(root).with_children(|parent| {
                Md3Tabs::new(["One", "Two", "Three"]).spawn(parent, theme);
            });
        }
        // Flutter: TextField with InputDecoration(labelText: 'Name',
        // filled: true) for the filled field and border:
        // OutlineInputBorder() for the outlined field. Both cases replay
        // rest, hover, a click focus (100 ms label animation, then
        // settled) and typing "Ada".
        "textfield_filled" => {
            commands.entity(root).with_children(|parent| {
                Md3TextField::new("Name")
                    .variant(Md3TextFieldVariant::Filled)
                    .spawn(parent, theme);
            });
        }
        "textfield_outlined" => {
            commands.entity(root).with_children(|parent| {
                Md3TextField::new("Name")
                    .variant(Md3TextFieldVariant::Outlined)
                    .spawn(parent, theme);
            });
        }
        // Flutter: a TextField whose controller starts with 'ada@' and
        // whose decoration carries errorText 'Enter a valid email'.
        "textfield_filled_error" => {
            commands.entity(root).with_children(|parent| {
                Md3TextField::new("Email")
                    .variant(Md3TextFieldVariant::Filled)
                    .value("ada@")
                    .error_text("Enter a valid email")
                    .spawn(parent, theme);
            });
        }
        "textfield_outlined_error" => {
            commands.entity(root).with_children(|parent| {
                Md3TextField::new("Email")
                    .variant(Md3TextFieldVariant::Outlined)
                    .value("ada@")
                    .error_text("Enter a valid email")
                    .spawn(parent, theme);
            });
        }
        // Flutter: a disabled TextField (enabled: false) whose controller
        // starts with 'ada@example.com'.
        "textfield_filled_disabled" => {
            commands.entity(root).with_children(|parent| {
                Md3TextField::new("Email")
                    .variant(Md3TextFieldVariant::Filled)
                    .value("ada@example.com")
                    .disabled(true)
                    .spawn(parent, theme);
            });
        }
        "textfield_outlined_disabled" => {
            commands.entity(root).with_children(|parent| {
                Md3TextField::new("Email")
                    .variant(Md3TextFieldVariant::Outlined)
                    .value("ada@example.com")
                    .disabled(true)
                    .spawn(parent, theme);
            });
        }
        // Flutter: FilledButton(onPressed: null, child: Text('Save')).
        "button_filled_disabled" => {
            let _ = Md3CommonButton::new("Save")
                .disabled(true)
                .spawn(commands, root, theme);
        }
        // Flutter: FilledButton.icon(onPressed: () {}, icon:
        // Icon(Icons.add), label: Text('Save')).
        "button_filled_icon" => {
            let _ = Md3CommonButton::new("Save")
                .icon(Md3IconId::Add)
                .spawn(commands, root, theme);
        }
        // Flutter: IconButton(onPressed: () {}, icon:
        // Icon(Icons.favorite)).
        "icon_button" => {
            let _ = md_icon_button(commands, root, theme, Md3IconId::Favorite);
        }
        // Flutter: DefaultTabController(length: 5, child: TabBar(
        // isScrollable: true, tabs: [Overview, Components, Typography,
        // Accessibility, Motion])).
        // Flutter: DefaultTabController(length: 3, child: TabBar(
        // tabs: [Tab(icon: Icon(Icons.add)),
        // Tab(icon: Icon(Icons.star_border)),
        // Tab(icon: Icon(Icons.favorite_border))])).
        "tabs_primary_icon" => {
            commands.entity(root).with_children(|parent| {
                Md3Tabs::from_specs([
                    Md3TabSpec::icon(Md3IconId::Add),
                    Md3TabSpec::icon(Md3IconId::Star),
                    Md3TabSpec::icon(Md3IconId::Favorite),
                ])
                .spawn(parent, theme);
            });
        }
        "tabs_scrollable" => {
            commands.entity(root).with_children(|parent| {
                Md3Tabs::new([
                    "Overview",
                    "Components",
                    "Typography",
                    "Accessibility",
                    "Motion",
                ])
                .scrollable(true)
                .spawn(parent, theme);
            });
        }
        // Flutter: ActionChip(label: Text('Calendar'), onPressed: () {}),
        // disabled with onPressed: null.
        "chip_assist" => {
            let _ = Md3Chip::new("Calendar", Md3ChipKind::Assist).spawn(commands, root, theme);
        }
        "chip_assist_disabled" => {
            let _ = Md3Chip::new("Calendar", Md3ChipKind::Assist)
                .disabled()
                .spawn(commands, root, theme);
        }
        // Flutter: FilterChip(label: Text('Extras'), selected: <host state>,
        // onSelected: <setState>); the host state starts unselected and the
        // tap flips it, which runs the 195 ms select animation. The disabled
        // case is selected: true with onSelected: null.
        "chip_filter" => {
            let _ = Md3Chip::new("Extras", Md3ChipKind::Filter).spawn(commands, root, theme);
        }
        "chip_filter_disabled" => {
            let _ = Md3Chip::new("Extras", Md3ChipKind::Filter)
                .selected(true)
                .disabled()
                .spawn(commands, root, theme);
        }
        // Flutter: InputChip(label: Text('Ada'), selected: <host state>,
        // onSelected: <setState>), starting unselected.
        "chip_input" => {
            let _ = Md3Chip::new("Ada", Md3ChipKind::Input).spawn(commands, root, theme);
        }
        // Flutter: ChoiceChip(label: Text('Sharks'), selected: <host state>,
        // onSelected: <setState>), starting selected.
        "chip_choice" => {
            let _ = Md3Chip::new("Sharks", Md3ChipKind::Choice)
                .selected(true)
                .spawn(commands, root, theme);
        }
        // Flutter: FloatingActionButton(onPressed: () {}, child:
        // Icon(Icons.add)) in its standard, small and large sizes, the
        // extended form with an add icon and a 'Create' label, and the
        // disabled form with onPressed: null.
        "fab" => {
            let _ = Md3Fab::new(Md3IconId::Add).spawn(commands, root, theme);
        }
        "fab_small" => {
            let _ = Md3Fab::new(Md3IconId::Add)
                .size(Md3FabSize::Small)
                .spawn(commands, root, theme);
        }
        "fab_large" => {
            let _ = Md3Fab::new(Md3IconId::Add)
                .size(Md3FabSize::Large)
                .spawn(commands, root, theme);
        }
        "fab_extended" => {
            let _ = Md3ExtendedFab::new(Md3IconId::Add, "Create").spawn(commands, root, theme);
        }
        "fab_disabled" => {
            let _ = Md3Fab::new(Md3IconId::Add)
                .disabled(true)
                .spawn(commands, root, theme);
        }
        // Flutter: SegmentedButton<String> with Day/Week/Month segments and
        // {'day'} selected; the host state flips on tap. The disabled case
        // passes onSelectionChanged: null with the same selection.
        "segmented_button" => {
            let _ = Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
                .segment("Day")
                .segment_selected(true)
                .segment("Week")
                .segment("Month")
                .spawn(commands, root, theme);
        }
        "segmented_button_disabled" => {
            let _ = Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
                .segment("Day")
                .segment_selected(true)
                .segment("Week")
                .segment("Month")
                .disabled(true)
                .spawn(commands, root, theme);
        }
        _ => return false,
    }
    true
}

/// Spawns a `Card(elevation: elevation_dp, child: SizedBox(80x40))`
/// with the elevation as the only non-default parameter.
fn spawn_elevation_card(
    commands: &mut Commands<'_, '_>,
    root: Entity,
    theme: &Md3Theme,
    elevation_dp: f32,
) {
    commands.entity(root).with_children(|parent| {
        let _ = Md3Card::<()>::new()
            .elevation_dp(elevation_dp)
            .spawn_with_content(parent, theme, |content, _card| {
                content.spawn(Node {
                    width: Val::Px(80.0),
                    height: Val::Px(40.0),
                    ..default()
                });
            });
    });
}
