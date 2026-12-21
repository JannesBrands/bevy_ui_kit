//! Shared-fix regression tests for the cupertino text-inputs handoff
//! (T01-1 suffix symmetry, glyph-prefix visibility, plain-prefix guard,
//! and the T03-1/X10-F1 section header wrap).
//!
//! The primary handoff expectations live in
//! `audit_cupertino_pickers_text_inputs.rs`
//! (`audit_t01_person_prefix_glyph_is_an_icon`,
//! `audit_t03_form_section_footer_text_can_wrap`) and in
//! `widget_samples`' `audit_cupertino_containment.rs`
//! (`x10_inset_footer_wraps_inside_section`); this file pins the
//! adjacent behaviours those fixes must not break.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

use bevy::app::App;
use bevy::asset::Handle;
use bevy::ecs::entity::Entity;
use bevy::text::{Font, FontSource, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{Display, Node, Val};

use bevy_ui_cupertino::components::containment::CupertinoFormSection;
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoOverlayVisibilityMode, CupertinoTextField, CupertinoTextFieldState,
};
use bevy_ui_cupertino::{CupertinoIcon, CupertinoIconFontOverride, CupertinoIconGlyph};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;
use common::{containment_test_app, descendants, root, text_inputs_test_app, theme};

fn text_entity_with(app: &App, root_entity: Entity, expected: &str) -> Entity {
    descendants(app, root_entity)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Text>(*child)
                .is_some_and(|text| text.0 == expected)
        })
        .unwrap_or_else(|| panic!("text {expected:?} present under root"))
}

#[test]
fn audit_shared_suffix_glyph_string_is_an_icon_and_uses_icon_font() {
    let mut app = text_inputs_test_app();
    let handle: Handle<Font> = Handle::default();
    app.insert_resource(CupertinoIconFontOverride(handle.clone()));
    let parent = root(&mut app);
    let theme = theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        CupertinoTextField::new()
            .placeholder("Type something")
            .suffix(CupertinoIcon::Lock.glyph())
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let suffix = text_entity_with(&app, entity, CupertinoIcon::Lock.glyph());
    assert_eq!(
        app.world().get::<CupertinoIconGlyph>(suffix).copied(),
        Some(CupertinoIconGlyph(CupertinoIcon::Lock)),
        "a PUA lock-glyph suffix must be spawned as a marked icon (suffix \
         symmetry of audit T01-1)"
    );
    let font = app.world().get::<TextFont>(suffix).expect("suffix font");
    assert_eq!(
        font.font,
        FontSource::Handle(handle),
        "the lock suffix must paint in the Cupertino icon font"
    );
}

#[test]
fn audit_shared_glyph_prefix_visibility_follows_editing_state() {
    let mut app = text_inputs_test_app();
    let handle: Handle<Font> = Handle::default();
    app.insert_resource(CupertinoIconFontOverride(handle.clone()));
    let parent = root(&mut app);
    let theme = theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        CupertinoTextField::new()
            .placeholder("Type something")
            .prefix(CupertinoIcon::Person.glyph())
            .prefix_mode(CupertinoOverlayVisibilityMode::WhileEditing)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let prefix = text_entity_with(&app, entity, CupertinoIcon::Person.glyph());
    assert_eq!(
        app.world()
            .get::<Node>(prefix)
            .expect("prefix node")
            .display,
        Display::None,
        "a WhileEditing glyph prefix hides while the field is empty"
    );

    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(entity)
        .expect("field state")
        .set_value("Jane");
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .get::<Node>(prefix)
            .expect("prefix node")
            .display,
        Display::Flex,
        "a WhileEditing glyph prefix appears once the field has text; \
         marking it as an icon must not freeze its visibility"
    );

    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(entity)
        .expect("field state")
        .set_value("");
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .get::<Node>(prefix)
            .expect("prefix node")
            .display,
        Display::None,
        "a WhileEditing glyph prefix hides again when the text is cleared"
    );
}

#[test]
fn audit_shared_prefix_and_suffix_icon_api_mark_glyphs() {
    let mut app = text_inputs_test_app();
    let handle: Handle<Font> = Handle::default();
    app.insert_resource(CupertinoIconFontOverride(handle.clone()));
    let parent = root(&mut app);
    let theme = theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        CupertinoTextField::new()
            .placeholder("Type something")
            .prefix_icon(CupertinoIcon::Person)
            .suffix_icon(CupertinoIcon::Lock)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let prefix = text_entity_with(&app, entity, CupertinoIcon::Person.glyph());
    assert_eq!(
        app.world().get::<CupertinoIconGlyph>(prefix).copied(),
        Some(CupertinoIconGlyph(CupertinoIcon::Person)),
        "prefix_icon(Person) must spawn a marked icon glyph"
    );
    let suffix = text_entity_with(&app, entity, CupertinoIcon::Lock.glyph());
    assert_eq!(
        app.world().get::<CupertinoIconGlyph>(suffix).copied(),
        Some(CupertinoIconGlyph(CupertinoIcon::Lock)),
        "suffix_icon(Lock) must spawn a marked icon glyph"
    );
}

#[test]
fn audit_shared_plain_text_prefix_stays_unmarked() {
    let mut app = text_inputs_test_app();
    let handle: Handle<Font> = Handle::default();
    app.insert_resource(CupertinoIconFontOverride(handle.clone()));
    let parent = root(&mut app);
    let theme = theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        CupertinoTextField::new()
            .placeholder("Amount")
            .prefix("USD")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let prefix = text_entity_with(&app, entity, "USD");
    assert_eq!(
        app.world().get::<CupertinoIconGlyph>(prefix),
        None,
        "ordinary prefix text must not be marked as an icon glyph"
    );
    // No font-source assertion here: in this harness the ambient font
    // source and `Handle::default()` coincide, so only the marker
    // distinguishes an icon glyph from ordinary text.
    let _ = handle;
}

#[test]
fn audit_shared_form_section_header_text_can_wrap() {
    let mut app = containment_test_app();
    let header = "Create your account, then review every field carefully \
                  before submitting the form for validation";
    let parent = root(&mut app);
    let theme = theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        CupertinoFormSection::inset_grouped()
            .header(header)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let header_entity = descendants(&app, entity)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Text>(*child)
                .is_some_and(|text| text.0.contains("submitting the form"))
        })
        .expect("header text");
    let node = app.world().get::<Node>(header_entity).expect("header node");
    assert!(
        node.width == Val::Percent(100.0) || node.flex_shrink > 0.0,
        "header text needs a bounded width or shrink allowance to wrap \
         inside the section (flex_shrink={}, width={:?}) — \
         header symmetry of audit T03-1/X10-F1",
        node.flex_shrink,
        node.width,
    );
}
