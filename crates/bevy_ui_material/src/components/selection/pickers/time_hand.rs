//! Dial hand tween advance for spawned time pickers (split from
//! `time_visuals`): the travelling selected circle follows the hand.

use super::common::{DIAL_HAND_SECS, TIME_DIAL_CENTER_DOT_DP, angle_lerp, spawn_picker_text};
use super::time_dial_spawn::{dial_hand_geometry_with, write_dial_hand};
use super::time_state::{Md3TimePickerField, Md3TimePickerState};
use super::time_visuals::{
    Md3TimeDialDigit, Md3TimeDialHand, Md3TimeDialLayout, Md3TimeDialNeighbourClip,
    Md3TimeDialNeighbourClone, TimePickerVisuals,
};
use crate::foundations::theme::{Md3Theme, ThemeTextColor};
use crate::foundations::typography::TypeScaleToken;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::Commands;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::ui::{
    AlignItems, BorderRadius, Display, JustifyContent, Node, PositionType, UiTransform, Val, Val2,
    ZIndex,
};

/// Formats one dial marker label exactly as the dial spawn does
/// (hour `0` shows `00`, other hours one or two digits; minutes are
/// zero-padded two-digit).
fn dial_digit_label(field: Md3TimePickerField, value: u8) -> String {
    if field.is_hour() && value != 0 {
        value.to_string()
    } else {
        format!("{value:02}")
    }
}

/// Returns the ring fraction (`0..1`, clockwise from 12) of a dial
/// marker value, mirroring the spawn positions.
fn dial_fraction(field: Md3TimePickerField, value: u8) -> f32 {
    if field.is_hour() {
        f32::from(value % 12) / 12.0
    } else {
        f32::from(value) / 60.0
    }
}

impl TimePickerVisuals<'_, '_> {
    /// Paints the selected circle the way `_DialPainter` does: the
    /// labels under it are repainted in the selected colour, clipped to
    /// the circle, wherever the circle currently is. `drift` is the
    /// circle's offset from the selected marker's home (zero at rest).
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive reconciliation of one selected circle"
    )]
    pub(super) fn paint_selector(
        &mut self,
        picker: Entity,
        field: Md3TimePickerField,
        layout: Md3TimeDialLayout,
        theme: &Md3Theme,
        drift: Vec2,
        show: bool,
        commands: &mut Commands,
    ) {
        let digits: Vec<(Entity, u8, bool, Vec<Entity>)> = self
            .digits
            .iter()
            .filter(|(_, d, ..)| d.picker == picker && d.field == field)
            .map(|(e, d, _, i, _, children, ..)| {
                (e, d.value, i.selected, children.iter().copied().collect())
            })
            .collect();
        let is_24h = digits.len() > 12;
        let home_of = |value: u8| -> Vec2 {
            let radius = if is_24h && field.is_hour() && value >= 12 {
                layout.inner_radius_dp
            } else {
                layout.radius_dp
            };
            let angle = dial_fraction(field, value) * core::f32::consts::TAU;
            Vec2::new(radius * angle.sin(), -radius * angle.cos())
        };
        let selected = digits
            .iter()
            .find(|(_, _, selected, _)| *selected && show)
            .map(|(e, v, ..)| (*e, *v));
        let moving = drift.length_squared() > 1.0e-4;
        // The builder-stamped picker theme wins over the resource's.
        let picker_theme = self
            .effective_themes
            .get(picker)
            .ok()
            .map(|stamp| stamp.data.clone())
            .or_else(|| theme.time_picker_theme.clone())
            .unwrap_or_default();
        let (_, selected_token) = picker_theme.dial_digit_colors(true);
        let (_, plain_token) = picker_theme.dial_digit_colors(false);
        let scheme = theme.color_scheme();

        // The selected marker carries the circle: its own label stays at
        // its home in the plain colour while the circle is away.
        for (entity, _, _, children) in &digits {
            let carries = selected.is_some_and(|(e, _)| e == *entity);
            commands
                .entity(*entity)
                .try_insert(ZIndex(i32::from(carries)));
            for child in children {
                let Ok((_, _, mut color, theme_color, ..)) = self.texts.get_mut(*child) else {
                    continue;
                };
                let token = if carries && !moving {
                    selected_token
                } else {
                    plain_token
                };
                color.0 = scheme.color(token);
                match theme_color {
                    Some(mut theme_color) => theme_color.0 = token,
                    None => {
                        commands
                            .entity(*child)
                            .try_insert(ThemeTextColor::new(token));
                    }
                }
                let back = if carries { -drift } else { Vec2::ZERO };
                commands
                    .entity(*child)
                    .try_insert(UiTransform::from_translation(Val2::new(
                        Val::Px(back.x),
                        Val::Px(back.y),
                    )));
            }
        }

        let mut clip = None;
        for (clip_entity, _, parent, mut node) in &mut self.neighbour_clips {
            if !digits.iter().any(|(e, ..)| *e == parent.parent()) {
                continue;
            }
            let carries = selected.is_some_and(|(e, _)| e == parent.parent());
            if carries {
                clip = Some(clip_entity);
            }
            node.display = if carries {
                Display::Flex
            } else {
                Display::None
            };
        }
        let (Some((_, selected_value)), Some(clip)) = (selected, clip) else {
            return;
        };
        let circle = home_of(selected_value) + drift;
        let desired: Vec<(u8, Vec2)> = digits
            .iter()
            .filter(|(_, value, ..)| moving || *value != selected_value)
            .map(|(_, value, ..)| (*value, home_of(*value) - circle))
            .filter(|(_, offset)| offset.length() < layout.digit_dp)
            .collect();
        let mut existing = Vec::new();
        for (entity, clone, parent, mut node) in &mut self.neighbour_clones {
            if parent.parent() != clip {
                continue;
            }
            match desired.iter().find(|(value, _)| *value == clone.value) {
                Some((value, offset)) => {
                    node.left = Val::Px(offset.x);
                    node.top = Val::Px(offset.y);
                    existing.push(*value);
                }
                None => commands.entity(entity).try_despawn(),
            }
        }
        for (value, offset) in desired {
            if existing.contains(&value) {
                continue;
            }
            let wrapper = commands
                .spawn((
                    Md3TimeDialNeighbourClone { field, value },
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(offset.x),
                        top: Val::Px(offset.y),
                        width: Val::Px(layout.digit_dp),
                        height: Val::Px(layout.digit_dp),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..Node::default()
                    },
                    Pickable::IGNORE,
                    ChildOf(clip),
                ))
                .id();
            spawn_picker_text(
                commands,
                wrapper,
                theme,
                dial_digit_label(field, value),
                selected_token,
                picker_theme
                    .dial_text_style
                    .unwrap_or(TypeScaleToken::TitleMedium),
            );
        }
    }

    /// Puts the hand on the state's value without a tween: Flutter's
    /// dial sets both ends of its tween to the pointer while tapping or
    /// dragging (`_updateThetaForPan`). The finished run is left for
    /// [`Self::advance_hands`] to settle the selected circle.
    pub(super) fn snap_hands(&mut self, picker: Entity, state: &Md3TimePickerState) {
        let Some(layout) = self
            .dials
            .iter()
            .find_map(|(_, dial, layout, _)| (dial.picker == picker).then_some(*layout))
        else {
            return;
        };
        let (_, _, _, height, angle) = dial_hand_geometry_with(*state, layout);
        for (_, hand, mut node, mut transform, animation) in &mut self.hands {
            if hand.picker != picker {
                continue;
            }
            write_dial_hand(&mut node, &mut transform, angle, height, layout);
            if let Some(mut animation) = animation {
                animation.from_angle = angle;
                animation.to_angle = angle;
                animation.from_length = height;
                animation.to_length = height;
                animation.base_radius_dp = layout.radius_dp;
                animation.elapsed = DIAL_HAND_SECS;
                animation.active = true;
            }
        }
    }

    /// Advances every in-flight dial hand tween by one frame.
    ///
    /// The hand tweens angle and length over 200 ms on `standardEasing`
    /// (`time_picker.dart:1162-1171`); the angle takes the shortest arc, so
    /// 11 o'clock to 1 o'clock rotates through 12 instead of sweeping the
    /// long way round. Reduced Motion snaps to the target stop.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive tween step: hand interpolation plus the travelling selected circle"
    )]
    pub(super) fn advance_hands(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        theme: Option<&Md3Theme>,
        commands: &mut Commands,
    ) {
        let layouts: Vec<(Entity, Md3TimeDialLayout, Md3TimePickerField)> = self
            .dials
            .iter()
            .map(|(_, dial, layout, _)| (dial.picker, *layout, dial.field))
            .collect();
        // Circles to repaint (the digit queries borrow other fields of
        // `self`).
        let mut circles = Vec::new();
        for (_, hand, mut node, mut transform, animation) in &mut self.hands {
            let (layout, rendered_field) = layouts
                .iter()
                .find(|(picker, _, _)| *picker == hand.picker)
                .map_or(
                    (Md3TimeDialLayout::inline(), Md3TimePickerField::Hour),
                    |(_, layout, field)| (*layout, *field),
                );
            let Some(mut animation) = animation else {
                continue;
            };
            if !animation.active {
                continue;
            }
            let (angle, length, finished) = if reduced_motion || !dt_secs.is_finite() {
                animation.active = false;
                (animation.to_angle, animation.to_length, true)
            } else {
                animation.elapsed += dt_secs.max(0.0);
                let t = (animation.elapsed / DIAL_HAND_SECS).clamp(0.0, 1.0);
                if t >= 1.0 {
                    animation.active = false;
                    (animation.to_angle, animation.to_length, true)
                } else {
                    let eased = bevy_ui_foundation::EasingCurve::FastOutSlowIn.ease(t);
                    (
                        angle_lerp(animation.from_angle, animation.to_angle, eased),
                        f32::mul_add(
                            animation.to_length - animation.from_length,
                            eased,
                            animation.from_length,
                        ),
                        false,
                    )
                }
            };
            // A container animation may have shrunk the dial
            // layout since the tween captured its lengths; scale
            // them by the current outer radius so the hand still
            // ends on the ring.
            let length_scale = if animation.base_radius_dp > 0.0 {
                layout.radius_dp / animation.base_radius_dp
            } else {
                1.0
            };
            let length = length * length_scale;
            write_dial_hand(&mut node, &mut transform, angle, length, layout);
            // Flutter paints the selected circle at the animated hand
            // position: move the active marker along with it.
            let has_24 = self
                .digits
                .iter()
                .filter(|(_, d, ..)| d.picker == hand.picker && d.field == rendered_field)
                .count()
                > 12;
            let Some((entity, value)) = self
                .digits
                .iter()
                .find(|(_, d, _, i, ..)| {
                    d.picker == hand.picker && d.field == rendered_field && i.selected
                })
                .map(|(e, d, ..)| (e, d.value))
            else {
                continue;
            };
            let drift = if finished {
                Vec2::ZERO
            } else {
                let radius = if has_24 && rendered_field.is_hour() && value >= 12 {
                    layout.inner_radius_dp
                } else {
                    layout.radius_dp
                };
                let home = dial_fraction(rendered_field, value) * core::f32::consts::TAU;
                Vec2::new(
                    length.mul_add(angle.sin(), -(radius * home.sin())),
                    length.mul_add(-angle.cos(), radius * home.cos()),
                )
            };
            circles.push((entity, hand.picker, rendered_field, layout, drift));
        }
        for (entity, picker, field, layout, drift) in circles {
            if let Ok((.., mut transform)) = self.digits.get_mut(entity) {
                transform.translation = Val2::new(Val::Px(drift.x), Val::Px(drift.y));
            }
            if let Some(theme) = theme {
                self.paint_selector(picker, field, layout, theme, drift, true, commands);
            }
        }
    }
}

/// Queues one animation frame of dial-layout shrinking: the
/// layout diameter, radii and marker positions follow the
/// animated container height like Flutter's dial painter.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive per-frame dial layout shrink (radii, markers, hand, clones)"
)]
pub(super) fn queue_dial_shrink(
    commands: &mut Commands,
    dial_entity: Entity,
    scale: f32,
    margin_top: f32,
) {
    commands.queue(move |world: &mut bevy::ecs::world::World| {
        // Flutter's dial painter recomputes from the
        // current box size every frame: the disc radius
        // follows the box, labels sit at
        // `dialRadius - 28` keeping their glyph size, and
        // the selected marker keeps its constant size.
        // Mirror that by shrinking the dial layout itself
        // (no transform scale) and repositioning the
        // markers for the animated diameter.
        let diameter = 256.0 * scale;
        // Flutter's painter clamps the label radius at its 50dp
        // minimum (`_kTimePickerDialMinRadius`) and the inner
        // radius at 0 (`time_picker.dart` `_DialPainter`).
        let radius = (diameter / 2.0 - 28.0).max(50.0);
        let inner_radius = (radius - 28.0).max(0.0);
        let digit_dp = {
            let Some(mut layout) = world.get_mut::<Md3TimeDialLayout>(dial_entity) else {
                return;
            };
            let digit_dp = layout.digit_dp;
            layout.diameter_dp = diameter;
            layout.radius_dp = radius;
            layout.inner_radius_dp = inner_radius;
            digit_dp
        };
        if let Some(mut transform) = world.get_mut::<UiTransform>(dial_entity) {
            transform.scale = Vec2::ONE;
            transform.translation = Val2::ZERO;
        }
        if let Some(mut node) = world.get_mut::<Node>(dial_entity) {
            node.margin.top = Val::Px(margin_top);
            node.width = Val::Px(diameter);
            node.height = Val::Px(diameter);
            node.min_width = Val::Px(diameter);
            node.min_height = Val::Px(diameter);
            node.border_radius = BorderRadius::all(Val::Px(diameter / 2.0));
        }
        let children: Vec<Entity> = world
            .get::<Children>(dial_entity)
            .map_or_else(Vec::new, |children| children.iter().copied().collect());
        let digit_count = children
            .iter()
            .filter(|child| world.get::<Md3TimeDialDigit>(**child).is_some())
            .count();
        let is_24h = digit_count > 12;
        let center = diameter / 2.0;
        let half_digit = digit_dp / 2.0;
        for child in children {
            if let Some(digit) = world.get::<Md3TimeDialDigit>(child).copied() {
                let radius_used = if is_24h && digit.field.is_hour() && digit.value >= 12 {
                    inner_radius
                } else {
                    radius
                };
                let fraction = if digit.field.is_hour() {
                    f32::from(digit.value % 12) / 12.0
                } else {
                    f32::from(digit.value) / 60.0
                };
                let angle = fraction * core::f32::consts::TAU;
                if let Some(mut node) = world.get_mut::<Node>(child) {
                    node.left = Val::Px(radius_used.mul_add(angle.sin(), center) - half_digit);
                    node.top = Val::Px(radius_used.mul_add(-angle.cos(), center) - half_digit);
                }
                // Neighbour clones under this marker's clip follow
                // the new radii (their offsets are centre deltas).
                let centre_of = |value: u8| -> (f32, f32) {
                    let r = if is_24h && digit.field.is_hour() && value >= 12 {
                        inner_radius
                    } else {
                        radius
                    };
                    let a = dial_fraction(digit.field, value) * core::f32::consts::TAU;
                    (r * a.sin(), -r * a.cos())
                };
                let (sel_x, sel_y) = centre_of(digit.value);
                let grandchildren: Vec<Entity> = world
                    .get::<Children>(child)
                    .map_or_else(Vec::new, |c| c.iter().copied().collect());
                for grandchild in grandchildren {
                    if world.get::<Md3TimeDialNeighbourClip>(grandchild).is_none() {
                        continue;
                    }
                    let wrappers: Vec<Entity> = world
                        .get::<Children>(grandchild)
                        .map_or_else(Vec::new, |c| c.iter().copied().collect());
                    for wrapper in wrappers {
                        if let Some(clone) =
                            world.get::<Md3TimeDialNeighbourClone>(wrapper).copied()
                        {
                            let (nx, ny) = centre_of(clone.value);
                            if let Some(mut node) = world.get_mut::<Node>(wrapper) {
                                node.left = Val::Px(nx - sel_x);
                                node.top = Val::Px(ny - sel_y);
                            }
                        }
                    }
                }
            } else if let Some(hand) = world.get::<Md3TimeDialHand>(child).copied() {
                // The finished hand keeps its settled
                // length/position in the hand system; rewrite
                // it for the animated diameter so it still
                // spans centre to ring.
                if let (Some(state), Some(layout)) = (
                    world.get::<Md3TimePickerState>(hand.picker).copied(),
                    world.get::<Md3TimeDialLayout>(dial_entity).copied(),
                ) {
                    let (left, top, width, length, angle) = dial_hand_geometry_with(state, layout);
                    if let Some(mut node) = world.get_mut::<Node>(child) {
                        node.left = Val::Px(left);
                        node.top = Val::Px(top);
                        node.width = Val::Px(width);
                        node.height = Val::Px(length);
                    }
                    if let Some(mut transform) = world.get_mut::<UiTransform>(child) {
                        transform.rotation = bevy::math::Rot2::radians(angle);
                    }
                }
            } else if world.get::<Md3TimeDialHand>(child).is_none()
                && let Some(mut node) = world.get_mut::<Node>(child)
            {
                // The centre dot (the only dial child with
                // neither marker) recentres on the box.
                let dot_offset = (diameter - TIME_DIAL_CENTER_DOT_DP) / 2.0;
                node.left = Val::Px(dot_offset);
                node.top = Val::Px(dot_offset);
            }
        }
    });
}
