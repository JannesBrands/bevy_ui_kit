//! The widget of each case, spawned exactly as a kit user would write it
//! with builder defaults. Sizes and colours are never adjusted towards
//! the Flutter picture: differences are what this test has to find.

use bevy::asset::Handle;
use bevy::color::Color;
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontSource, LetterSpacing, LineHeight, TextFont};
use bevy::ui::{BorderColor, BorderRadius, BoxShadow, ShadowStyle, UiRect, Val};

use bevy_ui_material::{
    Md3Theme, TypeScaleToken, components::navigation::Md3Tabs, md_elevated_button,
    md_filled_button, md_outlined_button, md_text_button, md_tonal_button,
};

/// Spawns the case widget as a child of the case root.
///
/// Returns `false` for an unknown id.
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
        _ => return false,
    }
    true
}
