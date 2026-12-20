# ThemeScope

`ThemeScope` is the Bevy counterpart of Flutter's nested `Theme` widget. It is a component wrapping an `Md3Theme`, and every entity at or below that entity in the `ChildOf` hierarchy resolves the scoped theme instead of the global `Md3Theme` resource. Nesting scopes works like nested `Theme` widgets: the nearest `ThemeScope` on the ancestor chain wins. Resolution precedence for a themed entity is the nearest scope, then a published transitional theme or scheme from a running `Md3ThemeTransition`, then the global `Md3Theme` resource. Entities outside every scope keep resolving the global resource unchanged.

Inserting, mutating, or removing a `ThemeScope`, or reparenting an entity into or out of a scoped subtree, re-resolves the affected descendants in the same frame through the foundational syncs and the effect runtimes. That includes themed colour bindings, typography, elevation shadows, touch-target density, ripples, shape morph, and button repaints. `nearest_theme_scope`, `theme_for_entity`, and `theme_for_spawn_parent` expose the same lookup to host code; builder spawn methods still receive an explicit `&Md3Theme`, so World hosts should call a builder's `spawn_scoped` variant or pass `theme_for_spawn_parent`'s result. The ancestor walk is bounded by `MAX_THEME_CONTEXT_DEPTH` (`256`).

The demo places an outer dark, ocean-seeded scope inside a global-theme panel and nests a light, rose-seeded scope inside it; each level renders bound surface text and three role swatches, with a filled action and progress indicator in the outer scope and a tonal action in the nested scope. Controls toggle outer and nested appearance, cycle outer and nested seeds, and cycle the global seed; only the affected subtree repaints, and the nested scope demonstrates that the nearest scope wins. Scopes only affect Material's themed syncs and effect runtimes, not arbitrary host systems that query the global resource directly.

## Interactive demo

<iframe src="../../demo/material/?sample=material-themescope" title="ThemeScope interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-themescope)

## Try it

Toggle the outer or nested appearance, or cycle either scope's seed, and watch only that subtree repaint while the status pill reports the change. Cycle the global seed and confirm the scoped panels keep their own appearance and seeds; note the nested scope's light rose palette overrides the outer dark ocean scope.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::{
    Md3Theme, SemanticToken, ThemeBackgroundColor, ThemeMode, ThemeScope,
};

fn spawn_scoped_panel(mut commands: Commands) {
    let dark = Md3Theme::default().with_mode(ThemeMode::Dark);
    commands.spawn(ThemeScope::new(dark)).with_children(|parent| {
        parent.spawn((
            Node::default(),
            ThemeBackgroundColor::new(SemanticToken::Surface),
        ));
    });
}
```
