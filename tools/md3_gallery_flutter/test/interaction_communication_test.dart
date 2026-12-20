// Runtime verification of the "communication" components, Flutter side.
//
// Scope:
//   * `LinearProgressIndicator` — determinate 0.72 plus a real indeterminate
//     variant and an animated wavy track.
//   * `CircularProgressIndicator` — determinate 0.64 and a real indeterminate
//     ring; the wavy ring keeps its rotating dot painter but pauses.
//   * `CircularProgressIndicator` for the loading indicator.
//   * `SnackBar` / `SnackBarAction` with the M3 display timer, action dismiss
//     and entry/exit animations.
//   * `Tooltip` with hover delay, long-press trigger and exit delay.
//   * `Badge` — a real widget, but interaction-free (geometry/state only).
//
// Everything here is deterministic: fixed viewport, no wall clock, no
// `pumpAndSettle` (progress previews keep real endless hardware animations),
// time only via `tester.pump(Duration)`. Hover uses a synthetic mouse pointer.
//
// Sources for every assertion group:
//   * M3: https://m3.material.io/components/progress-indicators/overview
//   * M3: https://m3.material.io/components/snackbar/overview
//   * M3: https://m3.material.io/components/tooltips/overview
//   * M3: https://m3.material.io/components/badges/overview
//   * Flutter SDK: packages/flutter/lib/src/material/
//     {progress_indicator,badge,snack_bar,tooltip}.dart
//     (the gallery resolves `material_ui` 1.12.0, whose sources are identical;
//     only the line of `_kIndeterminateLinearDuration` differs: 25 instead of 23)

import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/gestures.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:md3_gallery_flutter/main.dart';

// ---------------------------------------------------------------------------
// Helpers (kept inside this file on purpose)
// ---------------------------------------------------------------------------

const Size _kViewport = Size(1280, 900);

/// The crate's three-quarter border ring paints ~298°: 270° of quarters plus
/// ~14° of rounded-corner bleed at either end.
const double _kExpectedBorderRingSweep = 298 / 360;

/// Section titles of the communication block in `lib/sections/communication.dart`.
const String _kBadges = 'Badges';
const String _kProgress = 'Progress Indicators';
const String _kLoading = 'Loading Indicator';
const String _kSnackbar = 'Snackbar';
const String _kTooltips = 'Tooltips';

void _useViewport(WidgetTester tester) {
  tester.view.devicePixelRatio = 1.0;
  tester.view.physicalSize = _kViewport;
  addTearDown(tester.view.reset);
}

/// Pumps the gallery with a single visible section.
///
/// A distinct [ValueKey] forces a fresh `_GalleryAppState`: `sectionFilter` is
/// only read in `initState` (`main.dart:122`).
Future<void> _pumpSection(
  WidgetTester tester,
  String title, {
  bool reducedMotion = false,
  bool rtl = false,
}) async {
  _useViewport(tester);
  await tester.pumpWidget(
    GalleryApp(
      key: ValueKey<String>('$title|$reducedMotion|$rtl'),
      sectionFilter: title,
      initialReducedMotion: reducedMotion,
      initialRtl: rtl,
    ),
  );
  await tester.pump();
}

/// Colour scheme the gallery builds for its default seed and light polarity
/// (`main.dart:134-139`).
ColorScheme _galleryScheme() =>
    ColorScheme.fromSeed(seedColor: kSeeds[0], brightness: Brightness.light);

/// The single visible `_Section` surface: `_Section` gives it the
/// `minHeight: 260` constraint (`main.dart:1100`); filtered-out sections return
/// `SizedBox.shrink` (`main.dart:1094`).
Finder _sectionBody() => find.byWidgetPredicate(
  (Widget widget) =>
      widget is Container &&
      widget.constraints == const BoxConstraints(minHeight: 260),
);

/// One preview column of the "Progress Indicators" wrap: `SizedBox(width: 190)`
/// (`communication.dart:206`).
Finder _progressItem(String caption) => find
    .ancestor(
      of: find.text(caption),
      matching: find.byWidgetPredicate(
        (Widget widget) => widget is SizedBox && widget.width == 190,
      ),
    )
    .first;

LinearProgressIndicator _linear(WidgetTester tester, String caption) =>
    tester.widget<LinearProgressIndicator>(
      find.descendant(
        of: _progressItem(caption),
        matching: find.byType(LinearProgressIndicator),
      ),
    );

CircularProgressIndicator _circular(WidgetTester tester, String caption) =>
    tester.widget<CircularProgressIndicator>(
      find.descendant(
        of: _progressItem(caption),
        matching: find.byType(CircularProgressIndicator),
      ),
    );

/// The `CustomPaint` of a wavy item (its only custom painter).
CustomPaint _wavyPaint(WidgetTester tester, String caption) =>
    tester.widget<CustomPaint>(
      find
          .descendant(
            of: _progressItem(caption),
            matching: find.byType(CustomPaint),
          )
          .first,
    );

/// Badge surface: the stadium-decorated `Container` built in `badge.dart:184-207`.
bool _isBadgeSurface(Widget widget) {
  if (widget is! Container) {
    return false;
  }
  final Decoration? decoration = widget.decoration;
  return decoration is ShapeDecoration && decoration.shape is StadiumBorder;
}

/// Badge anchor: the gallery's 40x40 circular icon holder
/// (`communication.dart:103-112`).
bool _isBadgeAnchor(Widget widget) {
  if (widget is! Container) {
    return false;
  }
  final Decoration? decoration = widget.decoration;
  return widget.constraints == BoxConstraints.tightFor(width: 40, height: 40) &&
      decoration is BoxDecoration &&
      decoration.shape == BoxShape.circle;
}

Finder _badgeForText(String label) =>
    find.ancestor(of: find.text(label), matching: find.byType(Badge)).first;

/// Advances a fixed number of frames without `pumpAndSettle` (progress previews
/// keep endless animations running).
Future<void> _pumpFrames(
  WidgetTester tester, [
  int frames = 8,
  Duration step = const Duration(milliseconds: 100),
]) async {
  for (var frame = 0; frame < frames; frame++) {
    await tester.pump(step);
  }
}

/// Whether [transform] is a pure Z rotation by [angle] radians.
bool _isRotationZ(Transform transform, double angle) {
  final List<double> storage = transform.transform.storage;
  final double cos = math.cos(angle);
  final double sin = math.sin(angle);
  return (storage[0] - cos).abs() < 1e-6 &&
      (storage[1] - sin).abs() < 1e-6 &&
      (storage[4] + sin).abs() < 1e-6 &&
      (storage[5] - cos).abs() < 1e-6;
}

/// The [Transform] that rotates a progress ring.
Transform _ringRotation(WidgetTester tester, Finder ring) =>
    tester.widget<Transform>(
      find.ancestor(of: ring, matching: find.byType(Transform)).first,
    );

/// Whether every channel of [actual] is within [tolerance] of [expected].
bool _closeTo(List<int> actual, List<int> expected, int tolerance) {
  for (var channel = 0; channel < expected.length; channel++) {
    if ((actual[channel] - expected[channel]).abs() > tolerance) {
      return false;
    }
  }
  return true;
}

/// Captures the gallery's root [RepaintBoundary] and returns one vertical
/// column of RGB triples for the rows `top..bottom` (inclusive).
///
/// Elevation shadows are painted only when [debugDisableShadows] is lowered,
/// exactly like `capture_sections_test.dart`.
Future<List<List<int>>> _captureColumn(
  WidgetTester tester, {
  required int x,
  required int top,
  required int bottom,
}) async {
  final RenderRepaintBoundary boundary = tester.renderObject(
    find.byKey(GalleryApp.rootKey),
  );
  final ui.Image image = (await tester.runAsync(
    () => boundary.toImage(pixelRatio: 1),
  ))!;
  final ByteData data = (await tester.runAsync(
    () async => (await image.toByteData(format: ui.ImageByteFormat.rawRgba))!,
  ))!;
  final int width = image.width;
  image.dispose();
  return <List<int>>[
    for (var y = top; y <= bottom; y++)
      <int>[
        data.getUint8((y * width + x) * 4),
        data.getUint8((y * width + x) * 4 + 1),
        data.getUint8((y * width + x) * 4 + 2),
      ],
  ];
}

// ---------------------------------------------------------------------------
// LinearProgressIndicator / CircularProgressIndicator — gallery instances
// ---------------------------------------------------------------------------

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() async {
    final inter = FontLoader('Inter')
      ..addFont(rootBundle.load('assets/fonts/Inter-Variable.ttf'));
    await inter.load();
    try {
      final icons = FontLoader('MaterialIcons')
        ..addFont(rootBundle.load('fonts/MaterialIcons-Regular.otf'));
      await icons.load();
    } on Object {
      // Fall back to the test font, exactly like `capture_sections_test.dart`.
    }
  });

  testWidgets('linear progress is real: determinate value plus indeterminate', (
    tester,
  ) async {
    await _pumpSection(tester, _kProgress);

    // The section renders three LinearProgressIndicators: two determinate 0.72
    // previews and the "Linear indeterminate" variant now really indeterminate.
    final indicators = tester
        .widgetList<LinearProgressIndicator>(
          find.byType(LinearProgressIndicator),
        )
        .toList(growable: false);
    expect(indicators, hasLength(3));
    expect(indicators.map((LinearProgressIndicator w) => w.value), <double?>[
      0.72,
      0.72,
      null,
    ]);

    // Geometry: SizedBox(180, 6) around the indicator
    // (communication.dart) plus minHeight 6 => a 180x6 render box
    // (progress_indicator.dart:623-624).
    expect(
      tester.getSize(
        find.descendant(
          of: _progressItem('Linear determinate'),
          matching: find.byType(LinearProgressIndicator),
        ),
      ),
      const Size(180, 6),
    );

    // Colours come from the gallery colour scheme; determinate indicators use
    // the plain `color`/`backgroundColor` values (progress_indicator.dart:603-604).
    final ColorScheme scheme = _galleryScheme();
    final LinearProgressIndicator determinate = _linear(
      tester,
      'Linear determinate',
    );
    expect(determinate.color, scheme.primary);
    expect(determinate.backgroundColor, scheme.secondaryContainer);
    expect(determinate.minHeight, 6);

    // M3: a determinate indicator shows a fixed value and must not animate.
    for (var second = 0; second < 5; second++) {
      await tester.pump(const Duration(seconds: 1));
      expect(_linear(tester, 'Linear determinate').value, 0.72);
    }

    // The indeterminate preview keeps `value == null` and drives the SDK's
    // 1800 ms cycle (progress_indicator.dart:23 + 586-587).
    expect(_linear(tester, 'Linear indeterminate').value, isNull);
    expect(
      LinearProgressIndicator.defaultAnimationDuration,
      const Duration(milliseconds: 1800),
    );

    // Four long-running previews animate in full motion: flat linear, wavy
    // linear, flat circular and wavy circular. The four-colour ring adds two
    // tickers: its palette controller and the real indeterminate SDK ring.
    expect(tester.binding.transientCallbackCount, 6);
    await tester.pump(const Duration(milliseconds: 900));
    expect(_linear(tester, 'Linear indeterminate').value, isNull);
    expect(tester.binding.transientCallbackCount, 6);
  });

  testWidgets('linear determinate progress exposes progress-bar semantics', (
    tester,
  ) async {
    final SemanticsHandle handle = tester.ensureSemantics();
    await _pumpSection(tester, _kProgress);

    // Determinate indicators advertise value/min/max and the progressBar role
    // (progress_indicator.dart:146-160): 0.72 -> "72", 0 -> "0", 100 -> "100".
    final SemanticsData data = tester
        .getSemantics(
          find
              .descendant(
                of: _progressItem('Linear determinate'),
                matching: find.byType(LinearProgressIndicator),
              )
              .first,
        )
        .getSemanticsData();
    expect(data.role, SemanticsRole.progressBar);
    expect(data.value, '72');
    expect(data.minValue, '0');
    expect(data.maxValue, '100');
    expect(data.label, isEmpty);
    // The handle must be disposed inside the test body: the framework verifies
    // open handles before tear-down callbacks run.
    handle.dispose();
  });

  testWidgets('SDK control probe: indeterminate linear progress animates 1800 ms', (
    tester,
  ) async {
    // This is not a gallery instance; it proves the SDK contract the gallery
    // now relies on. `defaultAnimationDuration` is the public cycle length
    // (progress_indicator.dart:540-547) and the internal controller is created
    // with it (progress_indicator.dart:560-563).

    // Part 1: the default widget drives its own controller and never rests
    // while indeterminate.
    await tester.pumpWidget(
      MaterialApp(
        theme: ThemeData(useMaterial3: true),
        home: const Center(
          child: SizedBox(
            width: 180,
            height: 6,
            child: LinearProgressIndicator(minHeight: 6),
          ),
        ),
      ),
    );
    await tester.pump();
    expect(tester.binding.transientCallbackCount, 1);
    await tester.pump(const Duration(milliseconds: 1800));
    expect(tester.binding.transientCallbackCount, 1);
    // Endless animation: the ticker keeps requesting frames
    // (progress_indicator.dart:586-587), which is why `pumpAndSettle` must not
    // be used here.
    await tester.pump(const Duration(seconds: 30));
    expect(tester.binding.transientCallbackCount, 1);

    // M3/SDK: an indeterminate indicator is a loading spinner without a value
    // (progress_indicator.dart:147-158).
    final SemanticsHandle handle = tester.ensureSemantics();
    final SemanticsData data = tester
        .getSemantics(find.byType(LinearProgressIndicator))
        .getSemanticsData();
    expect(data.role, SemanticsRole.loadingSpinner);
    expect(data.value, isEmpty);
    expect(data.minValue, isNull);
    expect(data.maxValue, isNull);
    handle.dispose();

    // Part 2: an injected controller exposes the cycle length as an observable
    // phase; the painter reads `_controller.value` every frame
    // (progress_indicator.dart:652-659). Note that the internal controller
    // still repeats as well, because `_updateControllerAnimatingStatus` ignores
    // `widget.controller` (progress_indicator.dart:585-591).
    final AnimationController controller = AnimationController(
      vsync: const TestVSync(),
      duration: LinearProgressIndicator.defaultAnimationDuration,
    );
    await tester.pumpWidget(
      MaterialApp(
        theme: ThemeData(useMaterial3: true),
        home: Center(
          child: SizedBox(
            width: 180,
            height: 6,
            child: LinearProgressIndicator(
              controller: controller,
              minHeight: 6,
            ),
          ),
        ),
      ),
    );
    await tester.pump();
    expect(controller.value, 0.0);

    // Half a cycle: the phase advances linearly through the 1800 ms window.
    controller.repeat();
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 900));
    expect(controller.value, closeTo(0.5, 0.01));

    // Full cycle: the phase wraps back to the start of the next pass, i.e.
    // one pass is exactly `defaultAnimationDuration` (1800 ms).
    await tester.pump(const Duration(milliseconds: 900));
    expect(controller.value, closeTo(0.0, 0.01));

    controller.dispose();
  });

  testWidgets(
    'circular progress uses the real SDK ring in the crate geometry',
    (tester) async {
      await _pumpSection(tester, _kProgress);

      // Four rings: two determinate 0.64, one real indeterminate and the
      // four-colour indeterminate preview.
      final rings = tester
          .widgetList<CircularProgressIndicator>(
            find.byType(CircularProgressIndicator),
          )
          .toList(growable: false);
      expect(rings, hasLength(4));
      expect(rings.map((CircularProgressIndicator w) => w.value), <double?>[
        0.64,
        0.64,
        null,
        null,
      ]);

      final ColorScheme scheme = _galleryScheme();
      for (final String caption in <String>[
        'Circular determinate',
        'Circular determinate · no stop',
      ]) {
        final CircularProgressIndicator ring = _circular(tester, caption);
        expect(ring.color, scheme.primary);
        expect(ring.strokeWidth, 4);
        // A 32 dp box with a centred 4 dp stroke paints the crate's 36 dp outer
        // diameter (16 dp radius + 2 dp on both sides).
        expect(
          ring.constraints,
          const BoxConstraints.tightFor(width: 32, height: 32),
        );
        expect(
          tester.getSize(
            find.descendant(
              of: _progressItem(caption),
              matching: find.byType(CircularProgressIndicator),
            ),
          ),
          const Size(32, 32),
        );
      }

      // The 0.64 stop dot sits on the ring's 18 dp centreline (centre 28),
      // instead of 4 dp below it like the old `+30` top offset.
      final Finder determinateRing = find.descendant(
        of: _progressItem('Circular determinate'),
        matching: find.byType(CircularProgressIndicator),
      );
      final Finder stopDot = find.descendant(
        of: _progressItem('Circular determinate'),
        matching: find.byType(DecoratedBox),
      );
      expect(stopDot, findsOneWidget);
      final Offset stopDelta =
          tester.getCenter(stopDot) - tester.getCenter(determinateRing);
      expect(stopDelta.distance, moreOrLessEquals(18, epsilon: 0.5));

      // Determinate semantics carry the real fraction.
      final SemanticsHandle handle = tester.ensureSemantics();
      final SemanticsData data = tester
          .getSemantics(
            find
                .descendant(
                  of: _progressItem('Circular determinate'),
                  matching: find.byType(CircularProgressIndicator),
                )
                .first,
          )
          .getSemanticsData();
      expect(data.role, SemanticsRole.progressBar);
      expect(data.value, '64');
      handle.dispose();

      // The indeterminate ring keeps a nil value and the SDK ticker.
      expect(_circular(tester, 'Circular indeterminate').value, isNull);
    },
  );

  // -------------------------------------------------------------------------
  // Reduced Motion: freeze every progress animation
  // -------------------------------------------------------------------------

  testWidgets('reduced motion freezes all progress previews', (tester) async {
    await _pumpSection(tester, _kProgress, reducedMotion: true);

    // No ticker may run while Reduced Motion is active.
    expect(tester.binding.transientCallbackCount, 0);

    // The flat linear preview freezes at the crate's representative quarter
    // phase (indicators.rs:596-600).
    expect(_linear(tester, 'Linear indeterminate').value, 0.25);
    // The crate's three-quarter border arc covers ~298° of pixels because its
    // rounded corners bleed into the open quarter.
    expect(
      _circular(tester, 'Circular indeterminate').value,
      closeTo(_kExpectedBorderRingSweep, 1e-9),
    );
    // The frozen ring turns the SDK's top-start gap onto the crate's left gap
    // (149°..211°, centred at 180°).
    expect(
      _isRotationZ(
        _ringRotation(
          tester,
          find.descendant(
            of: _progressItem('Circular indeterminate'),
            matching: find.byType(CircularProgressIndicator),
          ),
        ),
        -math.pi * 59 / 180,
      ),
      isTrue,
    );

    // Both wavy indeterminate rings stop: no rotation transition, and the
    // painter instance stays identical across frames.
    expect(
      find.descendant(
        of: _progressItem('Circular wavy indeterminate'),
        matching: find.byType(RotationTransition),
      ),
      findsNothing,
    );

    // The four-colour ring freezes on the crate's representative quarter phase,
    // i.e. the second palette step (`primaryContainer`).
    final CircularProgressIndicator fourColor = _circular(
      tester,
      'Circular four-color',
    );
    expect(fourColor.value, closeTo(_kExpectedBorderRingSweep, 1e-9));
    expect(fourColor.color, _galleryScheme().primaryContainer);
    expect(
      _isRotationZ(
        _ringRotation(
          tester,
          find.descendant(
            of: _progressItem('Circular four-color'),
            matching: find.byType(CircularProgressIndicator),
          ),
        ),
        -math.pi * 59 / 180,
      ),
      isTrue,
    );
    final CustomPaint paintBefore = _wavyPaint(
      tester,
      'Linear wavy indeterminate',
    );
    await tester.pump(const Duration(seconds: 10));
    expect(tester.binding.transientCallbackCount, 0);
    expect(
      identical(
        paintBefore.painter,
        _wavyPaint(tester, 'Linear wavy indeterminate').painter,
      ),
      isTrue,
    );
    expect(
      _wavyPaint(tester, 'Linear wavy indeterminate').painter,
      isA<CustomPainter>(),
    );
  });

  testWidgets('the progress previews animate again in full motion', (
    tester,
  ) async {
    await _pumpSection(tester, _kProgress);
    expect(tester.binding.transientCallbackCount, 6);

    final CustomPaint paintBefore = _wavyPaint(
      tester,
      'Linear wavy indeterminate',
    );
    final RotationTransition rotation = tester.widget<RotationTransition>(
      find.descendant(
        of: _progressItem('Circular wavy indeterminate'),
        matching: find.byType(RotationTransition),
      ),
    );
    final double turnBefore = rotation.turns.value;

    await tester.pump(const Duration(milliseconds: 400));

    // The wavy painter is rebuilt with a new phase and the ring keeps rotating.
    expect(
      identical(
        paintBefore.painter,
        _wavyPaint(tester, 'Linear wavy indeterminate').painter,
      ),
      isFalse,
    );
    expect(
      tester
          .widget<RotationTransition>(
            find.descendant(
              of: _progressItem('Circular wavy indeterminate'),
              matching: find.byType(RotationTransition),
            ),
          )
          .turns
          .value,
      isNot(turnBefore),
    );
    // The four-colour ring advances to the third palette step after roughly
    // one second, i.e. two 450 ms quarter cycles.
    await tester.pump(const Duration(milliseconds: 600));
    expect(
      _circular(tester, 'Circular four-color').color,
      _galleryScheme().tertiary,
    );
    expect(tester.binding.transientCallbackCount, 6);
  });

  // -------------------------------------------------------------------------
  // Loading indicator
  // -------------------------------------------------------------------------

  testWidgets('loading indicator animates and pauses with reduced motion', (
    tester,
  ) async {
    await _pumpSection(tester, _kLoading);
    expect(find.text('Contained'), findsOneWidget);
    expect(find.text('Uncontained'), findsOneWidget);

    final indicators = tester
        .widgetList<CircularProgressIndicator>(
          find.byType(CircularProgressIndicator),
        )
        .toList(growable: false);
    expect(indicators, hasLength(2));
    for (final CircularProgressIndicator indicator in indicators) {
      expect(indicator.value, isNull);
      expect(indicator.strokeWidth, 3.5);
    }

    // A 24.5 dp layout box with a centred 3.5 dp stroke paints the crate's
    // 28 dp outer ring.
    expect(
      tester.getSize(find.byType(CircularProgressIndicator).first),
      const Size(24.5, 24.5),
    );
    // Two loading orbs plus the refreshing preview keep ticking.
    expect(tester.binding.transientCallbackCount, 3);

    await tester.pump(const Duration(milliseconds: 900));
    expect(tester.binding.transientCallbackCount, 3);

    await _pumpSection(tester, _kLoading, reducedMotion: true);
    final frozen = tester
        .widgetList<CircularProgressIndicator>(
          find.byType(CircularProgressIndicator),
        )
        .toList(growable: false);
    expect(frozen, hasLength(2));
    for (final CircularProgressIndicator indicator in frozen) {
      expect(indicator.value, closeTo(_kExpectedBorderRingSweep, 1e-9));
    }
    // The crate's loading orb opens its bottom border edge; the frozen arc's
    // 62° gap covers 59°..121° around the bottom.
    expect(
      _isRotationZ(
        _ringRotation(tester, find.byType(CircularProgressIndicator).first),
        -math.pi * 149 / 180,
      ),
      isTrue,
    );
    expect(tester.binding.transientCallbackCount, 0);
    await tester.pump(const Duration(seconds: 5));
    expect(tester.binding.transientCallbackCount, 0);
  });

  testWidgets('refresh previews expose the three pull states', (tester) async {
    await _pumpSection(tester, _kLoading);

    // The real RefreshProgressIndicator is the spinner Flutter's
    // RefreshIndicator uses internally.
    final List<RefreshProgressIndicator> spinners = tester
        .widgetList<RefreshProgressIndicator>(
          find.byType(RefreshProgressIndicator),
        )
        .toList(growable: false);
    expect(spinners, hasLength(3));
    expect(spinners.map((RefreshProgressIndicator w) => w.value), <double?>[
      0.0,
      0.6,
      null,
    ]);
    for (final RefreshProgressIndicator spinner in spinners) {
      expect(spinner.strokeWidth, 2.5);
      expect(spinner.elevation, 3);
      expect(spinner.indicatorMargin, EdgeInsets.zero);
      expect(spinner.indicatorPadding, const EdgeInsets.all(8.5));
      expect(spinner.color, _galleryScheme().primary);
      expect(spinner.backgroundColor, _galleryScheme().surface);
    }

    // 41 dp SDK surface; the crate rounds that to 40 dp.
    expect(
      tester.getSize(find.byType(RefreshProgressIndicator).first),
      const Size(41, 41),
    );

    // Rest is fully transparent, the held pull is translated 16 dp above the
    // leading edge and the refresh runs at settle 1.0.
    final Finder rest = find.byType(RefreshProgressIndicator).at(0);
    final Finder pulled = find.byType(RefreshProgressIndicator).at(1);
    expect(
      tester
          .widget<Opacity>(
            find.ancestor(of: rest, matching: find.byType(Opacity)).first,
          )
          .opacity,
      0,
    );
    expect(
      tester
          .widget<Transform>(
            find.ancestor(of: pulled, matching: find.byType(Transform)).first,
          )
          .transform
          .getTranslation()
          .y,
      -16,
    );
    expect(tester.binding.transientCallbackCount, 3);

    // Reduced Motion freezes the refreshing spinner at the crate's 298°
    // border footprint; no ticker may remain.
    await _pumpSection(tester, _kLoading, reducedMotion: true);
    final List<RefreshProgressIndicator> frozen = tester
        .widgetList<RefreshProgressIndicator>(
          find.byType(RefreshProgressIndicator),
        )
        .toList(growable: false);
    expect(frozen[0].value, 0.0);
    expect(frozen[1].value, 0.6);
    expect(frozen[2].value, closeTo(_kExpectedBorderRingSweep, 1e-9));
    expect(tester.binding.transientCallbackCount, 0);
  });

  testWidgets('banners keep the M3 paddings, actions and leading icon', (
    tester,
  ) async {
    await _pumpSection(tester, _kSnackbar);
    final ColorScheme scheme = _galleryScheme();

    final List<MaterialBanner> banners = tester
        .widgetList<MaterialBanner>(find.byType(MaterialBanner))
        .toList(growable: false);
    expect(banners, hasLength(4));
    for (final MaterialBanner banner in banners) {
      expect(banner.elevation, 1);
      expect(banner.backgroundColor, scheme.surfaceContainerLow);
      expect(banner.dividerColor, scheme.outlineVariant);
      expect(banner.minActionBarHeight, 52);
    }
    expect(banners.map((MaterialBanner b) => b.forceActionsBelow), <bool>[
      false,
      false,
      false,
      true,
    ]);
    // 1 + 1 + 2 + 1 actions.
    expect(
      find.descendant(
        of: find.byType(MaterialBanner),
        matching: find.byType(TextButton),
      ),
      findsNWidgets(5),
    );
    // Only the two-line banner carries a leading icon.
    expect(find.byIcon(Icons.info_outline), findsOneWidget);
    expect(find.text('You are offline'), findsOneWidget);
    expect(find.text('Retry'), findsOneWidget);
  });

  // -------------------------------------------------------------------------
  // Snackbar — real SnackBar with its state machine
  // -------------------------------------------------------------------------
  testWidgets('snackbars are real SnackBars with timer, action and animation', (
    tester,
  ) async {
    await _pumpSection(tester, _kSnackbar);

    expect(find.byType(SnackBar), findsNWidgets(6));
    expect(find.byType(SnackBarAction), findsNWidgets(3));
    expect(find.text('Draft saved'), findsNWidgets(5));
    expect(find.text('Undo'), findsNWidgets(3));
    // The two trailing close affordances of the Wave-6 variants.
    expect(find.byIcon(Icons.close), findsNWidgets(2));

    final List<SnackBar> bars = tester
        .widgetList<SnackBar>(find.byType(SnackBar))
        .toList(growable: false);
    expect(bars.map((SnackBar bar) => bar.behavior), <SnackBarBehavior>[
      SnackBarBehavior.fixed,
      SnackBarBehavior.fixed,
      SnackBarBehavior.fixed,
      SnackBarBehavior.fixed,
      SnackBarBehavior.floating,
      SnackBarBehavior.floating,
    ]);
    expect(bars.map((SnackBar bar) => bar.showCloseIcon), <bool>[
      false,
      false,
      true,
      false,
      false,
      true,
    ]);

    // The real bar keeps the Rust surface colour, 4 dp corners and elevation.
    final SnackBar firstBar = bars.first;
    expect(firstBar.backgroundColor, _galleryScheme().inverseSurface);
    expect(firstBar.elevation, 3);
    expect(
      firstBar.shape,
      const RoundedRectangleBorder(
        borderRadius: BorderRadius.all(Radius.circular(4)),
      ),
    );

    // Fixed bars use the crate's 24 dp content padding; floating bars use
    // 16 dp. A trailing action/close removes the end inset.
    expect(
      bars[0].padding,
      const EdgeInsets.symmetric(horizontal: 24, vertical: 14),
    );
    expect(bars[1].padding, const EdgeInsets.fromLTRB(24, 4, 0, 4));
    expect(bars[2].padding, const EdgeInsets.fromLTRB(24, 4, 0, 4));
    expect(
      bars[3].padding,
      const EdgeInsets.symmetric(horizontal: 24, vertical: 14),
    );
    expect(bars[4].padding, const EdgeInsets.fromLTRB(16, 4, 0, 4));
    expect(bars[5].padding, const EdgeInsets.fromLTRB(16, 4, 0, 4));

    // The crate's fixed bar is 48 dp tall, with an 82 dp row pitch and a
    // 24 dp message inset; at this width the two-line copy still fits one line.
    final List<Rect> barRects = <Rect>[
      for (var i = 0; i < 4; i++) tester.getRect(find.byType(SnackBar).at(i)),
    ];
    for (final Rect rect in barRects) {
      expect(rect.height, 48);
      expect(rect.width, barRects.first.width);
    }
    expect(barRects[1].top - barRects[0].top, 82);
    final Rect firstBarRect = barRects.first;
    final Offset firstMessage = tester.getTopLeft(
      find.text('Draft saved').first,
    );
    expect(firstMessage.dx - firstBarRect.left, 24);
    expect(
      tester.getCenter(find.text('Draft saved').first).dy,
      moreOrLessEquals(firstBarRect.center.dy, epsilon: 1),
    );

    // Floating bars sit inside the crate's 15/5/15/10 inset, so their widget
    // rect is 30 dp narrower and 15 dp taller than the fixed bars.
    final Rect floatingRect = tester.getRect(find.byType(SnackBar).at(4));
    expect(floatingRect.width, barRects.first.width - 30);
    expect(floatingRect.height, 63);

    // The previews start at rest; the display timer only starts on interaction.
    expect(tester.binding.transientCallbackCount, 0);
    await tester.pump(const Duration(seconds: 5));
    expect(find.byType(SnackBar), findsNWidgets(6));

    // The action dismisses immediately through the real exit animation.
    final Finder undoBar = find
        .ancestor(of: find.text('Undo').first, matching: find.byType(SnackBar))
        .first;
    final double fullHeight = tester.getSize(undoBar).height;
    await tester.tap(find.text('Undo').first);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 124));
    final Finder undoBarMidway = find
        .ancestor(of: find.text('Draft saved'), matching: find.byType(SnackBar))
        .at(1);
    final double midwayHeight = tester.getSize(undoBarMidway).height;
    expect(midwayHeight, lessThan(fullHeight));
    expect(midwayHeight, greaterThan(0));

    await tester.pump(const Duration(milliseconds: 126));
    await _pumpFrames(tester, 2);
    expect(find.byType(SnackBar), findsNWidgets(5));
    expect(find.text('Undo'), findsNWidgets(2));

    // After the one-second rest the bar is shown again (new SnackBar element,
    // so its action is enabled again).
    await _pumpFrames(tester, 16);
    expect(find.byType(SnackBar), findsNWidgets(6));
    expect(find.text('Undo'), findsNWidgets(3));

    // Tapping the bar starts the 4000 ms M3 display timer; the bar dismisses
    // itself when the timer elapses.
    await tester.tap(find.text('Draft saved').first);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 3999));
    expect(find.byType(SnackBar), findsNWidgets(6));
    await tester.pump(const Duration(milliseconds: 1));
    // The exit controller records its start timestamp on the next frame.
    await _pumpFrames(tester, 8);
    expect(find.byType(SnackBar), findsNWidgets(5));

    // ...and the preview restores itself after its rest period.
    await _pumpFrames(tester, 16);
    expect(find.byType(SnackBar), findsNWidgets(6));
    expect(tester.binding.transientCallbackCount, 0);
  });

  testWidgets('action snackbars stay persistent when tapped', (tester) async {
    await _pumpSection(tester, _kSnackbar);

    // M3 action snackbars persist (`snack_bar.dart:303`); tapping the message
    // must not start the 4000 ms auto-dismiss timer.
    final Finder undoBar = find
        .ancestor(of: find.text('Undo'), matching: find.byType(SnackBar))
        .first;
    final Finder message = find.descendant(
      of: undoBar,
      matching: find.text('Draft saved'),
    );
    await tester.tap(message);
    await tester.pump();
    await tester.pump(const Duration(seconds: 5));

    expect(find.byType(SnackBar), findsNWidgets(6));
    expect(find.text('Undo'), findsNWidgets(3));
    expect(tester.binding.transientCallbackCount, 0);
  });

  testWidgets('snackbars cast the crate elevation-3 shadow', (tester) async {
    // The automated binding replaces elevation shadows with a solid outline
    // unless the flag is lowered *before* the section is painted; the
    // reference capture lowers it as well.
    final bool shadowsWereDisabled = debugDisableShadows;
    debugDisableShadows = false;
    try {
      await _pumpSection(tester, _kSnackbar, reducedMotion: true);

      final List<Rect> bars = <Rect>[
        for (var i = 0; i < 4; i++) tester.getRect(find.byType(SnackBar).at(i)),
      ];
      // Crate bar: 1206x48 dp (`examples/gallery/communication.rs:672-706`).
      for (final Rect bar in bars) {
        expect(bar.width, 1206);
        expect(bar.height, 48);
      }

      // The no-action bar leaves its centre free of glyphs, so the column
      // below it contains shadow pixels only.
      final Rect first = bars.first;
      final int x = first.center.dx.round();
      final List<int> surface = (await _captureColumn(
        tester,
        x: x,
        top: first.top.round() - 8, // plain section surface above the bar
        bottom: first.top.round() - 8,
      )).single;
      expect(surface, <int>[241, 245, 235]);

      final List<List<int>> shadow = await _captureColumn(
        tester,
        x: x,
        top: first.bottom.round() + 1,
        bottom: first.bottom.round() + 20,
      );
      // Crate profile (`elevation.rs:91`, ElevationLevel::Level3): the shadow
      // starts at 224,228,219 right below the bar, reaches 231,235,225 after
      // seven rows and fades back to the surface within ~20 rows.
      expect(
        _closeTo(shadow[0], <int>[224, 228, 219], 3),
        isTrue,
        reason: 'shadow core starts at ${shadow[0]}',
      );
      expect(
        _closeTo(shadow[6], <int>[231, 235, 225], 3),
        isTrue,
        reason: 'shadow core ends at ${shadow[6]}',
      );
      // The shadow must be visibly darker than the section surface...
      expect(shadow[0][0], lessThanOrEqualTo(surface[0] - 10));
      // ...brighten monotonically, ...
      for (var i = 1; i < shadow.length; i++) {
        for (var channel = 0; channel < 3; channel++) {
          expect(
            shadow[i][channel],
            greaterThanOrEqualTo(shadow[i - 1][channel] - 1),
            reason: 'row $i is ${shadow[i]}, previous ${shadow[i - 1]}',
          );
        }
      }
      // ...and be gone by the twentieth row below the bar.
      expect(
        _closeTo(shadow[19], surface, 1),
        isTrue,
        reason: 'shadow tail is ${shadow[19]}',
      );

      // Every preview casts the same shadow at its bottom edge.
      for (final Rect bar in bars.skip(1)) {
        final List<int> row = (await _captureColumn(
          tester,
          x: bar.center.dx.round(),
          top: bar.bottom.round() + 1,
          bottom: bar.bottom.round() + 1,
        )).single;
        expect(
          _closeTo(row, <int>[224, 228, 219], 5),
          isTrue,
          reason: 'bar at ${bar.top} starts its shadow at $row',
        );
      }
    } finally {
      debugDisableShadows = shadowsWereDisabled;
    }
  });

  // -------------------------------------------------------------------------
  // Tooltip — real Tooltip with hover and long press
  // -------------------------------------------------------------------------

  testWidgets('tooltips are real Tooltips with hover and long-press trigger', (
    tester,
  ) async {
    await _pumpSection(tester, _kTooltips);

    expect(find.byType(Tooltip), findsNWidgets(4));
    for (final Tooltip tooltip in tester.widgetList<Tooltip>(
      find.byType(Tooltip),
    )) {
      expect(tooltip.triggerMode, TooltipTriggerMode.longPress);
      expect(tooltip.waitDuration, const Duration(milliseconds: 500));
      expect(tooltip.showDuration, const Duration(milliseconds: 1500));
      expect(tooltip.exitDuration, const Duration(milliseconds: 100));
    }
    expect(find.text('Plain tooltip'), findsOneWidget);
    expect(tester.binding.transientCallbackCount, 0);

    // Hover: the overlay only appears after the 500 ms wait.
    final Finder plainBubble = find.descendant(
      of: find.byType(Tooltip).first,
      matching: find.text('Plain tooltip'),
    );
    final TestGesture mouse = await tester.createGesture(
      kind: PointerDeviceKind.mouse,
    );
    await mouse.addPointer(location: tester.getCenter(plainBubble));
    addTearDown(mouse.removePointer);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 499));
    expect(find.text('Plain tooltip'), findsOneWidget);
    await tester.pump(const Duration(milliseconds: 2));
    await tester.pump();
    expect(find.text('Plain tooltip'), findsNWidgets(2));

    // Leaving the bubble hides the overlay after the exit delay.
    await mouse.moveTo(const Offset(1, 1));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 200));
    expect(find.text('Plain tooltip'), findsOneWidget);

    // Long press on a rich preview shows its overlay as well.
    await tester.longPress(find.text('Up to two actions.'));
    await tester.pump();
    expect(find.text('Up to two actions.'), findsNWidgets(2));

    // The overlay disappears after the show duration plus the exit delay.
    await tester.pump(const Duration(milliseconds: 1600));
    await tester.pump(const Duration(milliseconds: 200));
    expect(find.text('Up to two actions.'), findsOneWidget);
    expect(tester.binding.transientCallbackCount, 0);
  });

  // -------------------------------------------------------------------------
  // Tooltip surfaces — crate padding and radii
  // -------------------------------------------------------------------------

  testWidgets('tooltip surfaces keep the crate padding, radii and colours', (
    tester,
  ) async {
    await _pumpSection(tester, _kTooltips);
    final scheme = _galleryScheme();

    // `_TooltipsSection` gives every bubble a max width of 280 dp
    // (`examples/gallery/communication.rs:796`), so the containers can be
    // selected without relying on the wider Inter glyphs.
    final Finder surfaces = find.byWidgetPredicate(
      (Widget widget) =>
          widget is Container &&
          widget.constraints == const BoxConstraints(maxWidth: 280),
    );
    expect(surfaces, findsNWidgets(4));
    final List<Container> bubbles = tester
        .widgetList<Container>(surfaces)
        .toList(growable: false);

    // Plain: 8/4 padding, 4 dp radius, inverseSurface/inverseOnSurface.
    final BoxDecoration plain = bubbles.first.decoration! as BoxDecoration;
    expect(
      bubbles.first.padding,
      const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
    );
    expect(plain.color, scheme.inverseSurface);
    expect(plain.borderRadius, BorderRadius.circular(4));
    expect(
      tester.widget<Text>(find.text('Plain tooltip')).style?.color,
      scheme.onInverseSurface,
    );

    // Rich: 16 dp padding, 12 dp radius, surfaceContainer container colour.
    for (final Container bubble in bubbles.skip(1)) {
      final BoxDecoration decoration = bubble.decoration! as BoxDecoration;
      expect(bubble.padding, const EdgeInsets.all(16));
      expect(decoration.color, scheme.surfaceContainer);
      expect(decoration.borderRadius, BorderRadius.circular(12));
    }
  });

  testWidgets('rich tooltip actions are real clickable buttons', (
    tester,
  ) async {
    await _pumpSection(tester, _kTooltips);

    expect(find.byType(TextButton), findsNWidgets(2));
    final TextButton learnMore = tester.widget<TextButton>(
      find.widgetWithText(TextButton, 'Learn more'),
    );
    expect(learnMore.onPressed, isNotNull);

    await tester.tap(find.text('Learn more'));
    await tester.pump();
    // The action reports through a real SnackBar, mirroring the crate's
    // `Activate` -> dismiss path.
    expect(find.byType(SnackBar), findsOneWidget);
    expect(
      find.descendant(
        of: find.byType(SnackBar),
        matching: find.text('Learn more'),
      ),
      findsOneWidget,
    );

    // Let the transient bar expire so no timer outlives the test.
    await tester.pump(const Duration(seconds: 4));
    await tester.pump(const Duration(seconds: 1));
  });

  // -------------------------------------------------------------------------
  // Badge — geometry and state only
  // -------------------------------------------------------------------------

  testWidgets('badges keep their M3 geometry and ignore taps', (tester) async {
    await _pumpSection(tester, _kBadges);

    // Five badges, one icon each (communication.dart:148-171); the avatar
    // group adds a sixth icon for the icon avatar.
    expect(find.byType(Badge), findsNWidgets(5));
    expect(
      find.descendant(of: _sectionBody(), matching: find.byType(Icon)),
      findsNWidgets(6),
    );

    // `Badge.count` labels count, or "maxCount+" above the limit
    // (badge.dart:60-83): 3, 12 and 1000 with maxCount 999 -> "999+".
    expect(find.text('3'), findsOneWidget);
    expect(find.text('12'), findsOneWidget);
    expect(find.text('999+'), findsOneWidget);
    expect(find.text('1000'), findsNothing);
    expect(find.text('New'), findsOneWidget);

    // Small badge: `label == null` -> a 6x6 dot (badge.dart:99-103, 210-217).
    // M3: the small badge is a 6 dp dot at the top-end of the anchor.
    final Finder smallDot = find.byWidgetPredicate(
      (Widget widget) =>
          _isBadgeSurface(widget) && (widget as Container).child == null,
    );
    expect(smallDot, findsOneWidget);
    expect(tester.getSize(smallDot), const Size(6, 6));

    final Finder smallAnchor = find.descendant(
      of: find.ancestor(of: smallDot, matching: find.byType(Badge)).first,
      matching: find.byWidgetPredicate(_isBadgeAnchor),
    );
    final Rect smallAnchorRect = tester.getRect(smallAnchor);
    final Rect smallDotRect = tester.getRect(smallDot);
    // No label => no offset and no half-height correction
    // (badge.dart:227-234, 350-356), so the dot sits flush in the top-end
    // corner of the 40x40 anchor.
    expect(
      smallDotRect.top,
      moreOrLessEquals(smallAnchorRect.top, epsilon: 0.01),
    );
    expect(
      smallDotRect.right,
      moreOrLessEquals(smallAnchorRect.right, epsilon: 0.01),
    );

    // Large badge: label present -> height 16 (badge.dart:105-110) and the
    // default top-end alignment shifted by Offset(4, 4) after the historical
    // Offset(0, 8) correction, minus half the badge height
    // (badge.dart:224-235, 350-356).
    final Finder count3 = _badgeForText('3');
    final Finder count3Anchor = find.descendant(
      of: count3,
      matching: find.byWidgetPredicate(_isBadgeAnchor),
    );
    final Finder count3Surface = find.descendant(
      of: count3,
      matching: find.byWidgetPredicate(_isBadgeSurface),
    );
    final Rect anchorRect = tester.getRect(count3Anchor);
    final Rect badgeRect = tester.getRect(count3Surface);
    expect(badgeRect.height, moreOrLessEquals(16, epsilon: 0.01));
    expect(badgeRect.width, greaterThanOrEqualTo(16));
    expect(badgeRect.top, moreOrLessEquals(anchorRect.top - 4, epsilon: 0.01));
    expect(
      badgeRect.left,
      moreOrLessEquals(anchorRect.right - 12, epsilon: 0.01),
    );

    // Badges are decoration only: no gesture handling anywhere in the section,
    // and no animation at rest.
    expect(
      find.descendant(of: _sectionBody(), matching: find.byType(InkWell)),
      findsNothing,
    );
    expect(
      find.descendant(
        of: _sectionBody(),
        matching: find.byType(GestureDetector),
      ),
      findsNothing,
    );
    expect(tester.binding.transientCallbackCount, 0);

    // A tap is a no-op: geometry and the widget state stay identical.
    await tester.tap(count3Surface);
    await tester.pump();
    expect(tester.getRect(count3Surface), badgeRect);
    expect(tester.binding.transientCallbackCount, 0);
  });

  testWidgets('badges mirror their default alignment in RTL', (tester) async {
    // `initialRtl` is a gallery feature (`main.dart:89-90`, 165-168); the badge
    // default offset is direction dependent (badge.dart:227-229).
    await _pumpSection(tester, _kBadges, rtl: true);

    final Finder smallDot = find.byWidgetPredicate(
      (Widget widget) =>
          _isBadgeSurface(widget) && (widget as Container).child == null,
    );
    final Rect anchorRect = tester.getRect(
      find.descendant(
        of: find.ancestor(of: smallDot, matching: find.byType(Badge)).first,
        matching: find.byWidgetPredicate(_isBadgeAnchor),
      ),
    );
    final Rect dotRect = tester.getRect(smallDot);
    // topEnd resolves to the left edge under RTL, and offset is zero for the
    // dot (badge.dart:350-351).
    expect(dotRect.top, moreOrLessEquals(anchorRect.top, epsilon: 0.01));
    expect(dotRect.left, moreOrLessEquals(anchorRect.left, epsilon: 0.01));

    final Finder count3 = _badgeForText('3');
    final Rect count3AnchorRect = tester.getRect(
      find.descendant(
        of: count3,
        matching: find.byWidgetPredicate(_isBadgeAnchor),
      ),
    );
    final Rect count3Rect = tester.getRect(
      find.descendant(
        of: count3,
        matching: find.byWidgetPredicate(_isBadgeSurface),
      ),
    );
    // Offset(-4, -4) after the (0, 8) correction, minus half the height
    // (badge.dart:227-235, 350-356).
    expect(
      count3Rect.top,
      moreOrLessEquals(count3AnchorRect.top - 4, epsilon: 0.01),
    );
    expect(
      count3Rect.left,
      moreOrLessEquals(count3AnchorRect.left - 4, epsilon: 0.01),
    );
  });

  testWidgets('circle avatars cover initials, icon, sizes and custom colors', (
    tester,
  ) async {
    await _pumpSection(tester, _kBadges);
    final ColorScheme scheme = _galleryScheme();

    final List<CircleAvatar> avatars = tester
        .widgetList<CircleAvatar>(find.byType(CircleAvatar))
        .toList(growable: false);
    expect(avatars, hasLength(6));

    // Default container for initials/icon/sizes, tertiary for the custom cell.
    for (final CircleAvatar avatar in avatars.take(5)) {
      expect(avatar.backgroundColor, scheme.primaryContainer);
      expect(avatar.foregroundColor, scheme.onPrimaryContainer);
    }
    expect(avatars[5].backgroundColor, scheme.tertiaryContainer);
    expect(avatars[5].foregroundColor, scheme.onTertiaryContainer);

    // 32 / 40 / 56 dp variants, laid out on the shared 56 dp avatar slot.
    final List<Size> sizes = <Size>[
      for (final CircleAvatar avatar in avatars)
        tester.getSize(find.byWidget(avatar)),
    ];
    expect(sizes, const <Size>[
      Size(40, 40),
      Size(40, 40),
      Size(32, 32),
      Size(40, 40),
      Size(56, 56),
      Size(40, 40),
    ]);

    // Five initials avatars ('AB') and one icon avatar.
    expect(find.text('AB'), findsNWidgets(5));
    expect(find.byIcon(Icons.person_outline), findsOneWidget);

    // Avatars are decoration: no tap handling in the section besides the
    // existing static badge glyphs.
    expect(
      find.descendant(of: _sectionBody(), matching: find.byType(InkWell)),
      findsNothing,
    );
    expect(tester.binding.transientCallbackCount, 0);
  });
}
