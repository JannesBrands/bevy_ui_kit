//! Standalone section header for lists.

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::text::{FontSize, TextColor, TextFont};
use bevy::ui::widget::Text;

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{Md3Theme, ThemeTextColor};
use crate::foundations::typography::{ThemeTypography, TypeScaleToken};

/// Spawns a Material Design 3 section header.
pub fn md_section_header(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    label: impl Into<String>,
) -> Entity {
    let label = label.into();
    let style = TypeScaleToken::TitleSmall.style();
    parent
        .spawn((
            Text::new(label.clone()),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(style.size_sp)),
                ..TextFont::default()
            },
            TextColor(theme.color_scheme().color(SemanticToken::OnSurfaceVariant)),
            ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
            ThemeTypography::new(TypeScaleToken::TitleSmall),
            Md3A11yMeta::new(Md3A11yRole::Heading).with_label(label),
        ))
        .id()
}
