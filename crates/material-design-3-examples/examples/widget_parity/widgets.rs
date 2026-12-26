//! The widget of each case, spawned exactly as a kit user would write it
//! with builder defaults. Sizes and colours are never adjusted towards
//! the Flutter picture: differences are what this test has to find.

use bevy::asset::Handle;
use bevy::color::Color;
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontSource, LetterSpacing, LineHeight, TextFont};
use bevy::ui::{BorderColor, BorderRadius, BoxShadow, ShadowStyle, UiRect, Val};

use bevy_ui_material::{
    Md3Theme, TypeScaleToken, components::navigation::Md3Tabs, md_elevated_button, md_filled_button,
};

/// Spawns the case widget as a child of the case root.
///
/// Returns `false` for an unknown id (the case parser already rejects
/// those, so this is only a defensive guard).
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
            // color: 0x80000000, offset: Offset(0, 4), blurRadius: 8)])).
            //
            // The kit maps a Flutter blur radius 1:1 onto Bevy's
            // BoxShadow blur_radius: the elevation code copies Flutter's
            // kElevationToShadow blur values into Val::Px unchanged
            // (foundations/elevation.rs, box_shadow/box_shadow_at_dp),
            // with no sigma = blur * 0.57735 + 0.5 conversion. So
            // blurRadius 8 becomes blur_radius 8 here, and any profile
            // difference to Flutter's Gaussian is a finding, not
            // something to tune away.
            commands.entity(root).with_children(|parent| {
                parent.spawn((
                    Node {
                        width: Val::Px(80.0),
                        height: Val::Px(40.0),
                        ..default()
                    },
                    BackgroundColor(Color::WHITE),
                    BoxShadow(vec![ShadowStyle {
                        color: Color::srgb(0.0, 0.0, 0.0).with_alpha(128.0 / 255.0),
                        x_offset: Val::Px(0.0),
                        y_offset: Val::Px(4.0),
                        spread_radius: Val::ZERO,
                        blur_radius: Val::Px(8.0),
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
        // Flutter: DefaultTabController(length: 3, child: TabBar(
        // tabs: [Tab(text: 'One'), Tab(text: 'Two'), Tab(text: 'Three')])).
        // A fresh strip starts on the first tab, like the controller.
        "tabs_primary" => {
            commands.entity(root).with_children(|parent| {
                Md3Tabs::new(["One", "Two", "Three"]).spawn(parent, theme);
            });
        }
        _ => return false,
    }
    true
}
