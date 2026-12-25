//! Which editors belong together in an HTML autofill form.

// The HTML form builder uses these items in a later step; until then the
// wasm build has no caller outside these tests.
#![warn(dead_code)]

use crate::input::{AutofillGroup, AutofillHints};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::With;
use bevy::ecs::system::Query;
use bevy::text::EditableText;

/// One editor of an autofill form and the root that carries its hints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct AutofillField {
    pub(super) editor: Entity,
    pub(super) root: Entity,
}

/// The editors that belong to one HTML form, in UI tree order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AutofillForm {
    pub(super) id: Entity,
    pub(super) fields: Vec<AutofillField>,
}

/// The nearest of `entity` and its ancestors that passes `test`.
fn nearest(
    entity: Entity,
    parents: &Query<&ChildOf>,
    test: impl Fn(Entity) -> bool,
) -> Option<Entity> {
    std::iter::once(entity)
        .chain(parents.iter_ancestors(entity))
        .find(|entity| test(*entity))
}

/// The form of `editor`, or `None` if its field has no hints.
///
/// It has all fields with the same nearest [`AutofillGroup`]. A field without
/// a group is a form of its own.
pub(super) fn autofill_form(
    editor: Entity,
    parents: &Query<&ChildOf>,
    children: &Query<&Children>,
    hints: &Query<&AutofillHints>,
    groups: &Query<(), With<AutofillGroup>>,
    editors: &Query<(), With<EditableText>>,
) -> Option<AutofillForm> {
    let field = |editor| {
        let has_hints = |entity| hints.get(entity).is_ok_and(|hints| !hints.0.is_empty());
        let root = nearest(editor, parents, has_hints)?;
        let group = nearest(root, parents, |entity| groups.contains(entity));
        Some((AutofillField { editor, root }, group))
    };
    let (own, group) = field(editor)?;
    let Some(group) = group else {
        return Some(AutofillForm {
            id: own.root,
            fields: vec![own],
        });
    };
    let fields = std::iter::once(group)
        .chain(children.iter_descendants_depth_first(group))
        .filter(|entity| editors.contains(*entity))
        .filter_map(field)
        .filter(|(_, nearest)| *nearest == Some(group))
        .map(|(field, _)| field)
        .collect();
    Some(AutofillForm { id: group, fields })
}

#[cfg(test)]
mod tests {
    use super::{AutofillField, AutofillForm, autofill_form};
    use crate::input::{AutofillGroup, AutofillHint, AutofillHints};
    use bevy::app::App;
    use bevy::ecs::entity::Entity;
    use bevy::ecs::hierarchy::{ChildOf, Children};
    use bevy::ecs::query::With;
    use bevy::text::EditableText;

    fn form(app: &mut App, editor: Entity) -> Option<AutofillForm> {
        let parents = app.world_mut().query::<&ChildOf>();
        let hints = app.world_mut().query::<&AutofillHints>();
        let groups = app.world_mut().query_filtered::<(), With<AutofillGroup>>();
        let editors = app.world_mut().query_filtered::<(), With<EditableText>>();
        let children = app.world_mut().query::<&Children>();
        autofill_form(
            editor,
            &parents.query_manual(app.world()),
            &children.query_manual(app.world()),
            &hints.query_manual(app.world()),
            &groups.query_manual(app.world()),
            &editors.query_manual(app.world()),
        )
    }

    fn editor(app: &mut App, parent: Option<Entity>, hints: Option<AutofillHints>) -> Entity {
        let mut entity = app.world_mut().spawn(EditableText::default());
        if let Some(parent) = parent {
            entity.insert(ChildOf(parent));
        }
        if let Some(hints) = hints {
            entity.insert(hints);
        }
        entity.id()
    }

    fn hints() -> AutofillHints {
        AutofillHints(vec![AutofillHint::Password])
    }

    #[test]
    fn a_group_collects_its_fields_in_tree_order() {
        let mut app = App::new();
        let group = app.world_mut().spawn(AutofillGroup).id();
        let user_wrapper = app.world_mut().spawn(ChildOf(group)).id();
        let user = editor(
            &mut app,
            Some(user_wrapper),
            Some(AutofillHints(vec![AutofillHint::Username])),
        );
        let pass = editor(&mut app, Some(group), Some(hints()));
        let stray = editor(&mut app, Some(group), None);

        assert_eq!(
            form(&mut app, pass),
            Some(AutofillForm {
                id: group,
                fields: vec![
                    AutofillField {
                        editor: user,
                        root: user
                    },
                    AutofillField {
                        editor: pass,
                        root: pass
                    },
                ],
            })
        );
        assert_eq!(form(&mut app, stray), None);
    }

    #[test]
    fn a_nested_group_is_a_form_of_its_own() {
        let mut app = App::new();
        let outer = app.world_mut().spawn(AutofillGroup).id();
        let inner = app.world_mut().spawn((AutofillGroup, ChildOf(outer))).id();
        let user = editor(&mut app, Some(outer), Some(hints()));
        let pass = editor(&mut app, Some(inner), Some(hints()));

        assert_eq!(
            form(&mut app, user),
            Some(AutofillForm {
                id: outer,
                fields: vec![AutofillField {
                    editor: user,
                    root: user
                }],
            })
        );
        assert_eq!(
            form(&mut app, pass),
            Some(AutofillForm {
                id: inner,
                fields: vec![AutofillField {
                    editor: pass,
                    root: pass
                }],
            })
        );
    }

    #[test]
    fn a_field_without_group_uses_its_root() {
        let mut app = App::new();
        let root = app
            .world_mut()
            .spawn(AutofillHints(vec![AutofillHint::Password]))
            .id();
        let own_editor = editor(&mut app, Some(root), None);

        assert_eq!(
            form(&mut app, own_editor),
            Some(AutofillForm {
                id: root,
                fields: vec![AutofillField {
                    editor: own_editor,
                    root
                }],
            })
        );
    }

    #[test]
    fn an_editor_can_be_its_own_root() {
        let mut app = App::new();
        let group = app.world_mut().spawn(AutofillGroup).id();
        let own_root = editor(&mut app, Some(group), Some(hints()));
        let plain = editor(&mut app, Some(group), Some(AutofillHints(Vec::new())));

        assert_eq!(
            form(&mut app, own_root),
            Some(AutofillForm {
                id: group,
                fields: vec![AutofillField {
                    editor: own_root,
                    root: own_root
                }],
            })
        );
        assert_eq!(form(&mut app, plain), None);
    }
}
