use super::common::{
    activate, children_of, color_close, spawn_ui, spawn_ui_frame, test_app, test_app_containment,
    tick,
};

use super::subtree;

use bevy::app::App;
use std::time::Duration;

use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;

use bevy::prelude::Node;

use bevy::ui::{BackgroundColor, BorderColor, JustifyContent, UiRect, Val};

use bevy_ui_material::components::containment::{
    DATA_TABLE_COLUMN_SPACING_DP, DATA_TABLE_HORIZONTAL_MARGIN_DP, DATA_TABLE_ROW_HEIGHT_DP,
    DATA_TABLE_SELECTED_LAYER_ALPHA, Md3DataRow, Md3DataTable, Md3DataTableCell,
    Md3DataTableHeading, Md3DataTableRow, Md3DataTableSortArrow, Md3DataTableSortArrowTransition,
    Md3DataTableState,
};

use bevy_ui_material::{Md3Theme, SemanticToken};

#[test]
fn data_table_row_height_uses_the_min_max_bounds() {
    // Flutter wraps data rows in
    // `BoxConstraints(minHeight: dataRowMinHeight, maxHeight: dataRowMaxHeight)`
    // (`data_table.dart`); the row grows with its content inside the bounds
    // instead of being pinned to the maximum.
    let mut app = test_app();
    let table = spawn_ui_frame(&mut app, |parent, theme| {
        Md3DataTable::new()
            .column("Dish")
            .row(["Pudding"])
            .row_height(40.0, 64.0)
            .spawn(parent, theme)
    });
    let row = children_of(&app, table)
        .into_iter()
        .find(|entity| app.world().get::<Md3DataTableRow>(*entity).is_some())
        .expect("data row");
    let node = app.world().get::<Node>(row).expect("row node");
    assert_eq!(node.height, Val::Auto);
    assert_eq!(node.min_height, Val::Px(40.0));
    assert_eq!(node.max_height, Val::Px(64.0));
}

/// Returns the cell container of `row` for `column`.
fn cell_at(app: &App, row: Entity, column: usize) -> Entity {
    subtree(app, row)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3DataTableCell>(*entity)
                .is_some_and(|cell| cell.row.is_some() && cell.column == column)
        })
        .expect("row has the requested cell")
}

#[test]
fn data_table_matches_flutter_metrics() {
    // Flutter: heading row 56 dp with `titleSmall`, data rows 48 dp
    // (`kMinInteractiveDimension`), 24 dp horizontal margin, 56 dp column
    // spacing, and 1 dp `outlineVariant` dividers
    // (`data_table.dart:819-832, 960-1010`).
    let mut app = test_app();
    let theme = Md3Theme::default();
    let scheme = theme.color_scheme();
    let table = spawn_ui_frame(&mut app, |parent, theme| {
        Md3DataTable::new()
            .column("Dessert")
            .numeric_column("Calories")
            .row(["Frozen yoghurt", "159"])
            .row_spec(Md3DataRow::new(["Eclair", "262"]).selected(true))
            .spawn(parent, theme)
    });

    let state = *app
        .world()
        .get::<Md3DataTableState>(table)
        .expect("table state");
    assert_eq!(state.column_count, 2);
    assert_eq!(state.row_count, 2);

    let children = children_of(&app, table);
    assert_eq!(
        children.len(),
        3,
        "heading and one row per data row (dividers live inside the row bounds)"
    );

    let heading = children[0];
    assert!(app.world().get::<Md3DataTableHeading>(heading).is_some());
    let heading_node = app.world().get::<Node>(heading).expect("heading node");
    assert_eq!(heading_node.height, Val::Px(56.0));
    assert_eq!(heading_node.min_height, Val::Px(56.0));
    assert_eq!(
        heading_node.column_gap,
        Val::Px(DATA_TABLE_COLUMN_SPACING_DP)
    );
    assert_eq!(
        heading_node.padding,
        UiRect::axes(Val::Px(DATA_TABLE_HORIZONTAL_MARGIN_DP), Val::ZERO)
    );
    // The heading divider is the row's bottom border, inside the 56 dp
    // border-box height, so the table totals 56 + 48 * rows like Flutter.
    assert_eq!(heading_node.border.bottom, Val::Px(1.0));
    assert_eq!(
        app.world()
            .get::<BorderColor>(heading)
            .expect("heading border")
            .bottom,
        scheme.color(SemanticToken::OutlineVariant)
    );

    let first_row = children[1];
    assert_eq!(
        app.world().get::<Md3DataTableRow>(first_row),
        Some(&Md3DataTableRow(0))
    );
    let row_node = app.world().get::<Node>(first_row).expect("row node");
    assert_eq!(
        row_node.height,
        Val::Auto,
        "rows grow with their content between the min/max bounds"
    );
    assert_eq!(row_node.min_height, Val::Px(DATA_TABLE_ROW_HEIGHT_DP));
    assert_eq!(row_node.max_height, Val::Px(DATA_TABLE_ROW_HEIGHT_DP));
    assert_eq!(
        row_node.padding,
        UiRect::axes(Val::Px(DATA_TABLE_HORIZONTAL_MARGIN_DP), Val::ZERO)
    );
    assert_eq!(
        row_node.border.bottom,
        Val::Px(1.0),
        "the row divider lives inside the 48 dp row bounds"
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(first_row)
            .expect("row background")
            .0
            .alpha(),
        0.0
    );

    // The numeric column aligns to the trailing edge.
    let numeric_cell = cell_at(&app, first_row, 1);
    assert_eq!(
        app.world()
            .get::<Node>(numeric_cell)
            .expect("numeric cell")
            .justify_content,
        JustifyContent::FlexEnd
    );

    // A selected row paints the 8 % `primary` state layer, composited in sRGB
    // over the section surface like Flutter's `Color.alphaBlend`.
    let selected_row = children[2];
    assert_eq!(
        app.world().get::<Md3DataTableRow>(selected_row),
        Some(&Md3DataTableRow(1))
    );
    let selected_color = app
        .world()
        .get::<BackgroundColor>(selected_row)
        .expect("selected row background")
        .0;
    assert!(
        (selected_color.alpha() - 1.0).abs() < 1e-3,
        "the selected layer is resolved to an opaque sRGB blend"
    );
    let primary = scheme.color(SemanticToken::Primary).to_srgba();
    let section = scheme.color(SemanticToken::SurfaceContainerLow).to_srgba();
    let expected = Color::srgba(
        primary.red * DATA_TABLE_SELECTED_LAYER_ALPHA
            + section.red * (1.0 - DATA_TABLE_SELECTED_LAYER_ALPHA),
        primary.green * DATA_TABLE_SELECTED_LAYER_ALPHA
            + section.green * (1.0 - DATA_TABLE_SELECTED_LAYER_ALPHA),
        primary.blue * DATA_TABLE_SELECTED_LAYER_ALPHA
            + section.blue * (1.0 - DATA_TABLE_SELECTED_LAYER_ALPHA),
        1.0,
    );
    assert!(color_close(selected_color, expected));
}

#[test]
fn data_table_sort_orders_rows_at_spawn() {
    // Flutter's gallery sorts the initial rows in `_ContainmentDataTableState`
    // before `DataTable` lays them out, so `Dish` ascending must reorder the
    // builder's insertion order (Yoghurt moves behind Pudding).
    let mut app = test_app();
    let table = spawn_ui_frame(&mut app, |parent, theme| {
        Md3DataTable::new()
            .column("Dish")
            .numeric_column("Calories")
            .row(["Yoghurt", "159"])
            .row(["Cupcake", "305"])
            .row(["Pudding", "237"])
            .row(["Eclair", "262"])
            .sort(0, true)
            .spawn(parent, theme)
    });

    let children = children_of(&app, table);
    let rows: Vec<Entity> = children
        .into_iter()
        .filter(|entity| app.world().get::<Md3DataTableRow>(*entity).is_some())
        .collect();
    assert_eq!(rows.len(), 4);
    let labels: Vec<String> = rows
        .iter()
        .map(|row| {
            let cell = cell_at(&app, *row, 0);
            let text = children_of(&app, cell)[0];
            app.world()
                .get::<bevy::ui::widget::Text>(text)
                .expect("cell text")
                .0
                .clone()
        })
        .collect();
    assert_eq!(
        labels,
        vec!["Cupcake", "Eclair", "Pudding", "Yoghurt"],
        "sort(0, true) orders the rows like Flutter's initial gallery state"
    );
}

#[test]
fn data_table_sort_arrow_appears_for_newly_sorted_column() {
    // Flutter builds a `_SortArrow` for every heading with `onSort`
    // (`data_table.dart:904-908`), fading it in when its column gains the
    // sort (150 ms `fastOutSlowIn`, `data_table.dart:834, 1358-1366`) and
    // rotating it by π on `Curves.easeIn` when the direction flips
    // (`data_table.dart:1353-1356`).
    let mut app = test_app_containment(Duration::ZERO);
    let table = spawn_ui(&mut app, |parent, theme| {
        Md3DataTable::new()
            .column("Dish")
            .numeric_column("Calories")
            .row(["Yoghurt", "159"])
            .row(["Cupcake", "305"])
            .sort(0, true)
            .spawn(parent, theme)
    });
    tick(&mut app, Duration::ZERO);

    let arrow_for = |app: &App, column: usize| {
        subtree(app, table)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<Md3DataTableSortArrow>(*entity)
                    .is_some_and(|arrow| arrow.column == column)
            })
            .expect("every heading pre-spawns a sort arrow")
    };
    let arrow_transition = |app: &App, column: usize| {
        *app.world()
            .get::<Md3DataTableSortArrowTransition>(arrow_for(app, column))
            .expect("sort arrow transition")
    };

    assert!(
        (arrow_transition(&app, 0).opacity() - 1.0).abs() < 1e-3,
        "initially sorted column arrow is visible"
    );
    assert!(
        arrow_transition(&app, 1).opacity().abs() < 1e-3,
        "unsorted column arrow starts hidden"
    );

    // Activate the Calories heading: the new column starts ascending.
    let heading_cell = subtree(&app, table)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3DataTableCell>(*entity)
                .is_some_and(|cell| cell.row.is_none() && cell.column == 1)
        })
        .expect("Calories heading cell");
    activate(&mut app, heading_cell);
    let state = *app
        .world()
        .get::<Md3DataTableState>(table)
        .expect("table state");
    assert_eq!(state.sort_column, Some(1));
    assert!(state.sort_ascending, "a new column starts ascending");

    // 75 ms in: the new arrow is part-way through its fade-in
    // (`fastOutSlowIn(0.5) ≈ 0.78`) at the ascending angle, and the old
    // arrow is fading out through the same forward curve value.
    tick(&mut app, Duration::from_millis(75));
    let gained = arrow_transition(&app, 1);
    assert!(
        gained.opacity() > 0.5 && gained.opacity() < 1.0,
        "new column arrow is part-way through its fade-in over 150 ms, got {}",
        gained.opacity()
    );
    assert!(
        gained.angle_radians().abs() < 1e-3,
        "gained sort snaps to the ascending angle, got {}",
        gained.angle_radians()
    );
    let lost = arrow_transition(&app, 0);
    assert!(
        (lost.opacity() - 0.7756).abs() < 0.03,
        "previous arrow fades out on the forward curve fastOutSlowIn(0.5), got {}",
        lost.opacity()
    );

    tick(&mut app, Duration::from_millis(75));
    assert!(
        (arrow_transition(&app, 1).opacity() - 1.0).abs() < 1e-3,
        "new column arrow fully visible after 150 ms"
    );
    assert!(
        arrow_transition(&app, 0).opacity().abs() < 1e-3,
        "previous arrow hidden after 150 ms"
    );

    // Flipping the new column rotates its arrow on `Curves.easeIn`:
    // `π * easeIn(0.5) ≈ 0.99 rad` at the 75 ms midpoint, π settled.
    activate(&mut app, heading_cell);
    tick(&mut app, Duration::from_millis(75));
    let flipped = arrow_transition(&app, 1);
    assert!(
        flipped.angle_radians() > 0.0 && flipped.angle_radians() < std::f32::consts::FRAC_PI_2,
        "easeIn midpoint rotation on the new column is part-way to π, got {}",
        flipped.angle_radians()
    );
    tick(&mut app, Duration::from_millis(75));
    assert!(
        (arrow_transition(&app, 1).angle_radians() - std::f32::consts::PI).abs() < 1e-3,
        "descending settles at π"
    );
}

/// Flipping the sort direction back mid-rotation retargets the arrow onto
/// the offset the rotation started from (the `TimedCurve`'s `from`), so it
/// settles back at the original angle instead of accumulating another π.
/// Settled flips keep accumulating π; mid-flight flips reverse.
#[test]
fn sort_arrow_mid_flight_retarget_reverses_rotation() {
    let mut app = test_app_containment(Duration::ZERO);
    let table = spawn_ui(&mut app, |parent, theme| {
        Md3DataTable::new()
            .column("Dish")
            .row(["Yoghurt"])
            .row(["Cupcake"])
            .sort(0, true)
            .spawn(parent, theme)
    });
    tick(&mut app, Duration::ZERO);

    let heading_cell = subtree(&app, table)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3DataTableCell>(*entity)
                .is_some_and(|cell| cell.row.is_none() && cell.column == 0)
        })
        .expect("Dish heading cell");
    let arrow = subtree(&app, table)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3DataTableSortArrow>(*entity)
                .is_some_and(|arrow| arrow.column == 0)
        })
        .expect("sort arrow");
    let transition = |app: &App| {
        *app.world()
            .get::<Md3DataTableSortArrowTransition>(arrow)
            .expect("sort arrow transition")
    };
    assert!(
        transition(&app).angle_radians().abs() < 1e-3,
        "ascending rests at angle 0"
    );

    // Flip to descending and catch the rotation at its EaseIn midpoint
    // (`π * easeIn(0.5) ≈ 0.99 rad` at 75 ms).
    activate(&mut app, heading_cell);
    tick(&mut app, Duration::from_millis(75));
    let mid_angle = transition(&app).angle_radians();
    assert!(
        mid_angle > 0.5 && mid_angle < 1.5,
        "mid-flight angle is part-way through the π turn, got {mid_angle}"
    );
    assert!(
        transition(&app).progress() < 1.0,
        "the rotation is still travelling"
    );

    // Flip back before the turn completes: the retarget reverses towards
    // the rotation's start offset (0) with opacity unaffected.
    activate(&mut app, heading_cell);
    tick(&mut app, Duration::from_millis(75));
    let retargeted = transition(&app);
    assert!(
        retargeted.angle_radians() > 0.2 && retargeted.angle_radians() < mid_angle,
        "the reversed rotation travels back towards 0, got {}",
        retargeted.angle_radians()
    );
    assert!(
        (retargeted.opacity() - 1.0).abs() < 1e-3,
        "opacity stays full at the reversed rotation midpoint, got {}",
        retargeted.opacity()
    );

    tick(&mut app, Duration::from_millis(75));
    let settled = transition(&app);
    assert!(
        settled.angle_radians().abs() < 1e-3,
        "the reversed rotation settles back at the start angle, got {}",
        settled.angle_radians()
    );
    assert!(
        (settled.progress() - 1.0).abs() < 1e-3,
        "the reversed rotation completes"
    );
    assert!(
        (settled.opacity() - 1.0).abs() < 1e-3,
        "the sorted arrow is fully visible again"
    );
}

/// Re-gaining the sort mid-fade retargets the fade clock with a duration
/// proportional to the remaining controller distance: from the 75 ms
/// midpoint (controller 0.5) the fade settles after 75 ms, not a fresh
/// 150 ms.
#[test]
fn sort_arrow_fade_retarget_uses_proportional_duration() {
    let mut app = test_app_containment(Duration::ZERO);
    let table = spawn_ui(&mut app, |parent, theme| {
        Md3DataTable::new()
            .column("Dish")
            .numeric_column("Calories")
            .row(["Yoghurt", "159"])
            .row(["Cupcake", "305"])
            .sort(0, true)
            .spawn(parent, theme)
    });
    tick(&mut app, Duration::ZERO);

    let heading_cell = |app: &App, column: usize| {
        subtree(app, table)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<Md3DataTableCell>(*entity)
                    .is_some_and(|cell| cell.row.is_none() && cell.column == column)
            })
            .expect("heading cell")
    };
    let arrow_transition = |app: &App, column: usize| {
        let arrow = subtree(app, table)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<Md3DataTableSortArrow>(*entity)
                    .is_some_and(|arrow| arrow.column == column)
            })
            .expect("sort arrow");
        *app.world()
            .get::<Md3DataTableSortArrowTransition>(arrow)
            .expect("sort arrow transition")
    };

    // Move the sort to Calories: column 0 fades out on the forward curve.
    let calories_heading = heading_cell(&app, 1);
    activate(&mut app, calories_heading);
    tick(&mut app, Duration::from_millis(75));
    let fading_out = arrow_transition(&app, 0).opacity();
    assert!(
        (fading_out - 0.7756).abs() < 0.03,
        "half-way through the fade-out is fastOutSlowIn(0.5), got {fading_out}"
    );

    // Re-gain the sort on column 0 mid-fade, then let the proportional
    // remainder (75 ms) run: at 37 ms the arrow is most of the way back
    // (`fastOutSlowIn` front-loads), and at 75 ms it is fully settled —
    // a fresh 150 ms restart would still be part-way at both points.
    let dish_heading = heading_cell(&app, 0);
    activate(&mut app, dish_heading);
    tick(&mut app, Duration::from_millis(37));
    let returning = arrow_transition(&app, 0).opacity();
    assert!(
        returning > 0.85 && returning < 1.0,
        "the retargeted fade front-loads its remaining travel, got {returning}"
    );
    tick(&mut app, Duration::from_millis(38));
    assert!(
        (arrow_transition(&app, 0).opacity() - 1.0).abs() < 1e-3,
        "the retargeted fade settles after the proportional 75 ms"
    );
    assert!(
        arrow_transition(&app, 1).opacity().abs() < 1e-3,
        "the other column's fade settles hidden on the same clock"
    );
}

/// Flipping direction on the sorted column must not fade the arrow:
/// Flutter drives opacity only from the sortedness controller
/// (`_opacityAnimation`, `data_table.dart:1361-1364`), while rotation
/// runs on a separate controller (`data_table.dart:1366-1369`), so at
/// the 75 ms rotation midpoint the arrow stays fully opaque in both
/// the transition getter and the painted `TextColor` alpha.
#[test]
fn sort_arrow_keeps_full_opacity_halfway_through_direction_flip() {
    let mut app = test_app_containment(Duration::ZERO);
    let table = spawn_ui(&mut app, |parent, theme| {
        Md3DataTable::new()
            .column("Dish")
            .numeric_column("Calories")
            .row(["Yoghurt", "159"])
            .row(["Cupcake", "305"])
            .sort(0, true)
            .spawn(parent, theme)
    });
    tick(&mut app, Duration::ZERO);

    let heading_cell = subtree(&app, table)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3DataTableCell>(*entity)
                .is_some_and(|cell| cell.row.is_none() && cell.column == 0)
        })
        .expect("Dish heading cell");
    let arrow = subtree(&app, table)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3DataTableSortArrow>(*entity)
                .is_some_and(|arrow| arrow.column == 0)
        })
        .expect("sort arrow");
    let transition = |app: &App| {
        *app.world()
            .get::<Md3DataTableSortArrowTransition>(arrow)
            .expect("sort arrow transition")
    };
    let painted_alpha = |app: &App| {
        app.world()
            .get::<bevy::text::TextColor>(arrow)
            .expect("arrow text colour")
            .0
            .alpha()
    };
    let settled_alpha = painted_alpha(&app);
    assert!(
        (transition(&app).opacity() - 1.0).abs() < 1e-3,
        "settled sorted arrow is fully opaque"
    );

    // Activate the same heading again: direction flips, rotation starts.
    activate(&mut app, heading_cell);
    tick(&mut app, Duration::from_millis(75));
    let mid = transition(&app);
    assert!(
        (mid.progress() - 0.5).abs() < 1e-3,
        "halfway through the 150 ms rotation, got {}",
        mid.progress()
    );
    assert!(
        (mid.angle_radians() - 0.9907).abs() < 0.01,
        "easeIn midpoint angle, got {}",
        mid.angle_radians()
    );
    assert!(
        (mid.opacity() - 1.0).abs() < 1e-3,
        "opacity stays full while rotating, got {}",
        mid.opacity()
    );
    assert!(
        (painted_alpha(&app) - settled_alpha).abs() < 1e-3,
        "painted alpha stays full while rotating, got {} from {settled_alpha}",
        painted_alpha(&app)
    );

    tick(&mut app, Duration::from_millis(75));
    assert!(
        (transition(&app).opacity() - 1.0).abs() < 1e-3,
        "settled descending arrow is fully opaque"
    );
}

/// The sortedness fade-out must use the forward `fastOutSlowIn` curve,
/// like Flutter's `CurvedAnimation` without a `reverseCurve`
/// (`data_table.dart:1361-1364` always applies `curve` to the
/// controller value). A quarter of the way through the 150 ms fade-out
/// the controller sits at 0.75, so opacity is `fastOutSlowIn(0.75) ≈
/// 0.96` — the flipped curve would give `1 - fastOutSlowIn(0.25) ≈
/// 0.76` instead.
#[test]
fn sort_arrow_fade_out_uses_forward_curve_at_quarter_point() {
    let mut app = test_app_containment(Duration::ZERO);
    let table = spawn_ui(&mut app, |parent, theme| {
        Md3DataTable::new()
            .column("Dish")
            .numeric_column("Calories")
            .row(["Yoghurt", "159"])
            .row(["Cupcake", "305"])
            .sort(0, true)
            .spawn(parent, theme)
    });
    tick(&mut app, Duration::ZERO);

    let arrow_transition = |app: &App, column: usize| {
        let arrow = subtree(app, table)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<Md3DataTableSortArrow>(*entity)
                    .is_some_and(|arrow| arrow.column == column)
            })
            .expect("sort arrow");
        *app.world()
            .get::<Md3DataTableSortArrowTransition>(arrow)
            .expect("sort arrow transition")
    };
    let calories_heading = subtree(&app, table)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3DataTableCell>(*entity)
                .is_some_and(|cell| cell.row.is_none() && cell.column == 1)
        })
        .expect("Calories heading cell");

    activate(&mut app, calories_heading);
    tick(&mut app, Duration::from_micros(37_500));
    let lost = arrow_transition(&app, 0).opacity();
    assert!(
        (lost - 0.9594).abs() < 0.03,
        "fade-out at a quarter point is fastOutSlowIn(0.75), got {lost}"
    );
    let gained = arrow_transition(&app, 1).opacity();
    assert!(
        (gained - 0.2366).abs() < 0.03,
        "fade-in at a quarter point is fastOutSlowIn(0.25), got {gained}"
    );

    tick(&mut app, Duration::from_micros(112_500));
    assert!(
        arrow_transition(&app, 0).opacity().abs() < 1e-3,
        "previous arrow hidden after 150 ms"
    );
    assert!(
        (arrow_transition(&app, 1).opacity() - 1.0).abs() < 1e-3,
        "new arrow fully visible after 150 ms"
    );
}

use bevy_ui_material::core::a11y::Md3A11yMeta;

/// Sortable headings are keyboard stops whose accessibility `value_text`
/// announces the sort direction and updates on every toggle.
#[test]
fn table_heading_keyboard_focusable_and_announces_sort() {
    let mut app = test_app();
    let table = spawn_ui_frame(&mut app, |parent, theme| {
        Md3DataTable::new()
            .column("Dish")
            .numeric_column("Calories")
            .row(["Yoghurt", "159"])
            .row(["Cupcake", "305"])
            .sort(0, true)
            .spawn(parent, theme)
    });

    let heading_cell = |app: &App, column: usize| {
        subtree(app, table)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<Md3DataTableCell>(*entity)
                    .is_some_and(|cell| cell.row.is_none() && cell.column == column)
            })
            .expect("heading cell")
    };
    let dish = heading_cell(&app, 0);
    let calories = heading_cell(&app, 1);

    for heading in [dish, calories] {
        assert!(
            app.world()
                .get::<bevy::input_focus::tab_navigation::TabIndex>(heading)
                .is_some(),
            "sortable headings are keyboard focusable"
        );
    }
    let value_text = |app: &App, heading: Entity| {
        app.world()
            .get::<Md3A11yMeta>(heading)
            .expect("heading a11y meta")
            .value_text
            .clone()
    };
    assert_eq!(value_text(&app, dish).as_deref(), Some("Sorted ascending"));
    assert_eq!(value_text(&app, calories).as_deref(), Some("Not sorted"));

    // Toggling the sorted column flips its announced direction.
    activate(&mut app, dish);
    app.update();
    assert_eq!(value_text(&app, dish).as_deref(), Some("Sorted descending"));

    // Sorting the other column moves the announcement with the sort.
    activate(&mut app, calories);
    app.update();
    assert_eq!(
        value_text(&app, calories).as_deref(),
        Some("Sorted ascending")
    );
    assert_eq!(value_text(&app, dish).as_deref(), Some("Not sorted"));

    let state = *app
        .world()
        .get::<Md3DataTableState>(table)
        .expect("table state");
    assert_eq!(state.sort_column, Some(1));
    assert!(state.sort_ascending);
}

/// Smoke: `md_data_table` spawns the table root state.
#[test]
fn md_data_table_wrapper_spawns_root_state() {
    let mut app = test_app();
    let table = spawn_ui_frame(&mut app, |parent, theme| {
        bevy_ui_material::components::containment::md_data_table(parent, theme)
    });
    let state = app
        .world()
        .entity(table)
        .get::<Md3DataTableState>()
        .expect("md_data_table root state");
    assert_eq!(state.column_count, 0);
    assert_eq!(state.row_count, 0);
}
