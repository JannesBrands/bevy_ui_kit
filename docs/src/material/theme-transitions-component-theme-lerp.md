# Theme Transitions & Component Theme Lerp

`Md3Theme::lerp(other, t)` is the pure value equivalent of Flutter's `ThemeData.lerp`. Endpoints are returned verbatim. Generation inputs such as `seed_color`, effective contrast, and text scale blend continuously, as do the free visual-density pair, the theme ink colours, and per-role overrides through their resolved scheme colours. Discrete fields flip at `t = 0.5`, including appearance mode, scheme variant, reduced-motion flag, layout direction, locale, tap-target policy, font family names, and semantic-token slots. Component themes implement `Md3ComponentThemeLerp` and are folded through `lerp_component_theme`: concrete colours, dp values, elevations, `ShapeSpec`s, and `Md3EdgeInsets` blend when both sides set them; token slots and one-sided fields flip at the midpoint.

`Md3ThemeTransition` makes that blend play at runtime. `Md3ThemeTransition::between_themes(&from, &to)` captures both full themes and defaults to `THEME_CHANGE_DURATION_SECS` (`200 ms`) with the fast-out-slow-in curve; `between_themes_with_duration` or `with_duration_secs` override the duration. Install the target `Md3Theme` resource first, then insert the transition. `advance_theme_transition_system`, registered by the core plugin directly before `sync_theme_colors_system`, steps the transition and publishes the blended theme into `Md3TransitionalTheme` and its scheme into `Md3TransitionalScheme` so colours, typography, elevation shadows, density, and effect runtimes move together. `current_theme`, `current_scheme`, `progress`, and `eased_progress` expose the current state. If the target theme sets `reduced_motion`, theme-built transitions snap to zero duration.

The demo's `Animate light / dark` button builds an `Md3ThemeTransition::between_themes` at the current duration, while `Cycle duration` steps through `0.6 s`, `1.2 s`, and `0.2 s`; `Toggle reduced motion` flips the flag and status note, though the demo reapplies its explicit duration on switches. A preview scrubs `lerp_component_theme` from `0.0` to `1.0`, updating box colour, elevation, radius, and readout, while `Scrub Md3Theme::lerp` cycles a summary between light baseline and dark ocean themes. The older scheme-only `Md3ThemeTransition::new` constructors are deprecated because they publish no full theme blend; spawn-time style snapshots still resolve when a widget is created.

## Interactive demo

<iframe src="../../demo/material/?sample=material-theme-transitions-component-theme-lerp" title="Theme Transitions & Component Theme Lerp interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-theme-transitions-component-theme-lerp)

## Try it

Trigger a theme switch and watch bound semantic tokens blend rather than snap. Cycle the transition duration, scrub the component-theme lerp and `Md3Theme::lerp` to inspect their readouts, and toggle reduced motion to see the reported snap policy.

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
