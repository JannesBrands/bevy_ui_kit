# Theme Transitions & Component Theme Lerp

`Md3Theme::lerp(other, t)` blends two themes as pure values. It mirrors Flutter's `ThemeData.lerp`. `Md3ThemeTransition` plays that blend at runtime. Use them when a theme change should blend instead of snap.

## Usage

Call `Md3Theme::lerp(other, t)` for a pure blend. Endpoints return verbatim.

For runtime playback, install the target `Md3Theme` resource first. Then insert the transition.

The core plugin registers `advance_theme_transition_system` directly before `sync_theme_colors_system`. The system steps the transition and publishes the blend.

## Options

| Method | Effect |
|---|---|
| `Md3Theme::lerp(other, t)` | Blend two themes at `t` |
| `lerp_component_theme` | Fold component themes through `Md3ComponentThemeLerp` |
| `Md3ThemeTransition::between_themes(&from, &to)` | Capture both themes; default `200 ms` |
| `between_themes_with_duration` | Override the duration |
| `with_duration_secs` | Override the duration |
| `current_theme` | Read the current blended theme |
| `current_scheme` | Read the current blended scheme |
| `progress` | Read raw progress |
| `eased_progress` | Read eased progress |

The default duration is `THEME_CHANGE_DURATION_SECS` (`200 ms`), with the fast-out-slow-in curve.

## Behaviour

### Md3Theme::lerp

- `seed_color`, effective contrast, and text scale blend continuously.
- The free visual-density pair blends continuously.
- Theme ink colours blend continuously.
- Per-role overrides blend through their resolved scheme colours.
- Discrete fields flip at `t = 0.5`: appearance mode, scheme variant, and reduced-motion flag.
- Discrete fields also flip: layout direction, locale, tap-target policy, font family names, and semantic-token slots.

### Component themes

Component themes implement `Md3ComponentThemeLerp`.

- Concrete colours, `dp` values, and elevations blend when both sides set them.
- `ShapeSpec`s and `Md3EdgeInsets` blend when both sides set them.
- Token slots flip at the midpoint.
- One-sided fields flip at the midpoint.

### Runtime transition

- The system publishes the blended theme into `Md3TransitionalTheme`.
- It publishes the scheme into `Md3TransitionalScheme`.
- Colours, typography, elevation shadows, density, and effect runtimes move together.
- If the target theme sets `reduced_motion`, theme-built transitions snap to zero duration.
- Spawn-time style snapshots still resolve when a widget is created.

## Limitations

The older scheme-only `Md3ThemeTransition::new` constructors are deprecated. They publish no full theme blend.

## Interactive demo

<iframe src="../../demo/material/?sample=material-theme-transitions-component-theme-lerp" title="Theme Transitions & Component Theme Lerp interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-theme-transitions-component-theme-lerp)

## Try it

- Trigger a theme switch. Watch bound semantic tokens blend rather than snap.
- Use `Animate light / dark`. It builds `Md3ThemeTransition::between_themes` at the current duration.
- Use `Cycle duration`. It steps through `0.6 s`, `1.2 s`, and `0.2 s`.
- Use `Toggle reduced motion`. It flips the flag and status note.
- Note the demo reapplies its explicit duration on switches.
- Scrub `lerp_component_theme` from `0.0` to `1.0`.
- Watch box colour, elevation, radius, and readout update.
- Use `Scrub Md3Theme::lerp`. It cycles a summary between light baseline and dark ocean themes.
- Toggle reduced motion to see the reported snap policy.

## Minimal example

```rust
use bevy_ui_material::{
    Md3Theme, Md3ThemeTransition, ThemeMode, THEME_CHANGE_DURATION_SECS,
};

let from = Md3Theme::default();
let to = from.clone().with_mode(ThemeMode::Dark);
let mut transition = Md3ThemeTransition::between_themes(&from, &to);
assert_eq!(transition.duration_secs(), THEME_CHANGE_DURATION_SECS);
transition.advance(THEME_CHANGE_DURATION_SECS / 2.0);
let _mid_theme = transition.current_theme();
let _mid_scheme = transition.current_scheme();
```
