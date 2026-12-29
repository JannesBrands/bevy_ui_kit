//! The Cupertino widget of each Cupertino case, spawned exactly as a
//! kit user would write it with builder defaults. Sizes and colours
//! are never adjusted towards the Flutter picture: differences are
//! what this test has to find.

use bevy::asset::Handle;
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontSource, FontWeight, LetterSpacing, TextFont};

use bevy_ui_cupertino::{
    CupertinoActivityIndicator, CupertinoButton, CupertinoCheckbox, CupertinoRadio,
    CupertinoSwitch, CupertinoThemeData,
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
                                .unwrap_or(bevy_ui_cupertino::CupertinoColors::LABEL),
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
        _ => return false,
    }
    true
}
