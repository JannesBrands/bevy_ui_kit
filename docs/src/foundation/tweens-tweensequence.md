# Tweens & TweenSequence

Tween types are stateless interpolation ranges used by timed animation states and host systems. `Tween::new(begin, end)` handles scalars and offers `transform(t)`, `evaluate(curve, t)`, and `reversed()`. `ColorTween` interpolates colours in sRGB, `IntTween` rounds to the nearest integer (half away from zero), `StepTween` floors, `SizeTween` interpolates `Vec2` extents, `RectTween` interpolates origin and size pairs, and `ConstantTween<T>` yields a fixed value. Endpoints are exact, and non-finite progress falls back to the start.

`TweenSequence<T>` combines weighted segments into one evaluator. Build it with `TweenSequence::new(Vec<TweenSequenceItem<T>>)` using `TweenSequenceItem::new(tween, weight)` or `TweenSequenceItem::constant(value, weight)`. Weights are normalized across the kept items, non-finite or non-positive weights are dropped, and the final interval ends exactly at `1.0`. `transform(t)` clamps progress to `0.0..=1.0` and evaluates the owning segment at local progress; an empty sequence returns `T::default()`. `item_count()`, `total_weight()`, and `intervals()` expose the normalized layout. `TweenSequence<f32>::flipped()` returns a `FlippedTweenSequence` whose `transform(t)` is `1 - sequence(1 - t)`, assuming sequence values lie in `0.0..=1.0`. The `Animatable<T>` trait is implemented for the built-in tween types so hosts can mix custom segments, but Flutter's curve-chaining syntax is not modelled.

The demo steps `t` from `0.00` to `1.00` in `0.25` increments, evaluating a fixed Flutter-style sequence (`0→1` over 50%, hold `1` over 20%, `1→0` over 30%), its flipped form, and `Tween(0→1)` with `EaseIn` at each sample. It prints all evaluated values and drives an `AnimatedBox` bar to `60 + 240 × sequence_value` pixels over `0.35 s` linear, so the bar animates to each sampled width. Under `UiMotionConfig`, timed states consuming tweens follow `ReducedMotionStyle::Scale` or `Snap`. These types only evaluate values; attach them to a `TweenAnimationState`, `TimedCurve`, or your own system to drive a UI property.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-tweens-tweensequence" title="Tweens & TweenSequence interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-tweens-tweensequence)

## Try it

Press **Step t +0.25** to advance through the five sample points and back to `0.00`. Compare the evaluated `Tween(0→1, easeIn)`, sequence, and flipped-sequence values in the status line, and watch the bar animate to each sampled width before confirming completion.

## Minimal example

```rust
use bevy_ui_foundation::motion::{TweenSequence, TweenSequenceItem};
use bevy_ui_foundation::prelude::Tween;

fn pulse_value(t: f32) -> f32 {
    let sequence = TweenSequence::new(vec![
        TweenSequenceItem::new(Tween::new(0.0, 1.0), 40.0),
        TweenSequenceItem::constant(1.0, 20.0),
        TweenSequenceItem::new(Tween::new(1.0, 0.0), 40.0),
    ]);
    sequence.transform(t)
}
```
