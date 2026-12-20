//! WP-28-1/SEM-04-Rest semantics-field tests.
//!
//! References: Flutter `SemanticsProperties`
//! (`packages/flutter/lib/src/semantics/semantics.dart:1750-2139`),
//! `SemanticsFlag` / `SemanticsInputType`
//! (`bin/cache/pkg/sky_engine/lib/ui/semantics.dart:361-604,747-979`),
//! `RenderEditable.describeSemanticsConfiguration`
//! (`rendering/editable.dart:1367-1375`: obscured/multiline forced
//! roles), and the `SemanticsProperties` merge rules
//! (`semantics.dart:4002-4102,7064-7165`, `SemanticsFlags.merge`).
//!
//! Portable fields publish onto the AccessKit node; non-carrier fields
//! stay data-only on the properties. Properties and merge rewrites must
//! keep both, and the WP-25-9 scroll preservation must stay intact.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use accesskit::{Action, Role, Toggled};
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy_a11y::AccessibilityNode;
use bevy_ui_foundation::{
    AttributedString, IntoUiElement, MergeSemantics, ParentElement, ScrollView, Semantics,
    SemanticsInputType, SemanticsProperties, SemanticsSortKey, SemanticsStringAttribute,
};
use common::{children_of, scroll_test_app, spawn_root, test_app};

fn node_of(app: &bevy::app::App, entity: Entity) -> accesskit::Node {
    app.world()
        .get::<AccessibilityNode>(entity)
        .expect("entity has an AccessibilityNode")
        .0
        .clone()
}

#[test]
fn portable_flags_force_roles_and_publish_toggled() {
    // Flutter `isButton` + `hasToggledState`/`isToggled` are
    // independent flags; AccessKit carries button as the role and
    // toggle state on the node (`semantics.dart:1919-1983`).
    let button = SemanticsProperties::new(Role::Unknown)
        .button(true)
        .toggled(true)
        .to_accesskit_node();
    assert_eq!(button.role(), Role::Button);
    assert_eq!(button.toggled(), Some(Toggled::True));
    assert!(button.supports_action(Action::Click));
    assert!(button.supports_action(Action::Focus));

    let off = SemanticsProperties::new(Role::Button)
        .toggled(false)
        .to_accesskit_node();
    assert_eq!(off.toggled(), Some(Toggled::False));

    // Tri-state `checked` still wins when both are set (Flutter treats
    // `checked`/`mixed` and `toggled` as mutually exclusive).
    let checked = SemanticsProperties::new(Role::CheckBox)
        .checked(Toggled::Mixed)
        .toggled(true)
        .to_accesskit_node();
    assert_eq!(checked.toggled(), Some(Toggled::Mixed));

    // Header/image flags force their AccessKit roles.
    let header = SemanticsProperties::new(Role::Unknown)
        .header(true)
        .to_accesskit_node();
    assert_eq!(header.role(), Role::Header);
    let image = SemanticsProperties::new(Role::Unknown)
        .image(true)
        .to_accesskit_node();
    assert_eq!(image.role(), Role::Image);
}

#[test]
fn obscured_forces_password_input_and_masks_the_published_value() {
    // Flutter `isObscured` marks password fields; the value must never
    // leak. Grapheme clusters mask one-for-one with `•` (U+2022, three
    // UTF-8 bytes), matching `FormFieldState::display_text` and
    // `editable_text.dart` word-boundary document semantics.
    let properties = SemanticsProperties::new(Role::TextInput)
        .value("e\u{301}secret")
        .character_lengths(vec![3, 1, 1, 1, 1, 1, 1])
        .obscured(true);
    let node = properties.to_accesskit_node();
    assert_eq!(node.role(), Role::PasswordInput);
    assert_eq!(node.value(), Some("\u{2022}".repeat(7).as_str()));
    assert_ne!(node.value(), Some("e\u{301}secret"));
    assert_eq!(node.character_lengths(), &[3; 7]);
    // Data-side raw value is preserved for hosts/parity drivers.
    assert_eq!(properties.value.as_deref(), Some("e\u{301}secret"));

    // Explicit obscured=false stays a normal text input and emits the
    // raw value; the masked form is only for obscured=true.
    let clear = SemanticsProperties::new(Role::TextInput)
        .value("hunter2")
        .obscured(false)
        .to_accesskit_node();
    assert_eq!(clear.role(), Role::TextInput);
    assert_eq!(clear.value(), Some("hunter2"));

    // Stale raw byte lengths are replaced by the masked geometry rather
    // than publishing a sum that no longer matches the masked value.
    let stale = SemanticsProperties::new(Role::PasswordInput)
        .value("abc")
        .character_lengths(vec![1, 1, 1])
        .obscured(true)
        .to_accesskit_node();
    assert_eq!(stale.character_lengths(), &[3; 3]);
}

#[test]
fn multiline_and_input_type_force_the_matching_text_roles_and_actions() {
    // Flutter `isMultiline` selects a multiline text field; `inputType`
    // mirrors `SemanticsInputType` and drives the platform input role.
    let multiline = SemanticsProperties::new(Role::TextInput)
        .multiline(true)
        .to_accesskit_node();
    assert_eq!(multiline.role(), Role::MultilineTextInput);
    assert!(multiline.supports_action(Action::SetValue));
    assert!(multiline.supports_action(Action::ReplaceSelectedText));
    assert!(multiline.supports_action(Action::SetTextSelection));

    let expected = [
        (SemanticsInputType::Text, Role::TextInput),
        (SemanticsInputType::Url, Role::UrlInput),
        (SemanticsInputType::Phone, Role::PhoneNumberInput),
        (SemanticsInputType::Search, Role::SearchInput),
        (SemanticsInputType::Email, Role::EmailInput),
    ];
    for (input_type, role) in expected {
        assert_eq!(input_type.forced_role(), Some(role));
        let node = SemanticsProperties::new(Role::Unknown)
            .input_type(input_type)
            .to_accesskit_node();
        assert_eq!(node.role(), role, "{input_type:?} role");
        assert!(node.supports_action(Action::Focus), "{input_type:?} focus");
        assert!(node.supports_action(Action::Click), "{input_type:?} click");
        assert!(node.supports_action(Action::SetValue), "{input_type:?} set");
        assert!(
            node.supports_action(Action::ReplaceSelectedText),
            "{input_type:?} replace"
        );
        assert!(node.supports_action(Action::SetTextSelection));
    }

    // None leaves the explicit role untouched.
    let none = SemanticsProperties::new(Role::ComboBox)
        .input_type(SemanticsInputType::None)
        .to_accesskit_node();
    assert_eq!(none.role(), Role::ComboBox);
}

#[test]
fn role_forcing_precedence_is_deterministic() {
    // Documented order: slider > obscured > multiline > input_type >
    // textField > button > header > image > explicit role.
    assert_eq!(
        SemanticsProperties::new(Role::Button)
            .with_slider(true)
            .obscured(true)
            .effective_role(),
        Role::Slider
    );
    assert_eq!(
        SemanticsProperties::new(Role::Button)
            .obscured(true)
            .multiline(true)
            .input_type(SemanticsInputType::Email)
            .with_text_field(true)
            .effective_role(),
        Role::PasswordInput
    );
    assert_eq!(
        SemanticsProperties::new(Role::Button)
            .multiline(true)
            .input_type(SemanticsInputType::Email)
            .with_text_field(true)
            .effective_role(),
        Role::MultilineTextInput
    );
    assert_eq!(
        SemanticsProperties::new(Role::Button)
            .input_type(SemanticsInputType::Email)
            .with_text_field(true)
            .effective_role(),
        Role::EmailInput
    );
    assert_eq!(
        SemanticsProperties::new(Role::Unknown)
            .with_text_field(true)
            .button(true)
            .effective_role(),
        Role::TextInput
    );
    assert_eq!(
        SemanticsProperties::new(Role::Unknown)
            .button(true)
            .header(true)
            .image(true)
            .effective_role(),
        Role::Button
    );
}

#[test]
fn hints_and_identifier_publish_with_documented_fallback_and_clear() {
    // `hint` keeps priority on AccessKit's single state-description
    // carrier; `onTapHint`/`onLongPressHint` fill it when `hint` is
    // unset (documented deviation, AccessKit 0.24 has no per-action
    // hint slot).
    let all = SemanticsProperties::new(Role::Button)
        .hint("result hint")
        .on_tap_hint("open settings")
        .on_long_press_hint("show tooltip")
        .identifier("open-settings");
    let node = all.to_accesskit_node();
    assert_eq!(node.state_description(), Some("result hint"));
    assert_eq!(node.author_id(), Some("open-settings"));

    let tap = SemanticsProperties::new(Role::Button)
        .on_tap_hint("open settings")
        .to_accesskit_node();
    assert_eq!(tap.state_description(), Some("open settings"));
    let long = SemanticsProperties::new(Role::Button)
        .on_long_press_hint("show tooltip")
        .to_accesskit_node();
    assert_eq!(long.state_description(), Some("show tooltip"));

    // Empty strings are dropped like every other textual carrier.
    let empty = SemanticsProperties::new(Role::Button)
        .on_tap_hint("")
        .identifier("")
        .to_accesskit_node();
    assert_eq!(empty.state_description(), None);
    assert_eq!(empty.author_id(), None);
}

#[test]
fn data_only_fields_are_retained_and_never_published() {
    let attributed = AttributedString::new("Count")
        .with_attribute(SemanticsStringAttribute::SpellOut { start: 0, end: 5 });
    let properties = SemanticsProperties::new(Role::Unknown)
        .keyboard_key(true)
        .scopes_route(true)
        .names_route(true)
        .traversal_parent_identifier("portal-parent")
        .traversal_child_identifier("portal-child")
        .sort_key(SemanticsSortKey::named(1.5, "toolbar"))
        .increased_value("11")
        .decreased_value("9")
        .attributed_label(attributed.clone())
        .attributed_value(AttributedString::new("10"))
        .attributed_hint(AttributedString::new("adjust"));
    let node = properties.to_accesskit_node();
    assert_eq!(node.role(), Role::Unknown);
    assert_eq!(node.author_id(), None);
    assert_eq!(node.state_description(), None);
    assert_eq!(node.value(), None);
    assert_eq!(properties.keyboard_key, Some(true));
    assert_eq!(properties.scopes_route, Some(true));
    assert_eq!(properties.names_route, Some(true));
    assert_eq!(
        properties.traversal_parent_identifier.as_deref(),
        Some("portal-parent")
    );
    assert_eq!(
        properties.traversal_child_identifier.as_deref(),
        Some("portal-child")
    );
    assert_eq!(
        properties.sort_key,
        Some(SemanticsSortKey::named(1.5, "toolbar"))
    );
    assert_eq!(properties.increased_value.as_deref(), Some("11"));
    assert_eq!(properties.decreased_value.as_deref(), Some("9"));
    assert_eq!(properties.attributed_label, Some(attributed));
    assert_eq!(
        properties.attributed_value,
        Some(AttributedString::new("10"))
    );
    assert_eq!(
        properties.attributed_hint,
        Some(AttributedString::new("adjust"))
    );
}

#[test]
fn properties_rewrite_keeps_new_fields_and_clears_removed_ones() {
    let mut app = test_app();
    let entity = app
        .world_mut()
        .spawn(
            SemanticsProperties::new(Role::Unknown)
                .label("Save")
                .button(true)
                .toggled(true)
                .on_tap_hint("save the file")
                .identifier("save-button"),
        )
        .id();
    app.update();
    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_eq!(node.0.role(), Role::Button);
    assert_eq!(node.0.toggled(), Some(Toggled::True));
    assert_eq!(node.0.state_description(), Some("save the file"));
    assert_eq!(node.0.author_id(), Some("save-button"));

    // A label-only change rewrites the node from properties; every new
    // field must survive the rebuild.
    app.world_mut()
        .get_mut::<SemanticsProperties>(entity)
        .unwrap()
        .label = Some("Store".to_owned());
    app.update();
    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_eq!(node.0.label(), Some("Store"));
    assert_eq!(node.0.role(), Role::Button);
    assert_eq!(node.0.toggled(), Some(Toggled::True));
    assert_eq!(node.0.state_description(), Some("save the file"));
    assert_eq!(node.0.author_id(), Some("save-button"));

    // Removing the fields clears their AccessKit properties/role.
    {
        let mut properties = app
            .world_mut()
            .get_mut::<SemanticsProperties>(entity)
            .unwrap();
        properties.button = None;
        properties.toggled = None;
        properties.on_tap_hint = None;
        properties.identifier = None;
    }
    app.update();
    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_eq!(node.0.role(), Role::Unknown);
    assert_eq!(node.0.toggled(), None);
    assert_eq!(node.0.state_description(), None);
    assert_eq!(node.0.author_id(), None);
}

#[test]
fn merge_carries_and_preserves_new_fields_across_rewrites() {
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        MergeSemantics::new()
            .properties(
                SemanticsProperties::new(Role::Group)
                    .label("Outer")
                    .on_tap_hint("root tap"),
            )
            .child(Semantics::new(
                SemanticsProperties::new(Role::Unknown)
                    .label("Child")
                    .button(true)
                    .toggled(true)
                    .on_tap_hint("child tap")
                    .on_long_press_hint("child long")
                    .identifier("child-id")
                    .input_type(SemanticsInputType::None),
            )),
    );
    app.update();
    let node = node_of(&app, root);
    assert_eq!(node.label(), Some("Outer\nChild"));
    assert_eq!(node.role(), Role::Button);
    assert_eq!(node.toggled(), Some(Toggled::True));
    assert_eq!(node.author_id(), Some("child-id"), "identifier merges");
    assert_eq!(
        node.state_description(),
        Some("root tap"),
        "first action hint wins"
    );

    // A root-properties rewrite re-derives the same merged fields.
    app.world_mut()
        .get_mut::<SemanticsProperties>(root)
        .unwrap()
        .label = Some("Renamed".to_owned());
    app.update();
    let node = node_of(&app, root);
    assert_eq!(node.label(), Some("Renamed\nChild"));
    assert_eq!(node.role(), Role::Button);
    assert_eq!(node.toggled(), Some(Toggled::True));
    assert_eq!(node.author_id(), Some("child-id"));
    assert_eq!(node.state_description(), Some("root tap"));

    // Clearing the root tap hint exposes the child's tap hint, and
    // clearing that too exposes the merged long-press hint on the
    // single state-description carrier.
    {
        let mut root_properties = app
            .world_mut()
            .get_mut::<SemanticsProperties>(root)
            .unwrap();
        root_properties.on_tap_hint = None;
    }
    app.update();
    let node = node_of(&app, root);
    assert_eq!(node.state_description(), Some("child tap"));
    let child = children_of(&app, root)[0];
    app.world_mut()
        .get_mut::<SemanticsProperties>(child)
        .unwrap()
        .on_tap_hint = None;
    app.update();
    let node = node_of(&app, root);
    assert_eq!(node.state_description(), Some("child long"));
}

#[test]
fn merge_propagates_obscured_role_and_masks_the_merged_value() {
    // Flutter merges flags and keeps the first non-empty attributed
    // value; the merged root must publish the obscured role and the
    // masked text, never the child's raw value.
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        MergeSemantics::new()
            .properties(SemanticsProperties::new(Role::Group))
            .child(Semantics::new(
                SemanticsProperties::new(Role::TextInput)
                    .label("Password")
                    .value("hunter2")
                    .obscured(true),
            )),
    );
    app.update();
    let node = node_of(&app, root);
    assert_eq!(node.role(), Role::PasswordInput);
    assert_eq!(node.value(), Some("\u{2022}".repeat(7).as_str()));
    assert!(!node.value().unwrap_or_default().contains("hunter2"));
}

#[test]
fn identifier_forces_a_boundary_even_with_container_false() {
    // Flutter: "Setting SemanticsProperties.identifier also implicitly
    // introduces a new node, even if container is false"
    // (`basic.dart:4284-4287`, `rendering/object.dart:4928`).
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        Semantics::new(SemanticsProperties::new(Role::Group).label("Parent"))
            .container(true)
            .child(
                Semantics::new(
                    SemanticsProperties::new(Role::Button)
                        .label("Icon")
                        .identifier("icon-id"),
                )
                .container(false),
            ),
    );
    app.update();
    let children = children_of(&app, root);
    assert_eq!(children.len(), 1);
    let child = children[0];
    let parent_node = node_of(&app, root);
    let child_node = node_of(&app, child);
    assert_eq!(
        parent_node.label(),
        Some("Parent"),
        "identified annotation does not merge upward"
    );
    assert!(
        !child_node.is_hidden(),
        "identified annotation keeps its node"
    );
    assert_eq!(child_node.author_id(), Some("icon-id"));
    assert_eq!(child_node.label(), Some("Icon"));
}

#[test]
fn scroll_props_and_new_semantics_fields_survive_both_rewrites() {
    // WP-25-9 must stay intact: a scroll root carrying the new
    // semantics fields keeps its scroll extents/actions across the
    // properties rewrite.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    app.world_mut().entity_mut(root).insert(
        SemanticsProperties::new(Role::ScrollView)
            .label("List")
            .button(false)
            .identifier("scroll-list"),
    );
    app.update();
    let node = node_of(&app, root);
    assert_eq!(node.label(), Some("List"));
    assert_eq!(node.author_id(), Some("scroll-list"));
    assert_eq!(node.scroll_y_max(), Some(800.0));
    assert!(node.supports_action(Action::SetScrollOffset));
    assert!(node.supports_action(Action::ScrollDown));

    app.world_mut()
        .get_mut::<SemanticsProperties>(root)
        .unwrap()
        .label = Some("Renamed".to_owned());
    app.update();
    let node = node_of(&app, root);
    assert_eq!(node.label(), Some("Renamed"));
    assert_eq!(node.author_id(), Some("scroll-list"));
    assert_eq!(node.scroll_y_max(), Some(800.0));
    assert!(node.supports_action(Action::SetScrollOffset));
    assert!(node.supports_action(Action::ScrollDown));
}
