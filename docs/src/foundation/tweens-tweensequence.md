# Tweens & TweenSequence

Tween types are stateless interpolation ranges. Use them in timed animation states or your own systems to evaluate a value at progress `t`.

## Usage

`Tween::new(begin, end)` handles scalars. It offers `transform(t)`, `evaluate(curve, t)`, and `reversed()`. Endpoints are exact. Non-finite progress falls back to the start.

Build `TweenSequence<T>` with `TweenSequence::new(Vec<TweenSequenceItem<T>>)`. Use `TweenSequenceItem::new(tween, weight)` or `TweenSequenceItem::constant(value, weight)` for segments.

These types only evaluate values. Attach them to a `TweenAnimationState`, `TimedCurve`, or your own system to drive a UI property.

## Options

Built-in tween types:

- `ColorTween` interpolates colours in sRGB.
- `IntTween` rounds to the nearest integer (half away from zero).
- `StepTween` floors.
- `SizeTween` interpolates `Vec2` extents.
- `RectTween` interpolates origin and size pairs.
- `ConstantTween<T>` yields a fixed value.

The `Animatable<T>` trait is implemented for the built-in tween types. So hosts can mix custom segments.

## Behaviour

`TweenSequence<T>` combines weighted segments into one evaluator. Weights are normalized across the kept items. Non-finite or non-positive weights are dropped. The final interval ends exactly at `1.0`.

`transform(t)` clamps progress to `0.0..=1.0`. It evaluates the owning segment at local progress. An empty sequence returns `T::default()`. `item_count()`, `total_weight()`, and `intervals()` expose the normalized layout.

`TweenSequence<f32>::flipped()` returns a `FlippedTweenSequence`. Its `transform(t)` is `1 - sequence(1 - t)`. This assumes sequence values lie in `0.0..=1.0`.

Under `UiMotionConfig`, timed states consuming tweens follow `ReducedMotionStyle::Scale` or `Snap`.

The demo steps `t` from `0.00` to `1.00` in `0.25` increments. At each sample it evaluates a fixed Flutter-style sequence (`0→1` over `50%`, hold `1` over `20%`, `1→0` over `30%`), its flipped form, and `Tween(0→1)` with `EaseIn`. It prints all evaluated values. It drives an `AnimatedBox` bar to `60 + 240 × sequence_value` pixels over `0.35 s` linear. So the bar animates to each sampled width.

## Limitations

Flutter's curve-chaining syntax is not modelled.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-tweens-tweensequence" title="Tweens & TweenSequence interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-tweens-tweensequence)

## Try it

1. Press **Step t +0.25**. Advance through the five sample points and back to `0.00`.
2. Compare the evaluated `Tween(0→1, easeIn)`, sequence, and flipped-sequence values in the status line.
3. Watch the bar animate to each sampled width. Confirm completion.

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
