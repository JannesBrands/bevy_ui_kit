//! List item activation observer: moves the owning list's selection.

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::text::TextColor;

use super::item::{Md3ListItemHeadlineText, Md3ListItemSlotText, Md3ListItemSupportingText};
use super::spec::{Md3ListItemIndex, Md3ListState};
use super::transition::repaint_item_text;
use crate::core::a11y::Md3A11yMeta;
use crate::core::events::{Activate, Md3SelectionChanged};
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Selected;
use crate::foundations::theme::{Md3Theme, ThemeTextColor};

/// Observer that moves the owning list's runtime selection to the activated item.
///
/// `Md3SelectionChanged` is the documented list event
/// (`src/core/events.rs:74-84`), matching the navigation and tab observers.
pub(super) fn on_md3_list_item_activated(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    indices: Query<&Md3ListItemIndex>,
    children: Query<&Children>,
    mut lists: Query<&mut Md3ListState>,
    mut interactions: Query<&mut Md3InteractionState>,
    mut metas: Query<&mut Md3A11yMeta>,
    mut texts: Query<(
        &mut TextColor,
        &mut ThemeTextColor,
        Option<&Md3ListItemHeadlineText>,
        Option<&Md3ListItemSupportingText>,
        Option<&Md3ListItemSlotText>,
    )>,
    theme: Res<Md3Theme>,
    mut commands: Commands,
) {
    let item = activate.entity;
    let Ok(index) = indices.get(item).map(|index| index.0) else {
        return;
    };
    let Ok(parent) = parents.get(item) else {
        return;
    };
    let list = parent.parent();
    let Ok(mut state) = lists.get_mut(list) else {
        return;
    };
    if !state.select(index) {
        return;
    }

    let scheme = theme.color_scheme();
    let siblings: Vec<Entity> = children.get(list).map_or_else(
        |_| Vec::new(),
        |children| children.iter().copied().collect(),
    );
    for sibling in siblings {
        let Ok(sibling_index) = indices.get(sibling).map(|index| index.0) else {
            continue;
        };
        let selected = sibling_index == index;
        if let Ok(mut interaction) = interactions.get_mut(sibling) {
            interaction.selected = selected;
        }
        // Keep the accessibility tree in step with the visual selection:
        // core reads `Md3A11yMeta::selected` at spawn only for the initial
        // selection, so runtime moves must rewrite it here.
        if let Ok(mut meta) = metas.get_mut(sibling)
            && meta.selected != selected
        {
            meta.selected = selected;
        }
        if selected {
            commands.entity(sibling).insert(Md3Selected);
        } else {
            commands.entity(sibling).remove::<Md3Selected>();
        }
        repaint_item_text(
            sibling,
            selected,
            &scheme,
            &children,
            &mut texts,
            &mut commands,
        );
    }

    commands.trigger(Md3SelectionChanged {
        entity: list,
        index,
    });
}
