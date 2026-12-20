//! Forms tests, split from `containment`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::text::{FontSize, FontWeight, TextColor, TextFont};
use bevy::ui::{Node, Val};

use bevy_ui_cupertino::components::containment::{
    CupertinoFormRow, CupertinoFormRowRoot, CupertinoFormRowText, CupertinoFormRowTextRole,
    CupertinoFormSection, CupertinoFormSectionRow, CupertinoFormSectionRows, CupertinoHairline,
    FORM_ROW_ERROR_FONT_WEIGHT, FORM_ROW_PADDING_END_DP, FORM_ROW_PADDING_START_DP,
    FORM_ROW_PADDING_VERTICAL_DP, LIST_SECTION_INSET_GROUPED_MARGIN_DP,
    LIST_SECTION_INSET_GROUPED_RADIUS_DP, hairline_thickness_dp,
};
use bevy_ui_cupertino::components::content::CupertinoWidgetContent;
use bevy_ui_cupertino::components::text_inputs::{CupertinoTextField, CupertinoTextFormFieldRow};
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

use super::common::{
    containment_test_app, descendants, descendants_with, find_descendant_with, text_content, theme,
};
use super::spawn_in_root;

// ---------------------------------------------------------------------------
// Forms
// ---------------------------------------------------------------------------

#[test]
fn form_row_parts_and_error_text() {
    let mut app = containment_test_app();
    let row = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoFormRow::new("Value")
            .prefix("Name")
            .helper("Hint")
            .error("Required")
            .child_min_height(34.0)
            .spawn(commands, parent, theme)
    });
    let theme = theme(&app);

    assert!(app.world().get::<CupertinoFormRowRoot>(row).is_some());
    let node = app.world().get::<Node>(row).unwrap();
    assert_eq!(node.padding.left, Val::Px(FORM_ROW_PADDING_START_DP));
    assert_eq!(node.padding.right, Val::Px(FORM_ROW_PADDING_END_DP));
    assert_eq!(node.padding.top, Val::Px(FORM_ROW_PADDING_VERTICAL_DP));
    assert!(CupertinoFormRow::new("x").child_slot_min_height().abs() < f32::EPSILON);

    let texts = descendants_with::<CupertinoFormRowText>(&app, row);
    let roles: Vec<_> = texts
        .iter()
        .map(|entity| {
            app.world()
                .get::<CupertinoFormRowText>(*entity)
                .unwrap()
                .role
        })
        .collect();
    assert!(roles.contains(&CupertinoFormRowTextRole::Prefix));
    assert!(roles.contains(&CupertinoFormRowTextRole::Child));
    assert!(roles.contains(&CupertinoFormRowTextRole::Helper));
    assert!(roles.contains(&CupertinoFormRowTextRole::Error));

    // The child slot reserves the requested text-field height.
    let child = texts
        .iter()
        .copied()
        .find(|entity| {
            app.world()
                .get::<CupertinoFormRowText>(*entity)
                .unwrap()
                .role
                == CupertinoFormRowTextRole::Child
        })
        .unwrap();
    let child_slot = app.world().get::<ChildOf>(child).unwrap().parent();
    assert_eq!(
        app.world().get::<Node>(child_slot).unwrap().min_height,
        Val::Px(34.0)
    );

    let error = texts
        .iter()
        .copied()
        .find(|entity| {
            app.world()
                .get::<CupertinoFormRowText>(*entity)
                .unwrap()
                .role
                == CupertinoFormRowTextRole::Error
        })
        .unwrap();
    assert_eq!(
        app.world().get::<TextFont>(error).unwrap().weight,
        FontWeight(FORM_ROW_ERROR_FONT_WEIGHT)
    );
    assert_eq!(
        app.world().get::<TextColor>(error).unwrap().0,
        theme.resolved_color(&CupertinoColors::DESTRUCTIVE_RED)
    );
    assert_eq!(text_content(&app, error).unwrap_or_default(), "Required");
    assert!(CupertinoFormRow::new("x").error("e").has_error());
}

#[test]
fn form_section_variants() {
    let mut app = containment_test_app();
    let base = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoFormSection::new()
            .header("Header")
            .row(CupertinoFormRow::new("One"))
            .row(CupertinoFormRow::new("Two"))
            .spawn(commands, parent, theme)
    });
    let inset = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoFormSection::inset_grouped()
            .row(CupertinoFormRow::new("One"))
            .spawn(commands, parent, theme)
    });

    let base_group = find_descendant_with::<CupertinoFormSectionRows>(&app, base).unwrap();
    let inset_group = find_descendant_with::<CupertinoFormSectionRows>(&app, inset).unwrap();
    assert_eq!(
        app.world()
            .get::<Node>(base_group)
            .unwrap()
            .border_radius
            .top_left
            .x,
        Val::Px(0.0)
    );
    assert_eq!(
        app.world()
            .get::<Node>(inset_group)
            .unwrap()
            .border_radius
            .top_left
            .x,
        Val::Px(LIST_SECTION_INSET_GROUPED_RADIUS_DP)
    );

    let margin = CupertinoFormSection::inset_grouped().resolved_margin();
    assert_eq!(margin.left, Val::Px(LIST_SECTION_INSET_GROUPED_MARGIN_DP));
    assert_eq!(margin.bottom, Val::Px(10.0));
    // Flutter's `CupertinoFormSection` defaults its margin to zero; only the
    // inset-grouped constructor pads the rows.
    let base_margin = CupertinoFormSection::new().resolved_margin();
    assert_eq!(base_margin.top, Val::ZERO);
    assert_eq!(base_margin.bottom, Val::ZERO);

    assert_eq!(descendants_with::<CupertinoHairline>(&app, base).len(), 3);
    assert_eq!(
        descendants_with::<CupertinoHairline>(&app, inset),
        Vec::<Entity>::new()
    );
}

#[test]
fn form_section_labels_keep_list_section_margins() {
    let mut app = containment_test_app();
    let inset = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoFormSection::inset_grouped()
            .header("Header")
            .footer("Footer")
            .row(CupertinoFormRow::new("One"))
            .spawn(commands, parent, theme)
    });
    let base = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoFormSection::new()
            .header("Header")
            .footer("Footer")
            .row(CupertinoFormRow::new("One"))
            .spawn(commands, parent, theme)
    });

    // Returns the padding of the wrapper around the label with `content`.
    let label_padding = |app: &App, section: Entity, content: &str| {
        let text = descendants(app, section)
            .into_iter()
            .find(|entity| text_content(app, *entity).unwrap_or_default() == content)
            .expect("label text");
        let wrapper = app.world().get::<ChildOf>(text).unwrap().parent();
        app.world().get::<Node>(wrapper).unwrap().padding
    };

    let header = label_padding(&app, inset, "Header");
    assert_eq!(header.left, Val::Px(20.0));
    assert_eq!(header.top, Val::Px(16.0));
    assert_eq!(header.bottom, Val::Px(6.0));
    let footer = label_padding(&app, inset, "Footer");
    assert_eq!(footer.top, Val::ZERO);
    assert_eq!(footer.bottom, Val::Px(10.0));

    let header = label_padding(&app, base, "Header");
    assert_eq!(header.top, Val::ZERO);
    assert_eq!(header.bottom, Val::Px(6.0));
    let footer = label_padding(&app, base, "Footer");
    assert_eq!(footer.bottom, Val::ZERO);
}

fn required_validator(value: &str) -> Option<String> {
    if value.is_empty() {
        Some("Required".to_owned())
    } else {
        None
    }
}

#[test]
fn form_row_validator_fn_sets_error_state_and_default_has_no_min_height() {
    // Pure resolution: validator verdict drives the error state.
    let invalid = CupertinoFormRow::new("").validator(required_validator);
    assert!(invalid.is_invalid());
    assert_eq!(invalid.resolved_error().as_deref(), Some("Required"));
    let valid = CupertinoFormRow::new("x").validator(required_validator);
    assert!(!valid.is_invalid());
    // Explicit error wins over the validator.
    let explicit = CupertinoFormRow::new("x")
        .validator(required_validator)
        .error("Explicit");
    assert_eq!(explicit.resolved_error().as_deref(), Some("Explicit"));
    // No invented minimum height by default (Flutter form rows have none).
    assert_eq!(CupertinoFormRow::new("x").child_slot_min_height(), 0.0);

    // Spawned: the validator's message renders as the error text.
    let mut app = containment_test_app();
    let row = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoFormRow::new("")
            .validator(required_validator)
            .spawn(commands, parent, theme)
    });
    let error_text = descendants_with::<CupertinoFormRowText>(&app, row)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<CupertinoFormRowText>(*entity)
                .is_some_and(|text| text.role == CupertinoFormRowTextRole::Error)
        })
        .expect("validator error text");
    assert_eq!(text_content(&app, error_text).as_deref(), Some("Required"));
}

#[test]
fn form_row_error_style_inherits_theme_text_size() {
    let mut app = containment_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_theme
        .text
        .font_size = 22.0;
    let row = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoFormRow::new("Value")
            .error("Bad")
            .spawn(commands, parent, theme)
    });
    let error_text = descendants_with::<CupertinoFormRowText>(&app, row)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<CupertinoFormRowText>(*entity)
                .is_some_and(|text| text.role == CupertinoFormRowTextRole::Error)
        })
        .expect("error text");
    assert_eq!(
        app.world().get::<TextFont>(error_text).unwrap().font_size,
        FontSize::Px(22.0),
        "error inherits the (scaled) theme text size, not a fixed 13 pt"
    );
    assert_eq!(
        app.world().get::<TextFont>(error_text).unwrap().weight,
        FontWeight(FORM_ROW_ERROR_FONT_WEIGHT)
    );
}

#[test]
fn form_section_mixed_rows_spawn_identical_row_geometry() {
    // WP-11/C46: a section mixes plain form rows and
    // text-form-field rows (Flutter `form_section.dart:40-45`:
    // both are `CupertinoFormRow`s), and both spawn the same
    // 20/6/6/6 row padding.
    let mut app = containment_test_app();
    let section = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoFormSection::inset_grouped()
            .row(CupertinoFormRow::new("Plain").prefix("Name"))
            .text_row(
                CupertinoTextFormFieldRow::new("Email")
                    .text_field(CupertinoTextField::borderless().placeholder("you@example.com")),
            )
            .section_row(CupertinoFormSectionRow::from(CupertinoFormRow::new(
                "Third",
            )))
            .spawn(commands, parent, theme)
    });

    let roots = descendants_with::<CupertinoFormRowRoot>(&app, section);
    assert_eq!(roots.len(), 3, "all three rows are form-row roots");
    for root in &roots {
        let node = app.world().get::<Node>(*root).unwrap();
        assert_eq!(node.padding.left, Val::Px(FORM_ROW_PADDING_START_DP));
        assert_eq!(node.padding.right, Val::Px(FORM_ROW_PADDING_END_DP));
        assert_eq!(node.padding.top, Val::Px(FORM_ROW_PADDING_VERTICAL_DP));
        assert_eq!(node.padding.bottom, Val::Px(FORM_ROW_PADDING_VERTICAL_DP));
    }
    // The text-field row's field landed inside its form-row root.
    assert!(
        descendants_with::<bevy_ui_cupertino::CupertinoTextFieldState>(&app, roots[1]).len() == 1,
        "text field subtree lives under the second row root"
    );
}

#[test]
fn form_row_validator_closure_captures_and_entity_slots_spawn() {
    // WP-11/C59: validators are `Arc<dyn Fn>` closures (capturing
    // state works), preset ids stay available, and the
    // prefix/child slots accept entity/content subtrees.
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let invalid = CupertinoFormRow::new("x").validator(move |value: &str| {
        counter.fetch_add(1, Ordering::SeqCst);
        if value == "ok" {
            None
        } else {
            Some("bad".to_owned())
        }
    });
    assert_eq!(invalid.resolved_error().as_deref(), Some("bad"));
    assert!(calls.load(Ordering::SeqCst) >= 1);
    let valid = CupertinoFormRow::new("ok").validator(|value: &str| {
        if value == "ok" {
            None
        } else {
            Some("bad".to_owned())
        }
    });
    assert!(!valid.is_invalid());

    // Preset ids route through the same closure slot.
    let preset = CupertinoFormRow::new("")
        .validator_id(bevy_ui_cupertino::components::text_inputs::CupertinoValidatorId::Required);
    assert_eq!(preset.resolved_error().as_deref(), Some("Required"));

    let mut app = containment_test_app();
    let mut prefix_entity: Option<Entity> = None;
    let mut child_entity: Option<Entity> = None;
    let row = spawn_in_root(&mut app, |commands, parent, theme| {
        let prefix = commands.spawn(Node::default()).id();
        let child = commands.spawn(Node::default()).id();
        prefix_entity = Some(prefix);
        child_entity = Some(child);
        CupertinoFormRow::new("ignored")
            .prefix_entity(prefix)
            .child_content(CupertinoWidgetContent::entity(child))
            .spawn(commands, parent, theme)
    });
    let prefix_entity = prefix_entity.expect("prefix entity");
    let child_entity = child_entity.expect("child entity");
    let prefix_parent = app.world().get::<ChildOf>(prefix_entity).unwrap().parent();
    assert_eq!(
        app.world().get::<ChildOf>(prefix_parent).unwrap().parent(),
        row,
        "prefix entity sits in the row's inner row"
    );
    let child_parent = app.world().get::<ChildOf>(child_entity).unwrap().parent();
    // The child slot is end-aligned (`FlexEnd`) in LTR.
    assert_eq!(
        app.world()
            .get::<Node>(child_parent)
            .unwrap()
            .justify_content,
        bevy::ui::JustifyContent::FlexEnd
    );
}

#[test]
fn inset_hairline_spans_container_minus_inset_with_physical_thickness() {
    // WP-11/C48 + re-audit C-50: an inset divider is auto-width
    // stretched to `100% − inset` (no right-edge overflow), and a
    // one-physical-pixel rule at DPR 3 is 1/3 dp unclamped.
    let mut app = containment_test_app();
    let section = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoFormSection::new()
            .row(CupertinoFormRow::new("One"))
            .row(CupertinoFormRow::new("Two"))
            .spawn(commands, parent, theme)
    });
    let divider = descendants_with::<CupertinoHairline>(&app, section)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<CupertinoHairline>(*entity)
                .is_some_and(|hairline| !hairline.full_width)
        })
        .expect("inset divider");
    let node = app.world().get::<Node>(divider).unwrap();
    assert_eq!(node.width, Val::Auto);
    assert_eq!(node.align_self, bevy::ui::AlignSelf::Stretch);
    assert_eq!(node.margin.left, Val::Px(20.0));
    assert!((hairline_thickness_dp(1.0, true, 1.0 / 3.0) - 1.0 / 3.0).abs() < 1e-6);
}
