//! Declarative motion primitives: spring-driven size, corner radius, background
//! colour, opacity, transform, and cross-fade animation on top of the
//! [`crate::core`] composition traits.
//!
//! [`AnimatedBox`], [`AnimatedOpacity`], [`AnimatedVisibility`],
//! [`AnimatedCrossFade`], [`AnimatedScale`], [`AnimatedRotation`], and
//! [`AnimatedSlide`] spawn regular Bevy UI nodes with a state component.
//!
//! The explicit counterparts [`FadeTransition`], [`SlideTransition`], and
//! [`ScaleTransition`] instead bind an externally driven
//! [`AnimationValue`] handle onto an existing node (the host registers
//! the generic handle stepper per value type via
//! [`register_animation_value_system`]; the remaining `*Transition`
//! widgets stay unmodelled — the implicit `Animated*` widgets cover
//! them) attached.
//!
//! [`crate::UiFoundationPlugin`] advances them with one chained step
//! system per primitive domain (see the `step` module) and controls
//! accessibility through [`UiMotionConfig`]:
//!
//! ```ignore
//! app.init_resource::<UiMotionConfig>()
//!     .add_plugins(bevy_ui_foundation::UiFoundationPlugin);
//! ```
//!
//! Not modelled (documented blockers): Flutter's `AnimatedAlign` tweens a
//! continuous `Alignment(x, y)` in `-1.0..=1.0`, but Bevy layout alignment is
//! the discrete nine-way [`crate::layout::Alignment`] enum behind `align_items` /
//! `justify_content`. The only continuous substitute (a percentage
//! `UiTransform` translation) moves pixels without affecting layout, so it
//! would fake the layout effect and is deliberately not shipped.
//!
//! `SliverAnimatedOpacity` has no equivalent either: this crate has no sliver
//! viewport model (scroll views are plain nodes), so there is no sliver child
//! to fade — use [`AnimatedOpacity`] over scroll content instead.
//!
//! Custom `AnimatedCrossFade` `layoutBuilder` callbacks are likewise not
//! modelled; only Flutter's default stack arrangement exists
//! ([`CrossFadeLayoutBuilder`]).

mod animated_box;
mod animation_handle;
mod controller;
mod cross_fade_size;
mod curve;
pub(crate) mod driver;
mod fade_image;
mod fractional;
pub(crate) mod helpers;
mod hero;
mod opacity_visibility;
mod padding_positioned;
mod physical;
mod spring;
mod step;
mod switcher_hero;
mod text_style;
mod timed;
mod transform;
mod tween_animation;
mod tween_sequence;

pub use animated_box::{AnimatedBox, AnimatedBoxState, AnimatedPrimitiveCompleted};
pub use animation_handle::{
    AnimationInterpolate, AnimationValue, CurvedAnimation, FadeTransition, ScaleTransition,
    SlideTransition, register_animation_value_system, step_animation_values_system,
};
pub use controller::{
    AnimationBehavior, AnimationControllerState, AnimationSimulation, AnimationStatus,
    AnimationStatusChanged, FLING_SPRING_MASS, FLING_SPRING_STIFFNESS, FLING_TOLERANCE_DISTANCE,
};
pub use cross_fade_size::{
    AnimatedCrossFade, AnimatedCrossFadeState, AnimatedSize, AnimatedSizeState, CrossFadeLayer,
    CrossFadeLayoutBuilder,
};
pub use curve::{DEFAULT_ELASTIC_PERIOD, EasingCurve};
pub use driver::{MotionDriver, Simulation, SpringDescription, SpringType, Tolerance};
pub use fade_image::{
    FADE_IN_IMAGE_DEFAULT_DURATION_SECS, FADE_IN_IMAGE_DEFAULT_FADE_OUT_DURATION_SECS, FadeInImage,
    FadeInImageState, FadeInImageTransition,
};
pub use fractional::{
    AnimatedFractionallySizedBox, AnimatedFractionallySizedBoxState, FractionallySizedLayer,
};
pub use hero::{
    ClosureHeroRectTween, CreateHeroRectTween, Hero, HeroCreateRectTween, HeroFlight,
    HeroFlightDirection, HeroFlightRequest, HeroFlightShuttleBuilder, HeroMode,
    HeroPlaceholderBuilder, HeroRegistry, HeroState, HeroTag, LinearHeroRectTween,
};
pub use opacity_visibility::{
    AnimatedOpacity, AnimatedOpacityState, AnimatedVisibility, AnimatedVisibilityState,
    AnimatedVisibilityStyle, AnimatedVisibilityTimed,
};
pub use padding_positioned::{
    AnimatedPadding, AnimatedPaddingState, AnimatedPositioned, AnimatedPositionedState,
};
pub use physical::{
    AnimatedPhysicalModel, AnimatedPhysicalModelState, PhysicalModelShape, PhysicalModelStyle,
};
pub use spring::{
    DEFAULT_SPRING_DAMPING, DEFAULT_SPRING_MASS, DEFAULT_SPRING_STIFFNESS, REDUCED_MOTION_DT_SCALE,
    REDUCED_MOTION_FLING_VELOCITY_SCALE, ReducedMotionStyle, SpringScalar, SpringSimulation,
    UiMotionConfig, sync_reduced_motion,
};
pub(crate) use step::{
    process_hero_flight_requests_system, step_boxes_system, step_controllers_system,
    step_cross_fades_system, step_fade_images_system, step_fractionally_sized_system,
    step_hero_flights_system, step_heroes_system, step_opacities_system, step_paddings_system,
    step_physical_system, step_positioneds_system, step_sizes_system, step_switchers_system,
    step_text_styles_system, step_transforms_system, step_transitions_system,
    step_tween_colors_system, step_tweens_system, step_visibilities_system,
};
pub use switcher_hero::{
    AnimatedSwitcher, AnimatedSwitcherState, SwitcherChild, SwitcherLayer, SwitcherLayoutBuilder,
};
pub use text_style::{
    AnimatedDefaultTextStyle, AnimatedDefaultTextStyleState, AnimatedTextStyle,
    IgnoreAnimatedTextStyle,
};
pub use timed::{
    ColorTween, ConstantTween, IntTween, RectTween, SizeTween, StepTween, TimedColor, TimedConfig,
    TimedCurve, Tween,
};
pub use transform::{AnimatedRotation, AnimatedScale, AnimatedSlide, AnimatedTransformState};
pub use tween_animation::{
    TweenAnimationBuilder, TweenAnimationState, TweenColorAnimationBuilder,
    TweenColorAnimationState,
};
pub use tween_sequence::{Animatable, FlippedTweenSequence, TweenSequence, TweenSequenceItem};
