//! Headless-safe Material Design 3 visual effects.
//!
//! Both effects are optional at runtime: the state machines always run, while
//! the GPU materials only exist when the host application has a renderer. The
//! embedded WGSL shaders are registered into `Assets<Shader>` from
//! [`crate::Md3CorePlugin`] only when `RenderPlugin` is present.

pub mod circular_arc;
pub mod filled_polygon;
pub mod highlights;
pub mod ripple;
pub mod shape_morph;
pub mod state_layer;

pub use circular_arc::{
    MD3_CIRCULAR_ARC_WGSL, Md3ArcCapMode, Md3CircularArcMaterial, Md3CircularArcPaint,
    Md3CircularArcShaderHandle, attach_md3_circular_arc_materials_system,
    register_md3_circular_arc_shader, update_md3_circular_arc_materials_system,
};
pub use filled_polygon::{
    MD3_FILLED_POLYGON_MAX_POINTS, MD3_FILLED_POLYGON_WGSL, Md3FilledPolygonMaterial,
    Md3FilledPolygonPaint, Md3FilledPolygonShaderHandle,
    attach_md3_filled_polygon_materials_system, register_md3_filled_polygon_shader,
    update_md3_filled_polygon_materials_system,
};
pub use highlights::{
    Md3HighlightChannel, Md3MaxSplashes, Md3StackedHighlights, cleanup_md3_splash_children_system,
};

pub use ripple::{
    DEFAULT_CORNER_RADIUS_PX, DRAGGED_STATE_ALPHA, FOCUS_STATE_ALPHA, HOVER_ELEVATION_EASING,
    HOVER_ELEVATION_TRANSITION_SECS, HOVER_STATE_ALPHA, MD3_RIPPLE_WGSL, Md3ElevationTransition,
    Md3PressDeadline, Md3RippleAsleep, Md3RippleMaterial, Md3RippleMaterialSelfWrites,
    Md3RipplePhase, Md3RipplePressPoint, Md3RippleShaderHandle, Md3RippleSparkleSeed,
    Md3RippleSplashAlpha, Md3RippleState, Md3SplashFactory, PRESSED_STATE_ALPHA, RIPPLE_EASE_CURVE,
    RIPPLE_FADE_IN_SECS, RIPPLE_FADE_OUT_CANCEL_SECS, RIPPLE_FADE_OUT_CONFIRM_SECS,
    RIPPLE_HELD_PROGRESS, RIPPLE_RADIUS_SECS, SPARKLE_CONSTANT_SEED,
    advance_md3_press_deadlines_system, attach_md3_ripple_materials_system,
    on_md3_press_lost_to_long_press, on_md3_ripple_pointer_press, on_md3_ripple_pressed,
    on_md3_ripple_released, register_md3_ripple_shader, update_md3_ripple_materials_system,
    wake_md3_ripples_system,
};
pub use shape_morph::{
    DEFAULT_WAVE_AMPLITUDE, MD3_SHAPE_MORPH_WGSL, Md3ShapeMorphMaterial, Md3ShapeMorphShaderHandle,
    Md3ShapeMorphState, RADIUS_MORPH_DURATION_SECS, SHAPE_MORPH_DURATION_SECS,
    attach_md3_shape_morph_materials_system, morph_shape_shader_id,
    register_md3_shape_morph_shader, update_md3_shape_morph_materials_system,
};
pub use state_layer::{
    ACTION_PALETTE_EASING, ACTION_PALETTE_TRANSITION_SECS, HOVER_STATE_FADE_SECS,
    INK_WELL_FOCUS_ALPHA, INK_WELL_HOVER_ALPHA, Md3ActionPaletteTransition, Md3BaseElevation,
    Md3ResolvedStateTint, Md3StateLayerFade, PRESSED_STATE_FADE_SECS,
};
