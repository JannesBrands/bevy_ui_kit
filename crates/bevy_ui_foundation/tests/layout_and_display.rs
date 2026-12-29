//! Headless tests for `bevy_ui_foundation` layout, stacking, safe area,
//! clipping, icon registry resolution, and hierarchical opacity propagation.

// Integration tests assert on spawned ECS state: unwraps, expects, and
// assertion failures here are test failures, not production panics.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

#[path = "layout_and_display/alignment_custom.rs"]
mod alignment_custom;
#[path = "layout_and_display/box_constraints_strict.rs"]
mod box_constraints_strict;
#[path = "layout_and_display/constraint_algebra.rs"]
mod constraint_algebra;
#[path = "layout_and_display/continuous_alignment.rs"]
mod continuous_alignment;
#[path = "layout_and_display/core_api.rs"]
mod core_api;
#[path = "layout_and_display/default_text_style.rs"]
mod default_text_style;
#[path = "layout_and_display/directional_spawn.rs"]
mod directional_spawn;
#[path = "layout_and_display/escape_hatches.rs"]
mod escape_hatches;
#[path = "layout_and_display/fitted_box.rs"]
mod fitted_box;
#[path = "layout_and_display/flex_layout.rs"]
mod flex_layout;
#[path = "layout_and_display/flow_and_custom_multi_child.rs"]
mod flow_and_custom_multi_child;
#[path = "layout_and_display/helpers.rs"]
#[allow(clippy::redundant_pub_crate)]
mod helpers;
#[path = "layout_and_display/image_fill_sizing.rs"]
mod image_fill_sizing;
#[path = "layout_and_display/intrinsic_and_baseline.rs"]
mod intrinsic_and_baseline;
#[path = "layout_and_display/layout_builder_wp8.rs"]
mod layout_builder_wp8;
#[path = "layout_and_display/opacity_and_clip.rs"]
mod opacity_and_clip;
#[path = "layout_and_display/overflow_bar.rs"]
mod overflow_bar;
#[path = "layout_and_display/pass_through_sizing.rs"]
mod pass_through_sizing;
#[path = "layout_and_display/post_layout_sizing.rs"]
mod post_layout_sizing;
#[path = "layout_and_display/proportional_leading.rs"]
mod proportional_leading;
#[path = "layout_and_display/runtime_direction.rs"]
mod runtime_direction;
#[path = "layout_and_display/runtime_flex_stack.rs"]
mod runtime_flex_stack;
#[path = "layout_and_display/runtime_interval.rs"]
mod runtime_interval;
#[path = "layout_and_display/runtime_sizing.rs"]
mod runtime_sizing;
#[path = "layout_and_display/sizing_and_visibility.rs"]
mod sizing_and_visibility;
#[path = "layout_and_display/stack_and_table.rs"]
mod stack_and_table;
#[path = "layout_and_display/table_decorations.rs"]
mod table_decorations;
#[path = "layout_and_display/table_intrinsics.rs"]
mod table_intrinsics;
#[path = "layout_and_display/text_layout_metrics.rs"]
mod text_layout_metrics;
#[path = "layout_and_display/text_limits.rs"]
mod text_limits;
#[path = "layout_and_display/ui_text_builder.rs"]
mod ui_text_builder;
#[path = "layout_and_display/wrap_runtime.rs"]
mod wrap_runtime;
