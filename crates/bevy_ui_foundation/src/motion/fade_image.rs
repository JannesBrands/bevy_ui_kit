//! `FadeInImage`: a placeholder image that fades out while the target
//! image fades in, mirroring Flutter's widget of the same name.

use super::curve::EasingCurve;
use super::helpers::{attach_local_opacity, sanitize_duration};
use super::timed::TimedCurve;
use crate::core::{IntoUiElement, Styled, UiStyle};
use crate::display::{UiImageFillMarker, UiImageFit, UiOpacity};
use bevy::asset::Handle;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::image::Image;
use bevy::ui::widget::ImageNode;
use bevy::ui::{AlignSelf, Node, Overflow, PositionType, Val};

/// Flutter `FadeInImage` default fade-in duration (`700 ms`).
pub const FADE_IN_IMAGE_DEFAULT_DURATION_SECS: f32 = 0.7;

/// Flutter `FadeInImage` default fade-out duration (`300 ms`).
pub const FADE_IN_IMAGE_DEFAULT_FADE_OUT_DURATION_SECS: f32 = 0.3;

/// How a [`FadeInImage`] hands over from the placeholder to the target image,
/// mirroring Flutter's `FadeInImageTransition`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum FadeInImageTransition {
    /// Fade the placeholder out first, then fade the target image in
    /// (`FadeInImageTransition.sequential`, Flutter's default).
    #[default]
    Sequential,
    /// Keep the placeholder fully opaque and fade the target image in on top
    /// of it (`FadeInImageTransition.fadeInOver`).
    FadeInOver,
}

/// Fade-in state for a [`FadeInImage`] primitive.
///
/// Flutter starts the transition when the target image resolves. Asset loading
/// is host-owned in Bevy, so call [`Self::reveal`] from the image-load observer
/// (or immediately when the texture is already available).
#[derive(Component, Debug, Clone)]
pub struct FadeInImageState {
    /// Entity carrying the target image's fade-in [`UiOpacity`].
    pub image_entity: Entity,
    /// Entity carrying the placeholder's fade-out [`UiOpacity`].
    pub placeholder_entity: Entity,
    /// Fade-in progress of the target image in `0.0..=1.0`.
    pub fade: TimedCurve,
    /// Fade-out progress of the placeholder in `0.0..=1.0` (`1.0` = opaque).
    pub placeholder_fade: TimedCurve,
    /// Fade-in duration used by [`Self::reveal`], in seconds.
    pub duration_secs: f32,
    /// Fade-in easing used by [`Self::reveal`].
    pub curve: EasingCurve,
    /// Fade-out duration used by [`Self::reveal`], in seconds.
    pub fade_out_duration_secs: f32,
    /// Fade-out easing used by [`Self::reveal`].
    pub fade_out_curve: EasingCurve,
    /// Hand-over mode (`FadeInImage.transition`).
    pub transition: FadeInImageTransition,
    /// Remaining delay before the target fade starts, in seconds.
    ///
    /// In [`FadeInImageTransition::Sequential`] mode the target is held back
    /// while the placeholder fades out.
    pub delay_secs: f32,
    /// Target opacity last written to [`Self::image_entity`].
    pub image_opacity: f32,
    /// Placeholder opacity last written to [`Self::placeholder_entity`].
    pub placeholder_opacity: f32,
}

impl FadeInImageState {
    /// Starts (or restarts) the transition from the currently rendered values.
    pub fn reveal(&mut self) {
        self.start(self.fade.value(), self.placeholder_fade.value());
    }

    /// Starts the transition with an explicit fade-in duration and curve.
    pub fn reveal_with(&mut self, duration_secs: f32, curve: EasingCurve) {
        self.duration_secs = sanitize_duration(duration_secs);
        self.curve = curve;
        self.reveal();
    }

    /// Starts the fade from an explicit target opacity (for example a retriggered load).
    pub fn reveal_from(&mut self, from: f32) {
        self.start(
            UiStyle::sanitize_opacity(from),
            self.placeholder_fade.value(),
        );
    }

    /// Retargets both opacity curves from their current values.
    fn start(&mut self, target_from: f32, placeholder_from: f32) {
        let target_from = UiStyle::sanitize_opacity(target_from);
        let placeholder_from = UiStyle::sanitize_opacity(placeholder_from);
        match self.transition {
            FadeInImageTransition::FadeInOver => {
                self.placeholder_fade = TimedCurve::settled_at(1.0);
                self.delay_secs = 0.0;
            }
            FadeInImageTransition::Sequential => {
                let fade_out = sanitize_duration(self.fade_out_duration_secs);
                self.placeholder_fade =
                    TimedCurve::new(placeholder_from, 0.0, fade_out, self.fade_out_curve);
                self.delay_secs = fade_out;
            }
        }
        self.fade = TimedCurve::new(
            target_from,
            1.0,
            sanitize_duration(self.duration_secs),
            self.curve,
        );
    }

    /// Current fade-in opacity of the target image.
    #[must_use]
    pub fn progress(&self) -> f32 {
        UiStyle::sanitize_opacity(self.fade.value())
    }

    /// Current opacity of the placeholder image.
    #[must_use]
    pub fn placeholder_progress(&self) -> f32 {
        UiStyle::sanitize_opacity(self.placeholder_fade.value())
    }
}

/// Placeholder-then-image primitive mirroring Flutter's `FadeInImage`.
///
/// The placeholder image sizes the box; the target image is overlaid and faded
/// in when the host calls [`FadeInImageState::reveal`].
///
/// In the default [`FadeInImageTransition::Sequential`] mode the placeholder
/// fades out first (`fadeOutDuration`/`fadeOutCurve`) and the target fades in
/// afterwards (`fadeInDuration`/`fadeInCurve`).
///
/// `placeholderScale`, the error builders, and semantic options are not
/// modelled.
pub struct FadeInImage {
    placeholder: Handle<Image>,
    image: Handle<Image>,
    fit: UiImageFit,
    placeholder_fit: Option<UiImageFit>,
    duration_secs: f32,
    fade_out_duration_secs: f32,
    curve: EasingCurve,
    fade_out_curve: EasingCurve,
    transition: FadeInImageTransition,
    style: UiStyle,
}

impl FadeInImage {
    /// Creates a fade-in image with Flutter's default 700 ms `easeIn` fade-in
    /// and 300 ms `easeOut` placeholder fade-out.
    #[must_use]
    pub fn new(placeholder: Handle<Image>, image: Handle<Image>) -> Self {
        Self {
            placeholder,
            image,
            fit: UiImageFit::Contain,
            placeholder_fit: None,
            duration_secs: FADE_IN_IMAGE_DEFAULT_DURATION_SECS,
            fade_out_duration_secs: FADE_IN_IMAGE_DEFAULT_FADE_OUT_DURATION_SECS,
            curve: EasingCurve::EaseIn,
            fade_out_curve: EasingCurve::EaseOut,
            transition: FadeInImageTransition::default(),
            style: UiStyle::default(),
        }
    }

    /// Sets the fade-in duration in seconds (`FadeInImage.fadeInDuration`).
    #[must_use]
    pub const fn duration(mut self, duration_secs: f32) -> Self {
        self.duration_secs = sanitize_duration(duration_secs);
        self
    }

    /// Sets the placeholder fade-out duration in seconds (`FadeInImage.fadeOutDuration`).
    #[must_use]
    pub const fn fade_out_duration(mut self, duration_secs: f32) -> Self {
        self.fade_out_duration_secs = sanitize_duration(duration_secs);
        self
    }

    /// Sets the fade-in curve (`FadeInImage.fadeInCurve`).
    #[must_use]
    pub const fn curve(mut self, curve: EasingCurve) -> Self {
        self.curve = curve;
        self
    }

    /// Sets the placeholder fade-out curve (`FadeInImage.fadeOutCurve`).
    #[must_use]
    pub const fn fade_out_curve(mut self, curve: EasingCurve) -> Self {
        self.fade_out_curve = curve;
        self
    }

    /// Sets the hand-over mode (`FadeInImage.transition`).
    #[must_use]
    pub const fn transition(mut self, transition: FadeInImageTransition) -> Self {
        self.transition = transition;
        self
    }

    /// Sets the fit mode applied to both images.
    #[must_use]
    pub const fn fit(mut self, fit: UiImageFit) -> Self {
        self.fit = fit;
        self
    }

    /// Sets a fit mode used only by the placeholder (`FadeInImage.placeholderFit`).
    #[must_use]
    pub const fn placeholder_fit(mut self, fit: UiImageFit) -> Self {
        self.placeholder_fit = Some(fit);
        self
    }
}

impl Styled for FadeInImage {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl IntoUiElement for FadeInImage {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            placeholder,
            image,
            fit,
            placeholder_fit,
            duration_secs,
            fade_out_duration_secs,
            curve,
            fade_out_curve,
            transition,
            style,
        } = self;

        let entity = style.spawn_node_entity(commands, parent);

        let mut placeholder_node = ImageNode::new(placeholder);
        let mut image_node = ImageNode::new(image);
        let placeholder_fills = placeholder_fit.unwrap_or(fit) == UiImageFit::Fill;
        if placeholder_fills {
            placeholder_node.image_mode = bevy::ui::widget::NodeImageMode::Stretch;
        }
        if fit == UiImageFit::Fill {
            image_node.image_mode = bevy::ui::widget::NodeImageMode::Stretch;
        }
        // The placeholder sizes the widget. A filling one also follows
        // a root that is larger or smaller than the image. The hidden
        // overflow lets it shrink below the image size; a `min_width`
        // of zero would do that too, but Bevy's image measure takes a
        // minimum as the size.
        let placeholder_layout = if placeholder_fills {
            Node {
                flex_grow: 1.0,
                overflow: Overflow::hidden(),
                align_self: AlignSelf::Stretch,
                ..Node::default()
            }
        } else {
            Node {
                flex_shrink: 0.0,
                ..Node::default()
            }
        };
        let placeholder_entity = commands
            .spawn((
                placeholder_layout,
                placeholder_node,
                UiOpacity(1.0),
                ChildOf(entity),
            ))
            .id();
        if placeholder_fills {
            commands
                .entity(placeholder_entity)
                .insert(UiImageFillMarker::default());
        }
        let image_entity = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    right: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    ..Node::default()
                },
                image_node,
                UiOpacity(0.0),
                ChildOf(entity),
            ))
            .id();

        commands.entity(entity).insert(FadeInImageState {
            image_entity,
            placeholder_entity,
            fade: TimedCurve::new(0.0, 0.0, 0.0, curve),
            placeholder_fade: TimedCurve::settled_at(1.0),
            duration_secs,
            curve,
            fade_out_duration_secs,
            fade_out_curve,
            transition,
            delay_secs: 0.0,
            image_opacity: 0.0,
            placeholder_opacity: 1.0,
        });
        attach_local_opacity(commands, entity, &style);
        entity
    }
}
