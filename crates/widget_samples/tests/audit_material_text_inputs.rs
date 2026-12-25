//! Audit regression tests for batch 25 (Material text inputs, MD3-T01..T05).
//!
//! Each test spawns one sample route headlessly (no window/GPU) through
//! the public `widget_samples::samples::spawn` dispatch and asserts the
//! sample-side expectations from the audit report: single-line action
//! buttons (B25-06/11/12/15), honest captions (B25-03), no plain-text
//! "Password" form field (B25-07), a stage that reserves the pinned
//! search panel height (B25-09), leading search icons (B25-10), equal
//! autocomplete cell widths (B25-13), doc/caption prefix consistency
//! (B25-14), and shrink-wrapped standalone selection toolbars (B25-16).
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::expect_used,
    clippy::float_cmp,
    clippy::manual_let_else,
    clippy::panic
)]

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::prelude::*;
use bevy::text::{LineBreak, TextLayout};
use bevy::time::TimeUpdateStrategy;
use bevy::ui::widget::Text;
use bevy_ui_material::components::text_inputs::{Md3AutocompleteState, Md3SearchState};
use bevy_ui_material::{Md3IconId, Md3Plugin, Md3Theme, material_symbol_glyph};
use widget_samples::runtime::{SampleContext, SampleEnv};

/// Builds a headless app, spawns `route` under a fixed-size root, and
/// runs a few frames so queued commands and the first syncs settle.
/// Returns the app and the sample root entity.
fn spawn_sample(route: &str) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(bevy::camera::visibility::VisibilityPlugin);
    app.insert_resource(Assets::<Mesh>::default());
    app.insert_resource(Assets::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>::default());
    app.add_plugins(Md3Plugin);
    app.insert_resource(Md3Theme::default());
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));

    let root = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(960.0),
            height: Val::Px(1400.0),
            flex_direction: FlexDirection::Column,
            ..default()
        })
        .id();
    let theme = Md3Theme::default();
    #[cfg(feature = "runtime-cupertino")]
    let cupertino_theme = bevy_ui_cupertino::CupertinoThemeData::default();
    let env = SampleEnv::default();
    {
        let mut commands = app.world_mut().commands();
        let mut cx = SampleContext {
            commands: &mut commands,
            parent: root,
            env: &env,
            #[cfg(feature = "runtime-material")]
            md3_theme: &theme,
            #[cfg(feature = "runtime-cupertino")]
            cupertino_theme: &cupertino_theme,
        };
        assert!(
            widget_samples::samples::spawn(route, &mut cx),
            "route {route} must spawn"
        );
    }
    app.world_mut().flush();
    for _ in 0..3 {
        app.update();
    }
    (app, root)
}

/// Every descendant of the sample root in depth-first order.
fn descendants(app: &App, root: Entity) -> Vec<Entity> {
    let world = app.world();
    let mut collected = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        let Some(list) = world.entity(entity).get::<Children>() else {
            continue;
        };
        for child in list.iter() {
            collected.push(child);
            stack.push(child);
        }
    }
    collected
}

/// Entities whose `Text` component holds exactly `content`.
fn entities_with_text(app: &App, root: Entity, content: &str) -> Vec<Entity> {
    descendants(app, root)
        .into_iter()
        .filter(|entity| {
            app.world()
                .entity(*entity)
                .get::<Text>()
                .is_some_and(|text| text.0 == content)
        })
        .collect()
}

/// Ancestor chain of `entity` from its parent upwards.
fn ancestors(app: &App, entity: Entity) -> Vec<Entity> {
    let world = app.world();
    let mut chain = Vec::new();
    let mut current = world.entity(entity).get::<ChildOf>().map(ChildOf::parent);
    while let Some(parent) = current {
        chain.push(parent);
        current = world.entity(parent).get::<ChildOf>().map(ChildOf::parent);
    }
    chain
}

/// The direct child of the wrapping row that contains `entity` (the
/// button root returned by `helpers::action_button`).
fn row_child(app: &App, entity: Entity) -> Entity {
    let mut current = entity;
    loop {
        let parent = ancestors(app, current)
            .first()
            .copied()
            .expect("entity must have a parent");
        let parent_node = app
            .world()
            .entity(parent)
            .get::<Node>()
            .cloned()
            .unwrap_or_default();
        if parent_node.flex_direction == FlexDirection::Row
            && parent_node.flex_wrap == FlexWrap::Wrap
        {
            return current;
        }
        current = parent;
    }
}

fn px(value: Val) -> f32 {
    match value {
        Val::Px(px) => px,
        other => panic!("expected a pixel length, got {other:?}"),
    }
}

/// B25-06 / B25-11 / B25-12 / B25-15 (Medium): the sample action buttons
/// are single-line pills; their labels must not wrap word-by-word and
/// neither the button root nor the label may shrink in the controls row.
#[test]
fn b25_action_buttons_keep_labels_on_one_line() {
    let cases: &[(&str, &[&str])] = &[
        (
            "material-md3textformfield",
            &[
                "Fill valid values",
                "Fill invalid values",
                "Clear validated fields",
            ],
        ),
        (
            "material-md3search",
            &["Open view", "Close view", "Query \"button\""],
        ),
        (
            "material-md3autocomplete",
            &["Clear framework field", "Write \"Apricot\" to fruit"],
        ),
        (
            "material-text-selection-toolbar",
            &["Select first word", "Collapse selection"],
        ),
    ];

    for (route, labels) in cases {
        let (app, root) = spawn_sample(route);
        for label in *labels {
            let text_entities = entities_with_text(&app, root, label);
            assert_eq!(
                text_entities.len(),
                1,
                "{route}: expected exactly one label {label:?}, got {}",
                text_entities.len()
            );
            let text_entity = text_entities[0];

            let linebreak = app
                .world()
                .entity(text_entity)
                .get::<TextLayout>()
                .map(|layout| layout.linebreak);
            assert_eq!(
                linebreak,
                Some(LineBreak::NoWrap),
                "{route}/{label}: the button label must be NoWrap so it cannot \
                 stack one word per line (B25-06/11/12/15)"
            );

            let label_node = app
                .world()
                .entity(text_entity)
                .get::<Node>()
                .expect("label node");
            assert_eq!(
                label_node.flex_shrink, 0.0,
                "{route}/{label}: the button label must not shrink (flex_shrink 0)"
            );

            let button_root = row_child(&app, text_entity);
            let root_node = app
                .world()
                .entity(button_root)
                .get::<Node>()
                .expect("button root node");
            assert_eq!(
                root_node.flex_shrink, 0.0,
                "{route}/{label}: the button root must not shrink in the controls \
                 row (flex_shrink 0), got {}",
                root_node.flex_shrink
            );
        }
    }
}

/// B25-03 (Low): the outlined field's caption must disclose that the
/// placeholder only reveals on focus (it is hidden in the resting,
/// unfocused state shown by default).
#[test]
fn b25_03_outlined_caption_discloses_placeholder_reveal() {
    let (app, root) = spawn_sample("material-md3textfield");
    assert_eq!(
        entities_with_text(&app, root, "Outlined · placeholder reveals on focus").len(),
        1,
        "B25-03: the caption must say the placeholder reveals on focus"
    );
    assert!(
        entities_with_text(&app, root, "Outlined · placeholder and supporting text").is_empty(),
        "B25-03: the old caption promised a statically visible placeholder"
    );
}

/// B25-07 (Low): the form-field sample must not present a plain-text
/// field under the label "Password" (the wrapper has no obscure option).
#[test]
fn b25_07_form_field_sample_has_no_plain_text_password_field() {
    let (app, root) = spawn_sample("material-md3textformfield");
    assert!(
        entities_with_text(&app, root, "Password").is_empty(),
        "B25-07: no field may be labelled \"Password\" while shown in plain text"
    );
    assert_eq!(
        entities_with_text(
            &app,
            root,
            "Access code · needs at least 8 characters (plain text: form-field wrapper has no obscure option)"
        )
        .len(),
        1,
        "B25-07: the length-validated field is presented neutrally as an access code"
    );
    assert_eq!(
        entities_with_text(&app, root, "Access code").len(),
        1,
        "B25-07: the field label itself is the neutral \"Access code\""
    );
}

/// B25-09 (Medium): the pinned-search stage must reserve enough height
/// for caption + bar + the 190 dp panel instead of overflowing its frame.
#[test]
fn b25_09_pinned_search_stage_reserves_the_panel_height() {
    let (app, root) = spawn_sample("material-md3search");

    // Budget inputs from the spawned pinned searches themselves.
    let pinned_max_panel = descendants(&app, root)
        .into_iter()
        .filter_map(|entity| {
            app.world()
                .entity(entity)
                .get::<Md3SearchState>()
                .filter(|state| state.expanded)
                .map(|state| state.panel_max_height_dp)
        })
        .fold(0.0_f32, f32::max);
    assert_eq!(
        pinned_max_panel, 190.0,
        "precondition: the pinned panels allow up to 190 dp"
    );

    // The stage: node with a fixed px height, 1 dp border, 12 dp padding
    // and 12 dp radius (helpers::stage).
    let stage_height = descendants(&app, root)
        .into_iter()
        .filter_map(|entity| {
            let node = app.world().entity(entity).get::<Node>()?;
            let height = match node.height {
                Val::Px(height) => height,
                _ => return None,
            };
            let radius = px(node.border_radius.top_left.x);
            (radius == 12.0 && px(node.padding.top) == 12.0 && px(node.border.top) == 1.0)
                .then_some(height)
        })
        .filter(|height| *height > 100.0)
        .fold(0.0_f32, f32::max);
    assert!(stage_height > 0.0, "the pinned-search stage must exist");

    // Budget: 2*12 padding + 2*1 border + ~16 caption + 6 cell gap
    // + 56 dp bar minimum + the panel maximum.
    let required = 24.0 + 2.0 + 16.0 + 6.0 + 56.0 + pinned_max_panel;
    assert!(
        stage_height >= required,
        "B25-09: the stage ({stage_height} dp) must fit caption + bar + panel \
         (>= {required} dp) instead of letting the panel overflow the frame"
    );
}

/// B25-10 (Low): every search bar in the sample carries the typical
/// leading search icon in its leading slot.
#[test]
fn b25_10_search_bars_have_a_leading_search_icon() {
    let (app, root) = spawn_sample("material-md3search");
    let glyph = material_symbol_glyph(&Md3IconId::Search).to_owned();
    let searches: Vec<Entity> = descendants(&app, root)
        .into_iter()
        .filter(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3SearchState>()
                .is_some()
        })
        .collect();
    assert_eq!(searches.len(), 5, "the sample shows five search bars");
    for search in searches {
        let has_icon = descendants(&app, search).iter().any(|descendant| {
            app.world()
                .entity(*descendant)
                .get::<Text>()
                .is_some_and(|text| text.0 == glyph)
        });
        assert!(
            has_icon,
            "B25-10: search bar {search:?} must contain the leading search icon glyph"
        );
    }
}

/// B25-13 (Low): the three autocomplete cells share one row of equal
/// widths instead of the third cell wrapping to a full-width second row.
#[test]
fn b25_13_autocomplete_cells_share_one_row() {
    let (app, root) = spawn_sample("material-md3autocomplete");
    let roots: Vec<Entity> = descendants(&app, root)
        .into_iter()
        .filter(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3AutocompleteState>()
                .is_some()
        })
        .collect();
    assert_eq!(roots.len(), 3, "the sample shows three autocomplete fields");

    let mut widths = Vec::new();
    for autocomplete_root in roots {
        let cell = app
            .world()
            .entity(autocomplete_root)
            .get::<ChildOf>()
            .expect("autocomplete root parent cell")
            .parent();
        let width = app
            .world()
            .entity(cell)
            .get::<Node>()
            .expect("cell node")
            .width;
        match width {
            Val::Percent(percent) => widths.push(percent),
            other => panic!("B25-13: cell width must be a percent, got {other:?}"),
        }
    }
    let total: f32 = widths.iter().sum();
    assert!(
        widths.iter().all(|width| *width <= 34.0) && total <= 100.0,
        "B25-13: three equal cells must fit one row (each ~30%, sum <= 100%), \
         got {widths:?} (sum {total})"
    );
}

/// B25-14 (Low): the autocomplete doc page must name the same fruit
/// prefix example as the sample caption ("ba" for Banana).
#[test]
fn b25_14_autocomplete_doc_matches_the_sample_caption() {
    let doc_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/src/material/md3autocomplete.md"
    );
    let doc = std::fs::read_to_string(doc_path).expect("autocomplete doc page");
    assert!(
        doc.contains("try \"ap\" or \"ba\""),
        "B25-14: the doc must use the sample caption's prefix example \"ba\""
    );
    assert!(
        !doc.contains("\"bl\""),
        "B25-14: the doc must not contradict the sample caption with \"bl\""
    );
}

/// B25-16 (Low): the standalone selection toolbars shrink-wrap their
/// actions instead of stretching over the full cell width with dead
/// pill surface on the right.
#[test]
fn b25_16_standalone_toolbars_shrink_to_their_actions() {
    let (app, root) = spawn_sample("material-text-selection-toolbar");

    // Standalone toolbar surfaces: 44 dp tall, 22 dp radius pill whose
    // parent cell also holds one of the two standalone captions.
    let mut checked = 0;
    for entity in descendants(&app, root) {
        let world_entity = app.world().entity(entity);
        let Some(node) = world_entity.get::<Node>() else {
            continue;
        };
        if node.height != Val::Px(44.0) || px(node.border_radius.top_left.x) != 22.0 {
            continue;
        }
        let Some(cell) = world_entity.get::<ChildOf>().map(ChildOf::parent) else {
            continue;
        };
        let cell_texts: Vec<String> = descendants(&app, cell)
            .into_iter()
            .filter_map(|d| app.world().entity(d).get::<Text>().map(|t| t.0.clone()))
            .collect();
        let is_standalone = cell_texts
            .iter()
            .any(|t| t.starts_with("Full action set") || t.starts_with("Restricted action set"));
        if !is_standalone {
            continue;
        }
        checked += 1;
        assert_eq!(
            node.align_self,
            AlignSelf::FlexStart,
            "B25-16: standalone toolbar {entity:?} must opt out of the cell's \
             stretch alignment so the pill shrink-wraps its actions"
        );
    }
    assert_eq!(checked, 2, "both standalone toolbars must be found");
}

/// The login of the text field page is one autofill group. Sign in removes
/// it, and Sign out brings an empty one.
#[test]
fn the_login_is_an_autofill_group() {
    use bevy_ui_foundation::{AutofillGroup, AutofillHint, AutofillHints};
    use bevy_ui_material::components::actions::CommonButton;
    use bevy_ui_material::components::text_inputs::Md3TextFieldState;
    use bevy_ui_material::core::events::Activate;

    let (mut app, root) = spawn_sample("material-md3textfield");
    let groups = |app: &App| -> Vec<Entity> {
        (descendants(app, root).into_iter())
            .filter(|entity| app.world().get::<AutofillGroup>(*entity).is_some())
            .collect()
    };
    let press = |app: &mut App, label: &str| {
        let mut entity = entities_with_text(app, root, label)[0];
        // An event on the label would not reach the observer of the button.
        while app.world().get::<CommonButton>(entity).is_none() {
            entity = app.world().get::<ChildOf>(entity).expect("button").parent();
        }
        app.world_mut().trigger(Activate { entity });
        app.world_mut().flush();
        app.update();
    };

    let login = groups(&app)[0];
    let mut fields: Vec<_> = (app.world().get::<Children>(login).expect("fields").iter())
        .filter_map(|field| Some((field, app.world().get::<AutofillHints>(field)?.0.clone())))
        .collect();
    let (_, password) = fields.pop().expect("password");
    let (user, name) = fields.pop().expect("user name");
    assert_eq!(name, [AutofillHint::Username]);
    assert_eq!(password, [AutofillHint::Password]);

    (app.world_mut().get_mut::<Md3TextFieldState>(user))
        .expect("state")
        .value = "ada".to_owned();
    press(&mut app, "Sign in");
    assert_eq!(groups(&app), []);
    assert_eq!(entities_with_text(&app, root, "Signed in as ada").len(), 1);

    press(&mut app, "Sign out");
    assert_eq!(groups(&app).len(), 1);
    assert!(entities_with_text(&app, root, "Signed in as ada").is_empty());
}
