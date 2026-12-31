//! The widget of each case, spawned exactly as a kit user would write it
//! with builder defaults. Sizes and colours are never adjusted towards
//! the Flutter picture: differences are what this test has to find.

use bevy::asset::Handle;
use bevy::color::Color;
use bevy::ecs::observer::On;
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontSource, LetterSpacing, LineHeight, TextFont};
use bevy::ui::{
    AlignItems, BorderColor, BorderRadius, BoxShadow, JustifyContent, PositionType, ShadowStyle,
    UiRect, Val,
};

use bevy_ui_material::{
    Md3AppBar, Md3Badge, Md3Banner, Md3BottomAppBar, Md3BottomSheet, Md3ButtonIcon, Md3Card,
    Md3Checkbox, Md3Chip, Md3ChipKind, Md3CommonButton, Md3DataTable, Md3DatePickerEntryMode,
    Md3Dialog, Md3DialogAction, Md3DropdownMenu, Md3ExpansionPanelList, Md3ExpansionTile,
    Md3ExtendedFab, Md3Fab, Md3IconId, Md3ListItem, Md3NavigationBar, Md3NavigationRail,
    Md3PopupMenuButton, Md3ProgressIndicator, Md3RadioButton, Md3Scaffold, Md3ScaffoldMessenger,
    Md3ScaffoldNoFabSlot, Md3SegmentedButton, Md3Slider, Md3Snackbar, Md3Stepper, Md3Switch,
    Md3TextField, Md3Theme, Md3TimePicker, Md3Tooltip, SemanticToken, ThemeTextColor,
    TypeScaleToken,
    components::actions::{Md3FabSize, Md3SegmentedButtonState},
    components::containment::{Md3DataRow, Md3ExpansionPanel, Md3Step, Md3StepperAxis},
    components::navigation::destinations::Md3TabSpec,
    components::navigation::{
        Md3AppBarVariant, Md3NavigationDestination, Md3NavigationDrawer,
        Md3NavigationDrawerVariant, Md3NavigationState, Md3TabBarView, Md3Tabs,
    },
    components::selection::{Md3MenuItem, Md3RadioGroupState},
    components::text_inputs::{Md3Search, Md3TextFieldVariant},
    core::events::{Activate, Md3Date},
    material_symbol_glyph, md_elevated_button, md_filled_button, md_icon_button,
    md_outlined_button, md_text_button, md_tonal_button, show_date_picker, show_dialog,
    show_modal_bottom_sheet_with_content, show_time_picker,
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
        // Flutter: TextField(maxLength: 12, decoration: InputDecoration(
        // labelText: 'Name', helperText: 'Your full name', filled: true)).
        "textfield_helper_counter" => {
            commands.entity(root).with_children(|parent| {
                Md3TextField::new("Name")
                    .variant(Md3TextFieldVariant::Filled)
                    .supporting_text("Your full name")
                    .max_chars(12)
                    .spawn(parent, theme);
            });
        }
        // Flutter: an outlined TextField with prefixIcon Icons.search and
        // suffixIcon Icons.close.
        "textfield_affix_icons" => {
            commands.entity(root).with_children(|parent| {
                Md3TextField::new("Name")
                    .variant(Md3TextFieldVariant::Outlined)
                    .prefix_icon(Md3IconId::Search)
                    .suffix_icon(Md3IconId::Close)
                    .spawn(parent, theme);
            });
        }
        // Flutter: a filled TextField with prefixText 'https://' and
        // suffixText '.com' (empty value; the case types 'ada').
        "textfield_affix_text" => {
            commands.entity(root).with_children(|parent| {
                Md3TextField::new("Website")
                    .variant(Md3TextFieldVariant::Filled)
                    .prefix("https://")
                    .suffix(".com")
                    .spawn(parent, theme);
            });
        }
        // Flutter: a filled TextField with hintText 'e.g. Ada'.
        "textfield_hint" => {
            commands.entity(root).with_children(|parent| {
                Md3TextField::new("Name")
                    .variant(Md3TextFieldVariant::Filled)
                    .placeholder("e.g. Ada")
                    .spawn(parent, theme);
            });
        }
        // Flutter: a filled TextField(maxLines: 3); the case types
        // 'Ada\nLovelace!' into it.
        "textfield_multiline" => {
            commands.entity(root).with_children(|parent| {
                Md3TextField::new("Bio")
                    .variant(Md3TextFieldVariant::Filled)
                    .max_lines(3)
                    .spawn(parent, theme);
            });
        }
        // Flutter: a Column of two filled TextFields labelled 'First' and
        // 'Second'; the case taps the first, then the second.
        "textfield_label_return" => {
            commands.entity(root).with_children(|parent| {
                Md3TextField::new("First")
                    .variant(Md3TextFieldVariant::Filled)
                    .spawn(parent, theme);
                Md3TextField::new("Second")
                    .variant(Md3TextFieldVariant::Filled)
                    .spawn(parent, theme);
            });
        }
        // Flutter: SearchAnchor with an empty suggestionsBuilder, whose
        // default bar carries the search leading icon (painted in
        // `onSurface`, `search_anchor.dart:1879`) and no hint text.
        // The kit bar renders only a host-supplied leading slot, so the
        // case spawns the same search icon entity a host would. The
        // recorder runs Android, whose default view is full-screen
        // (`search_anchor.dart:661-667`), hence `full_screen(true)`.
        "textfield_searchbar" => {
            commands.entity(root).with_children(|parent| {
                let leading = parent
                    .spawn((
                        Node {
                            width: Val::Px(24.0),
                            height: Val::Px(24.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            flex_shrink: 0.0,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|child| {
                        child.spawn((
                            Md3ButtonIcon {
                                icon: Md3IconId::Search,
                            },
                            Text::new(material_symbol_glyph(&Md3IconId::Search)),
                            TextFont {
                                font_size: FontSize::Px(24.0),
                                ..default()
                            },
                            TextColor(theme.color_scheme().on_surface),
                            ThemeTextColor::new(SemanticToken::OnSurface),
                            Pickable::IGNORE,
                        ));
                    })
                    .id();
                Md3Search::new()
                    .leading(Some(leading))
                    .full_screen(true)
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
        // Flutter: SizedBox(312x240, child: ListView(children:
        // [GestureDetector(onTap, child: Container(height: 56,
        // padding-left 16, Text('Item i', bodyLarge))) x8])).
        // The kit spelling is a pinned-extent foundation scroll view
        // over eight plain tappable rows (#384 contested-drag case):
        // identical geometry both sides so only the drag travel is
        // under test.
        "list_tiles_drag" => {
            use bevy::picking::events::PointerClick;
            use bevy_ui_foundation::IntoUiElement as _;
            let style = theme.resolved_text_style(TypeScaleToken::BodyLarge);
            let scheme = theme.color_scheme();
            commands.entity(root).with_children(|parent| {
                let list = bevy_ui_foundation::ScrollView::vertical()
                    .extents(Vec2::new(312.0, 240.0), Vec2::new(312.0, 448.0))
                    .spawn_into(parent.commands_mut(), Some(root));
                parent.commands_mut().queue(move |world: &mut World| {
                    if let Some(mut node) = world.get_mut::<Node>(list) {
                        node.width = Val::Px(312.0);
                        node.height = Val::Px(240.0);
                    }
                });
                parent.commands_mut().entity(list).with_children(|list| {
                    for i in 1..=8 {
                        list.spawn((Node {
                            height: Val::Px(56.0),
                            flex_shrink: 0.0,
                            padding: UiRect::left(Val::Px(16.0)),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            ..default()
                        },))
                            .observe(|_: On<PointerClick>| {})
                            .with_children(|tile| {
                                tile.spawn((
                                    Text::new(format!("Item {i}")),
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
                });
            });
        }
        // Flutter: DefaultTabController(length: 3, child: SizedBox(
        // width: 312, height: 248, child: Column([TabBar(...),
        // Expanded(TabBarView(children: [ColoredBox(...Center(Text(
        // 'Page one', bodyLarge))) x3]))]))). The kit spelling keeps
        // the same host layout: a 312x248 column, the strip, then a
        // 312x200 host for the pager over three coloured pages.
        "tab_bar_view" => {
            let scheme = theme.color_scheme();
            let style = theme.resolved_text_style(TypeScaleToken::BodyLarge);
            commands.entity(root).with_children(|parent| {
                parent
                    .spawn(Node {
                        width: Val::Px(312.0),
                        height: Val::Px(248.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Stretch,
                        ..default()
                    })
                    .with_children(|column| {
                        let tabs = Md3Tabs::new(["One", "Two", "Three"]).spawn(column, theme);
                        let mut pages = Vec::new();
                        for (label, rgb) in [
                            ("Page one", (0xD0_u8, 0xBC_u8, 0xFF_u8)),
                            ("Page two", (0xFF, 0xD8, 0xE4)),
                            ("Page three", (0xB9, 0xF6, 0xCA)),
                        ] {
                            let page = column
                                .spawn((
                                    Node {
                                        width: Val::Percent(100.0),
                                        height: Val::Percent(100.0),
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba_u8(rgb.0, rgb.1, rgb.2, 0xFF)),
                                ))
                                .with_children(|page| {
                                    page.spawn((
                                        Text::new(label),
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
                                })
                                .id();
                            pages.push(page);
                        }
                        column
                            .spawn(Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(200.0),
                                ..default()
                            })
                            .with_children(|host| {
                                Md3TabBarView::new(pages).link_tabs(tabs).spawn(host, theme);
                            });
                    });
            });
        }
        // Flutter: SizedBox(312x240, child: ListView(children:
        // [Dismissible(startToEnd, child: Container(height 72,
        // padding-left 16, Text('Item i', bodyLarge))) x4])).
        // The kit spelling is a pinned-extent foundation scroll view
        // over hand-built dismissible rows, mirroring the
        // list_tiles_drag construction (#390 contested-drag case: the
        // enclosing vertical list's recognizer competes with the
        // horizontal row drag).
        "dismissible_drag" => {
            use bevy_ui_foundation::IntoUiElement as _;
            use bevy_ui_foundation::input::{
                DismissDirection, DismissibleState, on_dismissible_cancel, on_dismissible_drag,
                on_dismissible_drag_end, on_dismissible_drag_start,
            };
            let style = theme.resolved_text_style(TypeScaleToken::BodyLarge);
            let scheme = theme.color_scheme();
            commands.entity(root).with_children(|parent| {
                let list = bevy_ui_foundation::ScrollView::vertical()
                    .extents(Vec2::new(312.0, 240.0), Vec2::new(312.0, 288.0))
                    .spawn_into(parent.commands_mut(), Some(root));
                parent.commands_mut().queue(move |world: &mut World| {
                    if let Some(mut node) = world.get_mut::<Node>(list) {
                        node.width = Val::Px(312.0);
                        node.height = Val::Px(240.0);
                    }
                });
                parent.commands_mut().entity(list).with_children(|list| {
                    for i in 1..=4 {
                        let row = list
                            .spawn((
                                Node {
                                    height: Val::Px(72.0),
                                    flex_shrink: 0.0,
                                    padding: UiRect::left(Val::Px(16.0)),
                                    flex_direction: FlexDirection::Row,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                DismissibleState {
                                    direction: DismissDirection::StartToEnd,
                                    ..Default::default()
                                },
                            ))
                            .observe(on_dismissible_drag_start)
                            .observe(on_dismissible_drag)
                            .observe(on_dismissible_drag_end)
                            .observe(on_dismissible_cancel)
                            .id();
                        list.commands_mut().entity(row).with_children(|row| {
                            row.spawn((
                                Text::new(format!("Item {i}")),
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
                });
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
        // Flutter: InputChip(label: Text('Ada'), avatar:
        // CircleAvatar(child: Text('A')), selected: <host state>,
        // onSelected: <setState>), starting unselected. The host avatar
        // entity is the ECS equivalent of the CircleAvatar: a 20 dp
        // primaryContainer circle with its initial centred (the chip
        // constrains the avatar box to the 20 dp content size).
        "chip_input_avatar" => {
            let scheme = theme.color_scheme();
            let host = commands
                .spawn((
                    Node {
                        width: Val::Px(20.0),
                        height: Val::Px(20.0),
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..Node::default()
                    },
                    BackgroundColor(scheme.color(SemanticToken::PrimaryContainer)),
                    ChildOf(root),
                ))
                .id();
            let title_style = TypeScaleToken::TitleMedium.style();
            commands.spawn((
                Text::new("A"),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    weight: FontWeight::MEDIUM,
                    ..TextFont::default()
                },
                LineHeight::RelativeToFont(title_style.line_height_ratio()),
                TextColor(scheme.color(SemanticToken::OnPrimaryContainer)),
                // Centre the glyph in the 20 dp circle the way
                // CircleAvatar's Center widget centres its titleMedium
                // line box (the kit text box anchors by ascent).
                Node {
                    margin: UiRect {
                        top: Val::Px(4.0),
                        ..UiRect::ZERO
                    },
                    ..Node::default()
                },
                ChildOf(host),
            ));
            let _ = Md3Chip::new("Ada", Md3ChipKind::Input)
                .avatar_entity(host)
                .spawn(commands, root, theme);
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
        // Flutter: NavigationBar(selectedIndex: 0, onDestinationSelected:
        // setState, destinations: [home/home_outlined 'Home',
        // search 'Search', favorite/favorite_border 'Favorites']).
        // The bar starts on the first destination and follows the taps;
        // the steps move over the third label, then tap its icon and
        // shoot the 500 ms selection animation at 100 ms and 250 ms.
        "navigation_bar" | "navigation_bar_tooltip" => {
            commands.entity(root).with_children(|parent| {
                Md3NavigationBar::new(vec![
                    Md3NavigationDestination::new(0, "Home", Md3IconId::Home)
                        .selected_icon(Md3IconId::Home),
                    Md3NavigationDestination::new(1, "Search", Md3IconId::Search),
                    Md3NavigationDestination::new(2, "Favorites", Md3IconId::Favorite)
                        .selected_icon(Md3IconId::Favorite),
                ])
                .selected_index(0)
                .spawn(parent, theme);
            });
        }
        // Flutter: NavigationRail(selectedIndex: 0,
        // onDestinationSelected: setState, destinations: the same three
        // icon/label pairs as the bar, default labelType none).
        "navigation_rail" => {
            commands.entity(root).with_children(|parent| {
                Md3NavigationRail::new(vec![
                    Md3NavigationDestination::new(0, "Home", Md3IconId::Home)
                        .selected_icon(Md3IconId::Home),
                    Md3NavigationDestination::new(1, "Search", Md3IconId::Search),
                    Md3NavigationDestination::new(2, "Favorites", Md3IconId::Favorite)
                        .selected_icon(Md3IconId::Favorite),
                ])
                .selected_index(0)
                .spawn(parent, theme);
            });
        }
        // Flutter: ListTile(leading: Icon(Icons.person_outline),
        // title: Text('Ada Lovelace'), subtitle:
        // Text('ada@example.com'), trailing:
        // Icon(Icons.chevron_right), onTap: () {}).
        "list_tile" => {
            commands.entity(root).with_children(|parent| {
                let _ = Md3ListItem::<()>::new()
                    .headline("Ada Lovelace")
                    .supporting_text("ada@example.com")
                    .leading_icon(Md3IconId::Person)
                    .trailing_icon(Md3IconId::ChevronRight)
                    .spawn(parent, theme);
            });
        }
        // Flutter: a FilledButton 'Show dialog' that calls
        // showDialog with an AlertDialog(title: 'Delete this file?',
        // content: 'This action cannot be undone.', actions: [Cancel,
        // Delete]). The route lives on the Navigator overlay over the
        // whole window, so the kit side shows it through show_dialog
        // under a window-level host (see spawn_window_host), while the
        // button itself sits in the padded case root like Flutter's.
        "alert_dialog" => {
            // The button spawns before the window host so the dialog
            // scrim paints over it (the barrier dims the button, like
            // Flutter's route over the page).
            let button = md_filled_button(commands, root, theme, "Show dialog");
            let window_host = spawn_window_host(commands, root);
            commands.entity(button).observe(
                move |_: On<Activate>, mut commands: Commands, theme: Res<Md3Theme>| {
                    let _ = show_dialog(
                        &mut commands,
                        window_host,
                        &theme,
                        Md3Dialog::new()
                            .title("Delete this file?")
                            .supporting_text("This action cannot be undone.")
                            .actions([
                                Md3DialogAction::new("Cancel"),
                                Md3DialogAction::new("Delete"),
                            ]),
                        |_| {},
                    );
                },
            );
        }
        // Flutter: a FilledButton 'Show snackbar' that calls
        // ScaffoldMessenger.showSnackBar(SnackBar(content:
        // Text('File deleted'), action: SnackBarAction(label: 'Undo',
        // onPressed: () {}))). The snackbar is anchored by the Scaffold
        // over the whole window, so the kit side hosts an Md3Scaffold
        // at window level (see spawn_window_host) and shows the
        // snackbar through an Md3ScaffoldMessenger, like a host app
        // would; the button stays in the padded case root.
        "snackbar_action" => {
            let window_host = spawn_window_host(commands, root);
            commands.entity(window_host).with_children(|parent| {
                Md3Scaffold::new().spawn(
                    parent,
                    theme,
                    |_| {},
                    |_| {},
                    |_| {},
                    None::<Md3ScaffoldNoFabSlot>,
                );
            });
            let button = md_filled_button(commands, root, theme, "Show snackbar");
            commands.entity(button).observe(
                move |_: On<Activate>, mut messenger: ResMut<Md3ScaffoldMessenger>| {
                    let _ = messenger.show(Md3Snackbar::new("File deleted").with_action("Undo"));
                },
            );
        }
        // Flutter: LinearProgressIndicator(value: 0.6) and
        // CircularProgressIndicator(value: 0.6), plus the indeterminate
        // forms with no value.
        "progress_linear" => {
            let _ = Md3ProgressIndicator::linear()
                .determinate(0.6)
                .spawn(commands, root, theme);
        }
        "progress_circular" => {
            let _ = Md3ProgressIndicator::circular()
                .determinate(0.6)
                .spawn(commands, root, theme);
        }
        "progress_linear_indeterminate" => {
            let _ = Md3ProgressIndicator::linear().spawn(commands, root, theme);
        }
        "progress_circular_indeterminate" => {
            let _ = Md3ProgressIndicator::circular().spawn(commands, root, theme);
        }
        // Flutter: Checkbox(value: false, onChanged:) held by a
        // StatefulBuilder, so a click toggles it. The kit checkbox
        // toggles its own state on click.
        "checkbox" => {
            let _ = Md3Checkbox::new().spawn(commands, root, theme);
        }
        // Flutter: Checkbox(value: false, onChanged: null).
        "checkbox_disabled" => {
            let _ = Md3Checkbox::new().disabled().spawn(commands, root, theme);
        }
        // Flutter: RadioGroup<int>(groupValue: null, child:
        // Radio<int>(value: 0)) held by a StatefulBuilder, so a click
        // selects it. The kit button needs a group entity carrying
        // Md3RadioGroupState, like Flutter's RadioGroup ancestor.
        "radio" => {
            let group = commands
                .spawn((Node::default(), Md3RadioGroupState::new(1), ChildOf(root)))
                .id();
            let _ = Md3RadioButton::new(0)
                .group(group)
                .spawn(commands, group, theme);
        }
        // Flutter: Radio<int>(value: 0, enabled: false) in a RadioGroup.
        "radio_disabled" => {
            let group = commands
                .spawn((Node::default(), Md3RadioGroupState::new(1), ChildOf(root)))
                .id();
            let _ = Md3RadioButton::new(0)
                .group(group)
                .disabled()
                .spawn(commands, group, theme);
        }
        // Flutter: Switch(value: false, onChanged:) held by a
        // StatefulBuilder.
        "switch" => {
            let _ = Md3Switch::new(false).spawn(commands, root, theme);
        }
        // Flutter: Switch(value: false, onChanged: null).
        "switch_disabled" => {
            let _ = Md3Switch::new(false)
                .disabled()
                .spawn(commands, root, theme);
        }
        // Flutter: Slider(value: 0.25, onChanged:) held by a
        // StatefulBuilder (0.0..=1.0 defaults).
        "slider" => {
            let _ = Md3Slider::new().value(0.25).spawn(commands, root, theme);
        }
        // Flutter: Slider(value: 0.25, onChanged: null).
        "slider_disabled" => {
            let _ = Md3Slider::new()
                .value(0.25)
                .disabled()
                .spawn(commands, root, theme);
        }
        // Flutter: the snackbar_action case with
        // `behavior: SnackBarBehavior.floating` — the bar floats inside the
        // default 15/5/15/10 inset with its shadow visible in the inset.
        "snackbar_floating" => {
            let window_host = spawn_window_host(commands, root);
            commands.entity(window_host).with_children(|parent| {
                Md3Scaffold::new().spawn(
                    parent,
                    theme,
                    |_| {},
                    |_| {},
                    |_| {},
                    None::<Md3ScaffoldNoFabSlot>,
                );
            });
            let button = md_filled_button(commands, root, theme, "Show snackbar");
            commands.entity(button).observe(
                move |_: On<Activate>, mut messenger: ResMut<Md3ScaffoldMessenger>| {
                    let _ = messenger.show(
                        Md3Snackbar::new("File deleted")
                            .floating()
                            .with_action("Undo"),
                    );
                },
            );
        }
        // Flutter: RangeSlider(values: RangeValues(0.25, 0.75),
        // onChanged:) held by a StatefulBuilder (0.0..=1.0 defaults).
        "range_slider" => {
            let _ = Md3Slider::range()
                .value(0.25)
                .range_end(0.75)
                .spawn(commands, root, theme);
        }
        // Flutter: Tooltip(message: 'Favorite', child: FilledButton(
        // onPressed: () {}, child: Text('Save'))) for the hover case
        // and the same wrapped button for the long-press case. The kit
        // tooltip surface anchors to the filled button entity.
        "tooltip_plain" | "tooltip_long_press" => {
            let button = md_filled_button(commands, root, theme, "Save");
            let _ = Md3Tooltip::plain("Favorite").spawn(commands, button, theme);
        }
        // Flutter: Badge(child: IconButton(...)), Badge.count(count: 12,
        // child: ...) and Badge.count(count: 1000, child: ...) over the
        // same icon button; the badge overlays the button entity.
        "badge_small" => {
            let button = md_icon_button(commands, root, theme, Md3IconId::Favorite);
            let _ = Md3Badge::small().spawn(commands, button, theme);
        }
        "badge_count" => {
            let button = md_icon_button(commands, root, theme, Md3IconId::Favorite);
            let _ = Md3Badge::count(12).spawn(commands, button, theme);
        }
        "badge_count_overflow" => {
            let button = md_icon_button(commands, root, theme, Md3IconId::Favorite);
            let _ = Md3Badge::count(1000).spawn(commands, button, theme);
        }
        // Flutter: a FilledButton 'Show date picker' that calls
        // showDatePicker(initialDate: 2024-05-17, firstDate: 2024-01-01,
        // lastDate: 2024-12-31, currentDate: 2024-05-17). The fixed
        // currentDate keeps the calendar off the real today; it equals
        // the initial date, so no today outline paints. The route is a
        // window-level dialog like Flutter's, so the kit side shows it
        // through show_date_picker under a window-level host.
        "date_picker" => {
            let button = md_filled_button(commands, root, theme, "Show date picker");
            let window_host = spawn_window_host(commands, root);
            commands.entity(button).observe(
                move |_: On<Activate>, mut commands: Commands, theme: Res<Md3Theme>| {
                    let _ = show_date_picker(
                        &mut commands,
                        window_host,
                        &theme,
                        Md3Date::new(2024, 5, 17),
                        Md3Date::new(2024, 1, 1),
                        Md3Date::new(2024, 12, 31),
                        Some(Md3Date::new(2024, 5, 17)),
                        Md3DatePickerEntryMode::Calendar,
                        |_| {},
                    );
                },
            );
        }
        // Flutter: a FilledButton 'Show time picker' that calls
        // showTimePicker(initialTime: TimeOfDay(hour: 10, minute: 30)).
        "time_picker" => {
            let button = md_filled_button(commands, root, theme, "Show time picker");
            let window_host = spawn_window_host(commands, root);
            commands.entity(button).observe(
                move |_: On<Activate>, mut commands: Commands, theme: Res<Md3Theme>| {
                    let _ = show_time_picker(
                        &mut commands,
                        window_host,
                        &theme,
                        Md3TimePicker::new(10, 30, false),
                        |_| {},
                    );
                },
            );
        }
        // Flutter: AppBar(title: Text('Title'), leading: menu IconButton,
        // actions: [favorite IconButton]) and the centerTitle variant.
        // The medium/large cases play SliverAppBar.medium/.large resting
        // fully expanded at 112/152 dp; the kit variants are the same bars.
        "app_bar_small" | "app_bar_center" | "app_bar_medium" | "app_bar_large" => {
            let variant = match case_id {
                "app_bar_center" => Md3AppBarVariant::CenterAligned,
                "app_bar_medium" => Md3AppBarVariant::MediumFlexible,
                "app_bar_large" => Md3AppBarVariant::LargeFlexible,
                _ => Md3AppBarVariant::Small,
            };
            let leading = md_icon_button(commands, root, theme, Md3IconId::Menu);
            let trailing = md_icon_button(commands, root, theme, Md3IconId::Favorite);
            commands.entity(root).with_children(|parent| {
                Md3AppBar::new("Title")
                    .variant(variant)
                    .leading(leading)
                    .trailing(trailing)
                    .spawn(parent, theme);
            });
        }
        // Flutter: an AppBar over a ListView, dragged until the bar is
        // scrolled under (the list content below is an empty 400 dp box, so
        // its scroll offset paints nothing). The kit bar spawns already
        // scrolled, which is the state the Flutter side reaches after the
        // drag; the drag steps do not move anything on this side.
        "app_bar_small_scrolled" => {
            commands.entity(root).with_children(|parent| {
                Md3AppBar::new("Title").scrolled(true).spawn(parent, theme);
            });
        }
        // Flutter: BottomAppBar(child: Row(centered, spacing 8, menu /
        // search / favorite IconButtons)).
        "bottom_app_bar" => {
            let menu = md_icon_button(commands, root, theme, Md3IconId::Menu);
            let search = md_icon_button(commands, root, theme, Md3IconId::Search);
            let favorite = md_icon_button(commands, root, theme, Md3IconId::Favorite);
            commands.entity(root).with_children(|parent| {
                let _ = Md3BottomAppBar::new()
                    .items([menu, search, favorite])
                    .spawn(parent, theme);
            });
        }
        // Flutter: ExpansionTile(title: Text('Item one'), children:
        // [Text('Child one'), Text('Child two')]), collapsed and
        // initiallyExpanded. The tile toggles itself on header taps.
        "expansion_tile" => {
            commands.entity(root).with_children(|parent| {
                let _ = Md3ExpansionTile::new("Item one")
                    .child("Child one")
                    .child("Child two")
                    .spawn(parent, theme);
            });
        }
        "expansion_tile_expanded" => {
            commands.entity(root).with_children(|parent| {
                let _ = Md3ExpansionTile::new("Item one")
                    .initially_expanded(true)
                    .child("Child one")
                    .child("Child two")
                    .spawn(parent, theme);
            });
        }
        // Flutter: ExpansionPanelList with a Shipping and a Payment panel
        // (headerBuilder Text, body Text), following expansionCallback.
        // The kit panels carry the same header/body strings and toggle
        // on chevron taps like Flutter's default (canTapOnHeader false).
        "expansion_panel_list" => {
            commands.entity(root).with_children(|parent| {
                let _ = Md3ExpansionPanelList::new()
                    .panel(Md3ExpansionPanel::new("Shipping").row("Main Street 1"))
                    .panel(Md3ExpansionPanel::new("Payment").row("Card 1234"))
                    .spawn(parent, theme);
            });
        }
        // Flutter: Stepper with Account/Address steps (Text title and
        // content), currentStep held by a StatefulWidget; Continue and
        // Cancel follow the taps. The kit stepper moves itself through
        // its default controls and tappable headers.
        "stepper_vertical" => {
            commands.entity(root).with_children(|parent| {
                let _ = Md3Stepper::new()
                    .step(Md3Step::new("Account").content("Enter your name"))
                    .step(Md3Step::new("Address").content("Enter your address"))
                    .spawn(parent, theme);
            });
        }
        "stepper_horizontal" => {
            commands.entity(root).with_children(|parent| {
                let _ = Md3Stepper::new()
                    .axis(Md3StepperAxis::Horizontal)
                    .step(Md3Step::new("Account").content("Enter your name"))
                    .step(Md3Step::new("Address").content("Enter your address"))
                    .spawn(parent, theme);
            });
        }
        // Flutter: DataTable with Dessert/Calories (numeric) columns
        // and onSort on both headings; rows Ice cream 237, Frozen
        // yoghurt 159 (selected) and Eclair 262. The kit table sorts
        // its rows on heading taps the same way.
        "data_table" => {
            commands.entity(root).with_children(|parent| {
                let _ = Md3DataTable::new()
                    .column("Dessert")
                    .numeric_column("Calories")
                    .row_spec(Md3DataRow::new(["Ice cream", "237"]))
                    .row_spec(Md3DataRow::new(["Frozen yoghurt", "159"]).selected(true))
                    .row_spec(Md3DataRow::new(["Eclair", "262"]))
                    .spawn(parent, theme);
            });
        }
        // Flutter: PopupMenuButton<String>(onSelected:, itemBuilder:)
        // with One/Two/Three entries and the default more_vert icon.
        "menu_popup" => {
            let _ = Md3PopupMenuButton::new()
                .items([
                    Md3MenuItem::new("one", "One"),
                    Md3MenuItem::new("two", "Two"),
                    Md3MenuItem::new("three", "Three"),
                ])
                .spawn(commands, root, theme);
        }
        // Flutter: DropdownMenu<String>(label: Text('Fruit'),
        // initialSelection: 'Banana', dropdownMenuEntries: Apple/
        // Banana/Cherry).
        "dropdown_menu" => {
            let _ = Md3DropdownMenu::new("Fruit")
                .items([
                    Md3MenuItem::new("Apple", "Apple"),
                    Md3MenuItem::new("Banana", "Banana"),
                    Md3MenuItem::new("Cherry", "Cherry"),
                ])
                .selected_index(1)
                .spawn(commands, root, theme);
        }
        // Flutter: a FilledButton 'Show sheet' that calls
        // showModalBottomSheet(showDragHandle: true, builder: _ =>
        // SizedBox(height: 120, child: Center(child: Text(
        // 'Sheet content')))). The route lives on the Navigator overlay
        // over the whole window, so the kit side shows it through
        // show_modal_bottom_sheet_with_content under a window-level host
        // (see spawn_window_host); the button stays in the padded case
        // root. The content text carries no explicit style in Flutter,
        // so it inherits the ambient default text style (bodyMedium);
        // the kit text node spells out the same token metrics.
        "bottom_sheet_modal" => {
            let button = md_filled_button(commands, root, theme, "Show sheet");
            let window_host = spawn_window_host(commands, root);
            commands.entity(button).observe(
                move |_: On<Activate>, mut commands: Commands, theme: Res<Md3Theme>| {
                    let _ = show_modal_bottom_sheet_with_content(
                        &mut commands,
                        window_host,
                        &theme,
                        Md3BottomSheet::new().drag_handle(true),
                        |_| {},
                        |content, _sheet| {
                            let style = theme.resolved_text_style(TypeScaleToken::BodyMedium);
                            let scheme = theme.color_scheme();
                            content
                                .spawn((
                                    Node {
                                        width: Val::Percent(100.0),
                                        height: Val::Px(120.0),
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        ..default()
                                    },
                                    Pickable::IGNORE,
                                ))
                                .with_children(|box_parent| {
                                    box_parent.spawn((
                                        Text::new("Sheet content"),
                                        TextFont {
                                            font_size: FontSize::Px(style.size_sp),
                                            weight: style.font_weight(),
                                            ..default()
                                        },
                                        LineHeight::Px(style.line_height_sp),
                                        LetterSpacing::Px(style.tracking_sp),
                                        TextColor(scheme.on_surface),
                                        Node::default(),
                                        Pickable::IGNORE,
                                    ));
                                });
                        },
                    );
                },
            );
        }
        // Flutter: a Scaffold with a modal Drawer holding a
        // NavigationDrawer (Home/Search/Favorites, selectedIndex held by
        // the host) and a FilledButton 'Open drawer' in the body. The
        // scaffold fills the loose case area (canvas minus the 24 dp
        // padding); the kit side hosts the button and the closed modal
        // drawer in a same-sized container under the case root, and the
        // button opens the drawer through its Md3NavigationState.
        "drawer_modal" => {
            let mut container = Entity::PLACEHOLDER;
            commands.entity(root).with_children(|parent| {
                container = parent
                    .spawn(Node {
                        width: Val::Px(352.0),
                        height: Val::Px(312.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::FlexStart,
                        justify_content: JustifyContent::FlexStart,
                        ..default()
                    })
                    .id();
            });
            let button = md_filled_button(commands, container, theme, "Open drawer");
            let window_host = spawn_window_host(commands, container);
            let mut drawer = Entity::PLACEHOLDER;
            commands.entity(window_host).with_children(|parent| {
                drawer = Md3NavigationDrawer::new(vec![
                    Md3NavigationDestination::new(0, "Home", Md3IconId::Home)
                        .selected_icon(Md3IconId::Home),
                    Md3NavigationDestination::new(1, "Search", Md3IconId::Search),
                    Md3NavigationDestination::new(2, "Favorites", Md3IconId::Favorite)
                        .selected_icon(Md3IconId::Favorite),
                ])
                .variant(Md3NavigationDrawerVariant::Modal)
                .open(false)
                .selected_index(0)
                .spawn(parent, theme);
            });
            commands.entity(button).observe(
                move |_: On<Activate>, mut states: Query<&mut Md3NavigationState>| {
                    if let Ok(mut state) = states.get_mut(drawer) {
                        state.set_drawer_open(true);
                    }
                },
            );
        }
        // Flutter: MaterialBanner(content: Text('File deleted'),
        // actions: [TextButton('Undo')]) — one action, so it shares the
        // content row. The kit banner spawns its stock action button.
        "banner_single_action" => {
            let _ = Md3Banner::new("File deleted")
                .with_action("Undo")
                .spawn(commands, root, theme);
        }
        // Flutter: MaterialBanner(content: Text('A new version is
        // available'), actions: [TextButton('Later'), TextButton(
        // 'Update')]) — two actions, so they stack below the content.
        "banner_two_actions" => {
            let _ = Md3Banner::new("A new version is available")
                .with_actions(["Later", "Update"])
                .spawn(commands, root, theme);
        }
        _ => return false,
    }
    true
}

/// Spawns an unpadded full-canvas host under the padded case root.
///
/// The case root carries the harness's 24 dp padding (`driver.rs`
/// `spawn_case`), but a dialog route and a scaffold live at window
/// level in a real app: Flutter's Navigator overlay and Scaffold cover
/// the whole window. The host replicates that window root — absolutely
/// positioned at the root's border-box origin (the explicit insets
/// override the static position at the padding edge) at 100% of the
/// padding box — so window-level hosts spawned under it (a dialog
/// scrim, a scaffold) span the canvas instead of the padded content
/// box.
fn spawn_window_host(commands: &mut Commands<'_, '_>, root: Entity) -> Entity {
    let mut host = Entity::PLACEHOLDER;
    commands.entity(root).with_children(|parent| {
        host = parent
            .spawn((
                // The host is a pure container: it must not block
                // picking to the case button underneath it.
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
    host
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
