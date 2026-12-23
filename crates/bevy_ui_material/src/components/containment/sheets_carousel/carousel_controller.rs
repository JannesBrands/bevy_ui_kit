//! `CarouselController` equivalent: the initial-item handle and the
//! programmatic `animateToItem`/`jumpToItem` requests of a carousel.
//!
//! Flutter's `CarouselController` (`carousel.dart:1900-1905`) is a
//! `ScrollController` host code creates once, passes to the widget,
//! and later drives with `animateToItem(index)`
//! (`carousel.dart:1958-1983`, 300 ms `Curves.ease` by default).
//!
//! In this ECS crate the controller is a component
//! ([`Md3CarouselController`]) carrying `initial_item`: pass it (or
//! the builder's `initial_item` shorthand) at spawn so weighted
//! carousels start with the initial item in the maximum-weight slot
//! (`initialItem - firstMaxWeightIndex` leading deduction,
//! `carousel.dart:588-599`).
//!
//! Programmatic moves trigger the [`Md3CarouselAnimateToItem`] entity
//! event on the carousel, which the carousel root observes at spawn.
//! That is the same trigger pattern as the existing tap/keyboard
//! paging, on top of the foundation `ScrollViewState` animation (no
//! parallel scroll engine).

use crate::core::events::Md3CarouselAnimateToItem;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy_ui_foundation::EasingCurve;

/// Controller handle of a Material Design 3 carousel.
///
/// Mirrors Flutter's `CarouselController` (`carousel.dart:1900`):
/// created with an `initial_item` (default 0) and optionally passed
/// to [`super::carousel::Md3Carousel::controller`] at spawn.
///
/// The spawn inserts this component on the carousel entity, so hosts
/// can read the initial item back and drive the carousel through
/// [`Self::animate_to_item`]/[`Self::jump_to_item`]. Those trigger
/// [`Md3CarouselAnimateToItem`] on the entity they are handed, exactly
/// like Flutter's attached controller animating its position.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Md3CarouselController {
    /// Item occupying the primary position when the carousel is
    /// first displayed (Flutter `initialItem`,
    /// `carousel.dart:1904-1905`).
    ///
    /// For weighted carousels this is the item that expands to the
    /// maximum weight (`carousel.dart:98-104,588-599`).
    pub initial_item: usize,
}

impl Md3CarouselController {
    /// Creates a controller whose `initial_item` is `initial_item`.
    #[must_use]
    pub const fn new(initial_item: usize) -> Self {
        Self { initial_item }
    }

    /// Sets the initial item.
    #[must_use]
    pub const fn with_initial_item(mut self, initial_item: usize) -> Self {
        self.initial_item = initial_item;
        self
    }

    /// Queues an `animateToItem` flight of `carousel` to `index`
    /// over Flutter's defaults (300 ms, `Curves.ease`,
    /// `carousel.dart:1960-1961`) by triggering
    /// [`Md3CarouselAnimateToItem`] on it.
    ///
    /// Does nothing visible when the entity is not a carousel (the
    /// event has no observer there), matching Flutter's unattached
    /// controller.
    pub fn animate_to_item(&self, commands: &mut Commands, carousel: Entity, index: usize) {
        commands.trigger(Md3CarouselAnimateToItem::new(carousel, index));
    }

    /// Queues an `animateToItem` flight with an explicit duration
    /// and curve (Flutter's named parameters,
    /// `carousel.dart:1959-1962`).
    pub fn animate_to_item_timed(
        &self,
        commands: &mut Commands,
        carousel: Entity,
        index: usize,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        commands.trigger(
            Md3CarouselAnimateToItem::new(carousel, index)
                .with_duration_secs(duration_secs)
                .with_curve(curve),
        );
    }

    /// Jumps `carousel` to `index` instantly (the duration-0
    /// `animateToItem`; Flutter hosts use `jumpTo` on the
    /// controller's position for the same effect).
    pub fn jump_to_item(&self, commands: &mut Commands, carousel: Entity, index: usize) {
        commands.trigger(Md3CarouselAnimateToItem::jump(carousel, index));
    }
}

/// Queues an `animateToItem` flight of `carousel` to `index` over
/// Flutter's defaults (300 ms, `Curves.ease`) without a controller
/// value.
///
/// Equivalent to `Md3CarouselController::animate_to_item`.
pub fn animate_carousel_to_item(commands: &mut Commands, carousel: Entity, index: usize) {
    commands.trigger(Md3CarouselAnimateToItem::new(carousel, index));
}

/// Queues an `animateToItem` flight with an explicit duration and
/// curve for `carousel` (Flutter's named parameters,
/// `carousel.dart:1959-1962`).
pub fn animate_carousel_to_item_timed(
    commands: &mut Commands,
    carousel: Entity,
    index: usize,
    duration_secs: f32,
    curve: EasingCurve,
) {
    commands.trigger(
        Md3CarouselAnimateToItem::new(carousel, index)
            .with_duration_secs(duration_secs)
            .with_curve(curve),
    );
}

/// Jumps `carousel` to `index` instantly (duration-0
/// `animateToItem`).
pub fn jump_carousel_to_item(commands: &mut Commands, carousel: Entity, index: usize) {
    commands.trigger(Md3CarouselAnimateToItem::jump(carousel, index));
}
