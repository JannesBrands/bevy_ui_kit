# Widget parity

Compares single widgets of the kits with the same stock Flutter widgets, by
their rendered pixels.

| Path | Content |
|---|---|
| `cases.json` | The cases: canvas size and the steps that both sides replay. An optional `system` field (`"material"`, the default, or `"cupertino"`) selects the design system of the case |
| `flutter/` | Renders the reference. `lib/cases.dart` holds one widget per Material case, `lib/cupertino_cases.dart` one per Cupertino case, `lib/faults.dart` and `lib/cupertino_faults.dart` the deliberate mistakes |
| `reference/` | Flutter images, `<case>/<shot>.png` |
| `known.toml` | Differences that are accepted for now, each with its reason |
| `faults/` | Flutter images with one deliberate mistake each, `<case>/<shot>/<fault>.png` |

## Rules

- `cases.dart` contains stock widgets with their defaults. Never style a widget
  until it looks like the kit, that hides the difference.
- The kit side uses the public builders with their defaults as well.
- Only painted pixels count. Neither side reports values about itself.
- The comparison must report every image in `faults/`. Add a fault whenever a
  mistake in the kit was missed.

## Canvas

Both sides render a case like this:

- Logical size from `cases.json`, device pixel ratio 2.
- Light Material theme generated from the seed `#6750A4`, font Inter, Android
  defaults (standard visual density, padded tap targets), animations on.
  Cupertino cases instead run in a stock `CupertinoApp` with its default
  theme on the iOS platform: Cupertino's default text styles ask for the
  `CupertinoSystemText`/`CupertinoSystemDisplay` families, under which the
  Flutter recorder registers the same Inter file the kit side loads.
- The widget sits at (24, 24) from the top left with loose constraints. The
  free width is the canvas width minus 48.
- The background is the `surface` colour (Material) or the Cupertino
  scaffold colour (`systemBackground`).
- One second passes before the first step.

A Material case can change this with optional fields:

| Field | Effect |
|---|---|
| `widget` | Renders the builder of that name; without it the builder is named like the case |
| `"brightness": "dark"` | The dark theme |
| `"theme": "baseline"` | The default theme without a seed, on both sides |
| `"dpr"` | 1, 2 (default) or 3 pixels per logical pixel |
| `"focus_ring": false` | The kit paints no keyboard focus ring. Flutter has none, and the ring is so large that its entry would hide what is inside it; keep the ring in at least one case |
| `"direction": "rtl"` | Renders the case in a right-to-left theme (Flutter `Directionality`, kit theme direction) |

## Steps

Positions are logical pixels of the canvas. The mouse does not exist before
the first `move`.

| Step | Meaning |
|---|---|
| `{"move": [x, y]}` | Mouse moves |
| `{"down": [x, y]}`, `{"up": [x, y]}` | Primary mouse button |
| `{"touch_down": [x, y]}`, `{"touch_move": [x, y]}`, `{"touch_up": [x, y]}` | One finger |
| `{"key": "Tab"}` | Key pressed and released: `Tab`, `Enter`, `Space` or an arrow (`ArrowLeft`, ...) |
| `{"type": "text"}` | Text input into the focused field |
| `{"wait": ms}` | Time passes in frames of 10 ms |
| `{"shot": "name"}` | Saves `<case>/<name>.png`; no time passes |

## Recording the reference

Needs Flutter 3.50.4. Two runs give identical files.

```bash
cd tools/widget_parity/flutter
flutter pub get
flutter test test/record_test.dart
```

## Comparing

Render the kit side, then compare. The first command needs a display and a
Vulkan driver; `xvfb-run` and lavapipe are enough.

```bash
cargo run -p material-design-3-examples --example widget_parity -- --out /tmp/kit
cargo run -p xtask -- widget-parity /tmp/kit --report /tmp/report.html
```

The kit side runs one app per design system (the two plugins share the
foundation layer, so they never run in one app): a run whose selection
mixes systems re-invokes the same binary once per system behind the
same command line. Both commands take `--case <id>`, repeated as needed, to
check only those cases.

The report shows both pictures of every shot with the differences marked.

Four measures are compared, and each finding and entry in `known.toml`
carries the largest value of each:

| Value | Measures | Finds |
|---|---|---|
| `shape` | Whether a pixel has a similar colour within one pixel around it in the other picture | Geometry, glyphs, edges, text colour |
| `tone` | The mean colour of a small area | State layers, shadows, opacity |
| `hue` | The mean difference between the colour channels in a smaller area, so grey is zero at any brightness | A wrong colour of a thin line or a glyph |
| `gap` | Single pixels inside an area that is evenly filled in the reference; only reported where the other three find nothing | Hairlines, such as the seams of a shape built from several parts |

The command fails if a difference is not in `known.toml`, and also if an entry
there no longer matches. It prints a ready entry for every new difference. Fix
the kit where possible; otherwise add the entry and write down what differs
and why. `control_*` cases draw plain shapes and must not have entries: a
difference there means that the comparison or the renderer changed.

On flat surfaces the `tone` limit is so low that one colour step of rounding on
another machine can decide whether a weak finding exists. A finding with fewer
than 8 pixels above a tone of 4.5 is therefore not reported as new, and a
listed one with a tone up to 4.5 may stay away.

## Limits

- Without any setting, both sides now use the same fixed baseline colours
  (primary `#6750A4`). The reference images were recorded with a scheme
  generated from the seed `#6750A4` (primary `#65558F`), so both sides set
  that seed explicitly here — the Flutter side via `colorSchemeSeed`, the
  kit side via `set_seed_color(BASELINE_SEED)` — to keep the recorded
  references valid.
- Web is not compared.
- Shapes are compared with a tolerance of one pixel (0.5 dp), because both
  renderers smooth edges differently.
- A text weight that is off by 100 looks like another rasterization in a short
  word. The `control_text` case and the weight 700 fault mark what is found.
