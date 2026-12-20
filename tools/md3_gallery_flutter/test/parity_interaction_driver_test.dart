// Pointer-driven replay of the JSON interaction scenarios in
// `tools/parity_interaction/scenarios/`.
//
// The suite is intentionally data driven: `navigation.json`,
// `selection.json`, `communication_text.json` and `cupertino.json` describe
// mouse gestures (hover, click, long_press, press_and_move, wheel_scroll,
// key_press), the expected widget callbacks/state transitions and the pixel
// ROIs that the Python comparison consumes.
//
// Research that grounds the expected values lives in each JSON file's
// `flutter_test_sources` block. In particular the Flutter SDK tests
// (`packages/flutter/test/material/*_test.dart`) establish that:
//   * hover is a `PointerDeviceKind.mouse` `moveTo` and fades a 50 ms state
//     layer (checkbox_test.dart, radio_test.dart, navigation_rail_test.dart),
//   * a tab tap runs `TabController.animateTo` over 300 ms
//     (tabs_test.dart),
//   * switches toggle from a horizontal thumb drag (switch_test.dart),
//   * sliders move immediately on drag (slider_test.dart,
//     range_slider_test.dart),
//   * tooltips open on a 500 ms long press and stay 1500 ms
//     (tooltip_test.dart),
//   * snackbar actions dismiss the bar (snack_bar_test.dart), banner
//     actions push a ScaffoldMessenger snackbar (banner_test.dart),
//   * a mouse long press on a text field behaves like a tap
//     (text_field_test.dart),
//   * a search bar opens its anchor view on tap
//     (search_anchor_test.dart).
//
// Geometry is deterministic: a fixed 1280x900 logical viewport, dpr 1,
// reduced motion on (the gallery flag maps to MediaQuery.disableAnimations),
// time only through `pump(Duration)`, no wall clock, no randomness and no
// `pumpAndSettle`.
//
// Screenshots are encoded as PNG below
// `screenshots/parity_interaction/<suite>/<scenario>/<phase>.png`; every
// scenario also writes a `manifest.json` with the actual ROI rectangles,
// callback log and expectation results. `PARITY_INTERACTION_OUT` overrides
// the output root and `PARITY_SCENARIO_DIR` overrides the scenario folder.

import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/cupertino.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:md3_gallery_flutter/main.dart';

import 'parity_snapshot.dart';

// ---------------------------------------------------------------------------
// Scenario data
// ---------------------------------------------------------------------------

const List<String> _kScenarioFiles = <String>[
  'base_primitives.json',
  'actions.json',
  'containment.json',
  'navigation.json',
  'selection.json',
  'communication_text.json',
  'cupertino.json',
];

/// Widget names that scenario targets may reference by `"type"`.
final Map<String, Type> _kTypes = <String, Type>{
  'NavigationBar': NavigationBar,
  'NavigationIndicator': NavigationIndicator,
  'NavigationDrawer': NavigationDrawer,
  'DrawerController': DrawerController,
  'TabBar': TabBar,
  'Tab': Tab,
  'InkWell': InkWell,
  'Icon': Icon,
  'IconButton': IconButton,
  'Checkbox': Checkbox,
  'Switch': Switch,
  'Radio<int>': Radio<int>,
  'RadioGroup<int>': RadioGroup<int>,
  'Slider': Slider,
  'RangeSlider': RangeSlider,
  'FilterChip': FilterChip,
  'InputChip': InputChip,
  'SegmentedButton<int>': SegmentedButton<int>,
  'DropdownMenu<String>': DropdownMenu<String>,
  'CalendarDatePicker': CalendarDatePicker,
  'TimePickerDialog': TimePickerDialog,
  'TextField': TextField,
  'SearchBar': SearchBar,
  'SearchAnchor': SearchAnchor,
  'Tooltip': Tooltip,
  'SnackBar': SnackBar,
  'MaterialBanner': MaterialBanner,
  'RefreshProgressIndicator': RefreshProgressIndicator,
  'FloatingActionButton': FloatingActionButton,
  'TextButton': TextButton,
  'ElevatedButton': ElevatedButton,
  'MenuItemButton': MenuItemButton,
  'ListTile': ListTile,
  'BottomSheet': BottomSheet,
  'Dismissible': Dismissible,
  'Scrollbar': Scrollbar,
  'Stepper': Stepper,
  'CarouselView': CarouselView,
  'DataTable': DataTable,
  'MouseRegion': MouseRegion,
  'SingleChildScrollView': SingleChildScrollView,
  'Scrollable': Scrollable,
  'Text': Text,
  'Container': Container,
  'MaterialApp': MaterialApp,
  'Scaffold': Scaffold,
  // Cupertino showcase (lib/sections/cupertino.dart).
  'CupertinoButton': CupertinoButton,
  'CupertinoSwitch': CupertinoSwitch,
  'CupertinoSlider': CupertinoSlider,
  'CupertinoSegmentedControl<int>': CupertinoSegmentedControl<int>,
  'CupertinoSlidingSegmentedControl<int>':
      CupertinoSlidingSegmentedControl<int>,
  'CupertinoTabBar': CupertinoTabBar,
  'CupertinoScrollbar': CupertinoScrollbar,
  'CupertinoActionSheet': CupertinoActionSheet,
  'CupertinoActionSheetAction': CupertinoActionSheetAction,
  'CupertinoDialogAction': CupertinoDialogAction,
  'CupertinoContextMenuAction': CupertinoContextMenuAction,
  'CupertinoDatePicker': CupertinoDatePicker,
  'CupertinoPicker': CupertinoPicker,
  'CupertinoTextField': CupertinoTextField,
  'CupertinoSearchTextField': CupertinoSearchTextField,
};

/// Icons that scenario targets may reference by `"icon"`.
final Map<String, IconData> _kIcons = <String, IconData>{
  'Icons.close': Icons.close,
  'Icons.settings_outlined': Icons.settings_outlined,
  'Icons.calendar_today_outlined': Icons.calendar_today_outlined,
  'Icons.home_outlined': Icons.home_outlined,
  'Icons.check': Icons.check,
  'Icons.star_outline': Icons.star_outline,
  'Icons.expand_more': Icons.expand_more,
  'Icons.edit': Icons.edit,
  'Icons.more_vert': Icons.more_vert,
  'Icons.menu': Icons.menu,
  'Icons.person': Icons.person,
  'Icons.favorite_border': Icons.favorite_border,
  'Icons.share': Icons.share,
  'Icons.add': Icons.add,
  'Icons.info_outline': Icons.info_outline,
  'Icons.search': Icons.search,
};

class _ScenarioSuite {
  _ScenarioSuite(this.name, this.data, this.path);

  final String name;
  final Map<String, dynamic> data;
  final String path;

  List<Map<String, dynamic>> get scenarios => <Map<String, dynamic>>[
    for (final dynamic entry in data['scenarios'] as List<dynamic>)
      (entry as Map<dynamic, dynamic>).cast<String, dynamic>(),
  ];
}

class _Viewport {
  const _Viewport(this.size, this.devicePixelRatio);

  final Size size;
  final double devicePixelRatio;
}

class _ExpectationOutcome {
  _ExpectationOutcome(this.entries, this.failures);

  final List<Map<String, dynamic>> entries;
  final List<String> failures;
}

/// Last pointer position in logical viewport coordinates. The `scrollOffset`
/// probe uses it to resolve the scrollable that actually received the wheel
/// or drag gesture instead of guessing the first `SingleChildScrollView`.
Offset _lastPointerPosition = Offset.zero;

/// Scrollable whose position changed most during the last wheel/drag action.
/// The `scrollOffset` probe prefers it so inner Scrollbar/ListView stages are
/// measured instead of the gallery root (or a text field's internal scroll).
Element? _lastScrolledElement;

/// Complete callback evidence collected across every scenario. Written as
/// `flutter_callbacks.json` (one JSON event per line) in the same shape the
/// Python parity runner parses.
final List<Map<String, dynamic>> _allCallbackEvents = <Map<String, dynamic>>[];

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(_loadFonts);
  tearDownAll(_writeAggregateCallbacks);

  final List<_ScenarioSuite> suites = _loadSuites();
  for (final _ScenarioSuite suite in suites) {
    group(suite.name, () {
      for (final Map<String, dynamic> scenario in suite.scenarios) {
        testWidgets('${suite.name}/${scenario['id']}', (
          WidgetTester tester,
        ) async {
          await _runScenario(tester, suite, scenario);
        });
      }
    });
  }
}

Future<void> _loadFonts() async {
  final FontLoader inter = FontLoader('Inter')
    ..addFont(rootBundle.load('assets/fonts/Inter-Variable.ttf'));
  await inter.load();
  // CupertinoAlertDialog/CupertinoActionSheet hardcode the
  // 'CupertinoSystemText'/'CupertinoSystemDisplay' families with
  // inherit:false, bypassing the theme's Inter styles; on Linux those
  // families don't exist and dialog text renders as test-font bars.
  // Alias these families (and 'Roboto', specified by some M3
    // defaults) to the bundled Inter face.
  for (final String family in <String>[
    'CupertinoSystemText',
    'CupertinoSystemDisplay',
    'Roboto',
  ]) {
    final FontLoader alias = FontLoader(family)
      ..addFont(rootBundle.load('assets/fonts/Inter-Variable.ttf'));
    await alias.load();
  }
  try {
    final FontLoader icons = FontLoader('MaterialIcons')
      ..addFont(rootBundle.load('fonts/MaterialIcons-Regular.otf'));
    await icons.load();
  } on Object {
    // The test font is an acceptable fallback, like capture_sections_test.dart.
  }
  try {
    // The Cupertino showcase renders CupertinoIcons glyphs (navigation bars,
    // tab bar, list tiles, ...); load the package font when the test bundle
    // exposes it.
    final FontLoader cupertinoIcons = FontLoader('CupertinoIcons')
      ..addFont(
        rootBundle.load('packages/cupertino_icons/assets/CupertinoIcons.ttf'),
      );
    await cupertinoIcons.load();
  } on Object {
    // Fall back to the test font.
  }
}

List<_ScenarioSuite> _loadSuites() {
  final Directory directory = _scenarioDirectory();
  return <_ScenarioSuite>[
    for (final String file in _kScenarioFiles)
      _ScenarioSuite(
        file.substring(0, file.length - '.json'.length),
        _readJson('${directory.path}/$file'),
        '${directory.path}/$file',
      ),
  ];
}

Map<String, dynamic> _readJson(String path) {
  final File file = File(path);
  if (!file.existsSync()) {
    throw StateError('Scenario file not found: $path');
  }
  return (jsonDecode(file.readAsStringSync()) as Map<dynamic, dynamic>)
      .cast<String, dynamic>();
}

Directory _scenarioDirectory() {
  final String? configured = Platform.environment['PARITY_SCENARIO_DIR'];
  final List<String> candidates = <String>[
    if (configured != null && configured.isNotEmpty) configured,
    '../parity_interaction/scenarios',
    'tools/parity_interaction/scenarios',
    '../../tools/parity_interaction/scenarios',
  ];
  for (final String candidate in candidates) {
    final Directory directory = Directory(candidate);
    if (directory.existsSync()) {
      return directory;
    }
  }
  throw StateError(
    'Could not locate parity_interaction/scenarios. Looked in: '
    '${candidates.join(', ')}',
  );
}

Directory _outputRoot() {
  final String? configured = Platform.environment['PARITY_INTERACTION_OUT'];
  final Directory directory = Directory(
    configured == null || configured.isEmpty
        ? 'screenshots/parity_interaction'
        : configured,
  );
  directory.createSync(recursive: true);
  return directory;
}

/// Maps scenario sub-sections onto the gallery's top-level section titles.
///
/// The action and containment suites group their scenarios by component
/// family ("Buttons", "Expansion tiles", …), while the Flutter gallery exposes
/// one filterable section for the whole family. Without this mapping the
/// filter would match nothing (or an unrelated section such as the selection
/// "Segmented buttons" page).
String? _sectionFilterFor(String suite, String? section) {
  if (suite == 'base_primitives') {
    // The primitive catalog is only mounted when no section filter is active
    // (`_GalleryPreview` hides it for filtered captures).
    return null;
  }
  if (section == null || section.isEmpty) {
    return section;
  }
  switch (suite) {
    case 'actions':
      return 'Actions';
    case 'containment':
      return 'Containment';
    default:
      return section;
  }
}

_Viewport _viewportOf(dynamic raw) {
  if (raw is Map) {
    final Map<String, dynamic> map = raw.cast<String, dynamic>();
    return _Viewport(
      Size(
        (map['width'] as num?)?.toDouble() ?? 1280,
        (map['height'] as num?)?.toDouble() ?? 900,
      ),
      (map['device_pixel_ratio'] as num?)?.toDouble() ?? 1,
    );
  }
  return const _Viewport(Size(1280, 900), 1);
}

// ---------------------------------------------------------------------------
// Scenario runner
// ---------------------------------------------------------------------------

Future<void> _runScenario(
  WidgetTester tester,
  _ScenarioSuite suite,
  Map<String, dynamic> scenario,
) async {
  final _Viewport viewport = _viewportOf(suite.data['viewport']);
  tester.view.devicePixelRatio = viewport.devicePixelRatio;
  tester.view.physicalSize = viewport.size;
  addTearDown(tester.view.reset);

  final String? scenarioSection = scenario['section'] as String?;
  final String? section = _sectionFilterFor(suite.name, scenarioSection);
  final bool isCupertino = suite.name == 'cupertino';
  final bool reducedMotion =
      (scenario['reduced_motion'] as bool?) ??
      (suite.data['reduced_motion'] as bool?) ??
      true;
  // The Cupertino scenarios describe interactions inside the 1280 px
  // two-column Cupertino grid, whose cells are ~612 px wide. Only the filtered
  // section is mounted here, so cap the preview at 620 px (620 - 2 * 4
  // padding = 612) to keep the same per-cell geometry instead of stretching
  // the single cell across the whole 1280 px viewport.
  final double breakpoint =
      (scenario['breakpoint_px'] as num?)?.toDouble() ??
      (isCupertino ? 620.0 : 1280.0);

  await tester.pumpWidget(
    GalleryApp(
      key: ValueKey<String>('parity-${suite.name}-${scenario['id']}'),
      initialFamily: isCupertino
          ? GalleryFamily.cupertino
          : GalleryFamily.material,
      sectionFilter: section,
      initialReducedMotion: reducedMotion,
      initialBreakpointPx: breakpoint,
    ),
  );
  await tester.pump();

  final Directory scenarioDirectory = Directory(
    '${_outputRoot().path}/${suite.name}/${scenario['id']}',
  )..createSync(recursive: true);
  for (final FileSystemEntity entity in scenarioDirectory.listSync()) {
    if (entity is File &&
        (entity.path.endsWith('.png') ||
            entity.uri.pathSegments.last == 'flutter_callbacks.json' ||
            entity.uri.pathSegments.last == 'snapshot.json')) {
      entity.deleteSync();
    }
  }

  // The automated binding outlines every shadow; the parity captures need the
  // real elevation like capture_sections_test.dart. Restore the flag even when
  // an expectation fails, because the framework verifies it afterwards.
  debugDisableShadows = false;
  addTearDown(() => debugDisableShadows = true);

  final List<String> failures = <String>[];
  final List<String> warnings = <String>[];
  final List<Map<String, dynamic>> phaseResults = <Map<String, dynamic>>[];
  final List<Map<String, dynamic>> callbackEvents = <Map<String, dynamic>>[];
  // Canonical object-snapshot phases (`parity.snapshot/v1`), written to
  // snapshot.json at scenario end. See parity_snapshot.dart.
  final List<Map<String, dynamic>> snapshotPhases = <Map<String, dynamic>>[];
  final TestGesture mouse = await tester.createGesture(
    kind: PointerDeviceKind.mouse,
  );
  _lastPointerPosition = Offset.zero;
  _lastScrolledElement = null;
  await mouse.addPointer(location: Offset.zero);
  addTearDown(mouse.removePointer);
  await tester.pump();

  // Offset actually applied to the gallery's main scroll view. Mirrored into
  // the manifest and the callback log so the Python comparator can assert that
  // the Bevy driver applied the same `scroll_y`.
  double appliedScrollY = 0.0;

  // Semantics must stay enabled for the whole scenario so snapshot
  // collection can read label/flags/focus from the semantics tree.
  // The handle is disposed in the finally below, before the test body
  // returns (addTearDown would run too late for the framework's
  // end-of-test handle verification).
  final SemanticsHandle semanticsHandle = tester.ensureSemantics();
  try {
    await tester.pump();
    final double requestedScrollY =
        (scenario['scroll_y'] as num?)?.toDouble() ?? 0.0;
    appliedScrollY = await _applyScrollY(tester, requestedScrollY);
    final Map<String, dynamic> scrollEvent = <String, dynamic>{
      'event': 'scroll_y',
      'callback': 'scroll_y',
      'value': appliedScrollY,
      'phase': 'setup',
      'backend': 'flutter',
      'raw': jsonEncode(<String, dynamic>{'scroll_y': requestedScrollY}),
    };
    callbackEvents.add(scrollEvent);
    _allCallbackEvents.add(<String, dynamic>{
      ...scrollEvent,
      'suite': suite.name,
      'scenario': '${scenario['id']}',
    });

    final dynamic rawSetup = scenario['setup'];
    if (rawSetup is Map) {
      await _applySetup(
        tester: tester,
        mouse: mouse,
        setup: rawSetup.cast<String, dynamic>(),
        scenario: scenario,
        warnings: isCupertino ? warnings : null,
      );
    }
    _primeScrollable(tester, scenario);

    final List<dynamic> phases = scenario['phases'] as List<dynamic>;
    for (var index = 0; index < phases.length; index++) {
      final Map<String, dynamic> phase =
          (phases[index] as Map<dynamic, dynamic>).cast<String, dynamic>();
      final String phaseId =
          (phase['id'] as String?) ?? 'phase_${index.toString()}';
      final Map<String, dynamic> result = <String, dynamic>{
        'id': phaseId,
        'action': phase['action'] ?? 'capture',
        'png': '${_slug(phaseId)}.png',
      };
      debugPrint(
        '[parity] ${suite.name}/${scenario['id']}/$phaseId '
        'action=${result['action']}',
      );

      if (isCupertino) {
        final List<String> missing = _missingTargets(tester, phase);
        if (missing.isNotEmpty) {
          final String reason =
              '$phaseId skipped: the Cupertino showcase does not expose '
              '${missing.join('; ')}';
          warnings.add(reason);
          debugPrint('[parity][WARN] ${suite.name}/${scenario['id']} $reason');
          result['skipped'] = true;
          result['warnings'] = <String>[reason];
          // Skipped phases still emit a snapshot phase entry; the
          // schema has no "skipped" field, so nodes/callbacks are [].
          snapshotPhases.add(
            buildParitySnapshotPhase(
              phase: phaseId,
              action: result['action'] as String,
              nodes: const <Map<String, dynamic>>[],
              callbacks: const <Map<String, dynamic>>[],
            ),
          );
          phaseResults.add(result);
          continue;
        }
      }

      Future<void> capture(String suffix) => _capturePng(
        tester,
        scenarioDirectory,
        '${_slug(phaseId)}$suffix',
      );

      try {
        await _performAction(
          tester: tester,
          mouse: mouse,
          action: result['action'] as String,
          phase: phase,
          capture: capture,
          cupertino: isCupertino,
        );
      } on Object catch (error, stack) {
        failures.add('$phaseId: action failed: $error\n$stack');
      }

      if (phase['capture'] != false) {
        try {
          await capture('');
        } on Object catch (error, stack) {
          failures.add('$phaseId: capture failed: $error\n$stack');
        }
      }

      final dynamic rawExpectations = phase['expect'];
      var callbacksBefore = callbackEvents.length;
      if (rawExpectations is List && rawExpectations.isNotEmpty) {
        final _ExpectationOutcome outcome = _evaluateExpectations(
          tester: tester,
          phaseId: phaseId,
          rawExpectations: rawExpectations,
        );
        result['expectations'] = outcome.entries;
        failures.addAll(outcome.failures);
        callbacksBefore = callbackEvents.length;
        _collectCallbackEvents(
          suite: suite.name,
          scenario: '${scenario['id']}',
          phaseId: phaseId,
          rawExpectations: rawExpectations,
          entries: outcome.entries,
          into: callbackEvents,
        );
      }

      final List<Map<String, dynamic>> rois = _measureRois(
        tester: tester,
        rawRois: phase['rois'],
        phaseId: phaseId,
      );
      if (rois.isNotEmpty) {
        result['rois'] = rois;
      }

      // Canonical object snapshot at the same settled point as the
      // ROI measurement (after the action, expectations and PNG).
      // `_lastPointerPosition` still holds its Offset.zero sentinel
      // until the first action/setup actually moves the pointer, so
      // that sentinel maps to "no pointer yet" (hovered: null).
      try {
        snapshotPhases.add(
          buildParitySnapshotPhase(
            phase: phaseId,
            action: result['action'] as String,
            nodes: collectParitySnapshotNodes(
              root: tester.element(find.byType(MaterialApp).first),
              viewportSize: viewport.size,
              lastPointerPosition: _lastPointerPosition == Offset.zero
                  ? null
                  : _lastPointerPosition,
            ),
            callbacks: paritySnapshotCallbacksForPhase(
              phaseCallbackEvents: callbackEvents.sublist(callbacksBefore),
              rawExpectations: rawExpectations is List<dynamic>
                  ? rawExpectations
                  : const <dynamic>[],
              entries: result['expectations'] is List<dynamic>
                  ? (result['expectations'] as List<dynamic>)
                        .cast<Map<String, dynamic>>()
                  : const <Map<String, dynamic>>[],
            ),
          ),
        );
      } on Object catch (error, stack) {
        failures.add('$phaseId: snapshot collection failed: $error\n$stack');
        snapshotPhases.add(
          buildParitySnapshotPhase(
            phase: phaseId,
            action: result['action'] as String,
            nodes: const <Map<String, dynamic>>[],
            callbacks: const <Map<String, dynamic>>[],
          ),
        );
      }
      phaseResults.add(result);
    }
  } on Object catch (error, stack) {
    failures.add('scenario failed: $error\n$stack');
  } finally {
    debugDisableShadows = true;
    semanticsHandle.dispose();
  }

  _writeScenarioArtifacts(
    scenarioDirectory: scenarioDirectory,
    suite: suite.name,
    scenarioId: '${scenario['id']}',
    callbackEvents: callbackEvents,
  );

  final Map<String, dynamic> manifest = <String, dynamic>{
    'schema': 'parity_interaction.replay/v1',
    'suite': suite.name,
    'scenario': scenario['id'],
    'section': section,
    'scroll_y': appliedScrollY,
    'viewport': <String, dynamic>{
      'width': viewport.size.width,
      'height': viewport.size.height,
      'device_pixel_ratio': viewport.devicePixelRatio,
      'physical_width': (viewport.size.width * viewport.devicePixelRatio),
      'physical_height': (viewport.size.height * viewport.devicePixelRatio),
    },
    'reduced_motion': reducedMotion,
    'breakpoint_px': breakpoint,
    'phases': phaseResults,
    'callbacks': callbackEvents,
    'failures': failures,
    if (warnings.isNotEmpty) 'warnings': warnings,
  };
  File(
    '${scenarioDirectory.path}/manifest.json',
  ).writeAsStringSync(const JsonEncoder.withIndent('  ').convert(manifest));

  writeParitySnapshot(
    '${scenarioDirectory.path}/snapshot.json',
    buildParitySnapshotDocument(
      suite: suite.name,
      scenario: '${scenario['id']}',
      section: section,
      viewportSize: viewport.size,
      devicePixelRatio: viewport.devicePixelRatio,
      scrollY: appliedScrollY,
      phases: snapshotPhases,
    ),
  );

  if (failures.isNotEmpty) {
    fail(
      '${suite.name}/${scenario['id']} failed '
      '(${failures.length} issue(s)):\n${failures.join('\n')}',
    );
  }
}

/// Collects verified widget callbacks into the parity event log.
///
/// The scenario's `expect` blocks are the callback contract shared with the
/// Bevy runner; an event is appended only when its expectation actually passed,
/// so the log describes observed interactions rather than aspirations.
void _collectCallbackEvents({
  required String suite,
  required String scenario,
  required String phaseId,
  required List<dynamic> rawExpectations,
  required List<Map<String, dynamic>> entries,
  required List<Map<String, dynamic>> into,
}) {
  for (var index = 0; index < rawExpectations.length; index++) {
    final dynamic raw = rawExpectations[index];
    if (raw is! Map) {
      continue;
    }
    final Map<String, dynamic> expectation = raw.cast<String, dynamic>();
    final String? rawName = expectation['callback'] as String?;
    if (rawName == null || rawName.isEmpty) {
      continue;
    }
    final bool passed =
        index < entries.length && entries[index]['passed'] == true;
    if (!passed) {
      continue;
    }
    final String? canonical = _canonicalCallbackName(rawName);
    if (canonical == null) {
      continue;
    }
    dynamic value = _callbackValue(expectation, canonical);
    if (canonical == 'Scroll-Offset' && value == null) {
      value = index < entries.length ? entries[index]['actual'] : null;
    }
    final Map<String, dynamic> event = <String, dynamic>{
      'event': canonical,
      'value': value,
      'phase': phaseId,
      'raw': jsonEncode(expectation),
    };
    into.add(event);
    _allCallbackEvents.add(<String, dynamic>{
      ...event,
      'suite': suite,
      'scenario': scenario,
    });
  }
}

String _callbackKey(String value) => value
    .toLowerCase()
    .replaceAll(RegExp(r'[^a-z0-9]+'), '_')
    .replaceAll(RegExp(r'^_+|_+$'), '');

const Map<String, String> _kCallbackAliases = <String, String>{
  // Cupertino contract events (cupertino.json `expected_callbacks`).
  'cupertinoactivated': 'onPressed',
  'cupertinoswitchchanged': 'onChanged',
  'cupertinocheckboxchanged': 'onChanged',
  'cupertinoradiochanged': 'onChanged',
  'cupertinosliderchanged': 'onChanged',
  'cupertinosegmentedchanged': 'onChanged',
  'cupertinopickerchanged': 'onChanged',
  'cupertinodatetimechanged': 'onChanged',
  'cupertinoexpansionchanged': 'onExpanded',
  'cupertinodialogactionactivated': 'onPressed',
  'cupertinotextchanged': 'onChanged',
  'cupertinosubmitted': 'onSubmitted',
  'onpressed': 'onPressed',
  'onpress': 'onPressed',
  'onclick': 'onPressed',
  'ontap': 'onPressed',
  'onchanged': 'onChanged',
  'onchange': 'onChanged',
  'onlongpress': 'onLongPress',
  'onlongclick': 'onLongPress',
  'onhover': 'onHover',
  'onhoverchanged': 'onHover',
  'onselected': 'onSelected',
  'onselection': 'onSelected',
  'ondismissed': 'onDismissed',
  'ondismiss': 'onDismissed',
  'ondeleted': 'onDeleted',
  'ondelete': 'onDeleted',
  'onexpanded': 'onExpanded',
  'onexpand': 'onExpanded',
  'onsubmitted': 'onSubmitted',
  'onsubmit': 'onSubmitted',
  'scrolloffset': 'Scroll-Offset',
  'scrollposition': 'Scroll-Offset',
  'scrollvalue': 'Scroll-Offset',
  'sliderwert': 'Slider-Wert',
  'slidervalue': 'Slider-Wert',
  'ondragstart': 'onDragStart',
  'ondragupdate': 'onDragUpdate',
  'ondragend': 'onDragEnd',
  'ondoubletap': 'onDoubleTap',
  'onreleased': 'onReleased',
  'onrelease': 'onReleased',
  'onscroll': 'onScroll',
};

/// Port of `run_parity_interactions._normalise_expectation_callback` so the
/// Flutter log uses exactly the names the Python runner compares.
String? _canonicalCallbackName(String raw) {
  final String text = raw.trim();
  final String key = _callbackKey(text);
  if (key.isEmpty) {
    return null;
  }
  final String? alias = _kCallbackAliases[key];
  if (alias != null) {
    return alias;
  }
  for (final String canonical in <String>[
    'onLongPress',
    'onDoubleTap',
    'onDragStart',
    'onDragUpdate',
    'onDragEnd',
    'onDismissed',
    'onSubmitted',
    'onExpanded',
    'onSelected',
    'onPressed',
    'onChanged',
    'onDeleted',
    'onHover',
    'onReleased',
    'onScroll',
  ]) {
    if (_callbackKey(canonical) == key) {
      return canonical;
    }
  }
  if (key.contains('gesturelongpressed') ||
      (key.contains('long') && key.contains('press'))) {
    return 'onLongPress';
  }
  if (key.contains('gestureactivated') ||
      (key.contains('gesturetap') && !key.contains('cancel'))) {
    if (key.contains('gesturetapdown') || key.contains('gesturetapup')) {
      return null;
    }
    return 'onPressed';
  }
  if (key.contains('gesturetapcancelled') || key.contains('ontapcancel')) {
    return 'onDismissed';
  }
  if (key.contains('dismissibledismissed') ||
      key.contains('ondismissed') ||
      key.contains('dismiss')) {
    return 'onDismissed';
  }
  if (key.contains('md3dismissed') || key.contains('onclosing')) {
    return 'onDismissed';
  }
  if (key.contains('mouseregion')) {
    return 'onHover';
  }
  if (key.contains('scrollable') && key.contains('scroll')) {
    return 'Scroll-Offset';
  }
  if (key.contains('md3selectionchanged') ||
      key.contains('md3multiselectionchanged')) {
    return 'onSelected';
  }
  if (key.contains('onselectionchanged') ||
      key.contains('ondestinationselected')) {
    return 'onSelected';
  }
  if (key.contains('md3expansionchanged') ||
      key.contains('onexpansionchanged')) {
    return 'onExpanded';
  }
  if (key.contains('onopened') || key.contains('openview')) {
    return 'onExpanded';
  }
  if (key.contains('closeview')) {
    return 'onDismissed';
  }
  if (key.contains('md3toggled') ||
      (key.contains('activate') && !key.contains('activated'))) {
    return 'onPressed';
  }
  if (key.contains('onsort') ||
      key.contains('onsteptapped') ||
      key.contains('onindexchanged')) {
    return 'onSelected';
  }
  if (key.contains('animate') && key.contains('to')) {
    return 'onSelected';
  }
  if (key.contains('onpressed') ||
      key.contains('onclick') ||
      key.contains('ontap')) {
    return 'onPressed';
  }
  if (key.contains('onchanged') ||
      key.contains('ondrawerchanged') ||
      key.contains('ondatechanged')) {
    return 'onChanged';
  }
  if (key.contains('ondelete') || key.contains('ondeleted')) {
    return 'onDeleted';
  }
  if (key.contains('onselected')) {
    return 'onSelected';
  }
  if (key.contains('onexpanded')) {
    return 'onExpanded';
  }
  if (key.contains('onsubmitted')) {
    return 'onSubmitted';
  }
  if (key.contains('onhover') || key.contains('tooltip')) {
    return 'onHover';
  }
  if (key.contains('shown')) {
    return 'onExpanded';
  }
  if (key.contains('cancel')) {
    return 'onDismissed';
  }
  return null;
}

dynamic _callbackValue(
  Map<String, dynamic> expectation,
  String canonical,
) {
  final dynamic args = expectation['args'];
  dynamic value;
  if (canonical == 'onHover') {
    if (args is List && args.isNotEmpty) {
      value = args[0];
    } else {
      final String key = _callbackKey('${expectation['callback'] ?? ''}');
      if (key.contains('exit') ||
          key.contains('leave') ||
          key.contains('left') ||
          key.contains('unhover')) {
        value = false;
      } else if (key.contains('enter') || key.contains('hover')) {
        value = true;
      } else {
        value = expectation['value'] ?? true;
      }
    }
  } else {
    value =
        expectation['value'] ??
        expectation['offset'] ??
        expectation['position'];
    if (value == null && args is List && args.isNotEmpty) {
      value = args[0];
    }
    if (value == null) {
      final dynamic fields = expectation['fields'];
      if (fields is Map) {
        for (final String field in <String>[
          'offset',
          'direction',
          'expanded',
          'selected',
          'index',
          'indices',
          'reason',
          'value',
        ]) {
          if (fields[field] != null) {
            value = fields[field];
            break;
          }
        }
      }
    }
    if (value is List && value.length == 1) {
      value = value[0];
    }
  }
  if (canonical == 'onPressed') {
    value = null;
  }
  return value;
}

/// Mirrors every phase PNG into the `--frames-dir` layout consumed by
/// `run_parity_interactions.py`:
///
///   `<out>/frames/<scenario>/<phase>.png`
///   `<out>/frames/<scenario>/flutter/<phase>.png`
///
/// and writes the scenario's callback log next to both copies.
void _writeScenarioArtifacts({
  required Directory scenarioDirectory,
  required String suite,
  required String scenarioId,
  required List<Map<String, dynamic>> callbackEvents,
}) {
  final Directory framesRoot = Directory(
    '${_outputRoot().path}/frames/$scenarioId',
  );
  if (framesRoot.existsSync()) {
    framesRoot.deleteSync(recursive: true);
  }
  framesRoot.createSync(recursive: true);
  final Directory flutterRoot = Directory('${framesRoot.path}/flutter')
    ..createSync(recursive: true);
  for (final FileSystemEntity entity in scenarioDirectory.listSync()) {
    if (entity is! File || !entity.path.endsWith('.png')) {
      continue;
    }
    final String name = entity.uri.pathSegments.last;
    entity.copySync('${framesRoot.path}/$name');
    entity.copySync('${flutterRoot.path}/$name');
  }
  final String lines = callbackEvents
      .map((Map<String, dynamic> event) => jsonEncode(event))
      .join('\n');
  final String body = lines.isEmpty ? '' : '$lines\n';
  File(
    '${scenarioDirectory.path}/flutter_callbacks.json',
  ).writeAsStringSync(body, flush: true);
  File(
    '${framesRoot.path}/flutter_callbacks.json',
  ).writeAsStringSync(body, flush: true);
}

void _writeAggregateCallbacks() {
  final File file = File('${_outputRoot().path}/flutter_callbacks.json');
  final String lines = _allCallbackEvents
      .map((Map<String, dynamic> event) => jsonEncode(event))
      .join('\n');
  file.writeAsStringSync(lines.isEmpty ? '' : '$lines\n', flush: true);
}

/// The gallery's page-level scroll view.
///
/// It is the outermost [SingleChildScrollView], so depth-first traversal
/// yields it first; inner demo scrollables (lists, wheels, text fields) are
/// always descendants.
Finder _pageScrollView() => find.byType(SingleChildScrollView).first;

/// Scrolls [finder] into the page viewport without moving nested scrollables.
///
/// [WidgetTester.ensureVisible] aligns the target with the leading edge of
/// *every* ancestor scrollable. For a target inside a nested list (the
/// Cupertino scrollbar stage or the refresh list) that shifts the inner
/// position by the text's inset inside its row (6.5 / 8.5 px) even though the
/// target was already visible. The Cupertino scenarios assert those inner
/// offsets start at zero, so only the page scroller moves here, and only by
/// the minimal amount that brings the target back into its viewport.
Future<void> _revealInPage(WidgetTester tester, Finder finder) async {
  final Finder scrollerFinder = _pageScrollView();
  final SingleChildScrollView scroller =
      tester.widget<SingleChildScrollView>(scrollerFinder);
  final ScrollController? controller = scroller.controller;
  if (controller == null || !controller.hasClients) {
    return;
  }
  final Rect viewport = tester.getRect(scrollerFinder);
  final Rect target = tester.getRect(finder.first);
  final ScrollPosition position = controller.position;
  double offset = position.pixels;
  if (target.top < viewport.top) {
    offset -= viewport.top - target.top;
  } else if (target.bottom > viewport.bottom) {
    offset += target.bottom - viewport.bottom;
  }
  if (offset == position.pixels) {
    return;
  }
  controller.jumpTo(
    offset
        .clamp(position.minScrollExtent, position.maxScrollExtent)
        .toDouble(),
  );
  await tester.pump();
}

/// Applies the scenario's synchronized `scroll_y` to the gallery viewport.
///
/// Coordinate space: logical pixels from the top of the filtered section
/// content, i.e. the offset of the gallery's main scroll view. The requested
/// offset is clamped to `maxScrollExtent` (never beyond the content end), which
/// matches the Bevy driver's `ScrollViewState::jump_to` clamp. Returns the
/// offset actually applied. A missing/zero value keeps the legacy behaviour of
/// leaving the viewport at its initial offset.
Future<double> _applyScrollY(WidgetTester tester, double scrollY) async {
  if (scrollY <= 0) {
    return 0.0;
  }
  final Finder scrollerFinder = _pageScrollView();
  if (scrollerFinder.evaluate().isEmpty) {
    return 0.0;
  }
  final SingleChildScrollView scroller =
      tester.widget<SingleChildScrollView>(scrollerFinder);
  final ScrollController? controller = scroller.controller;
  if (controller == null || !controller.hasClients) {
    return 0.0;
  }
  controller.jumpTo(scrollY.clamp(0.0, controller.position.maxScrollExtent));
  await tester.pump();
  return controller.position.pixels;
}

Future<void> _applySetup({
  required WidgetTester tester,
  required TestGesture mouse,
  required Map<String, dynamic> setup,
  required Map<String, dynamic> scenario,
  List<String>? warnings,
}) async {
  final dynamic reveal = setup['reveal'];
  if (reveal is Map) {
    final Finder? finder = _finderOrWarn(
      tester,
      reveal.cast<String, dynamic>(),
      'setup.reveal',
      warnings,
    );
    if (finder != null) {
      if (warnings == null) {
        await tester.ensureVisible(finder.first);
      } else {
        // Cupertino: keep nested scroll positions at zero (see
        // `_revealInPage`).
        await _revealInPage(tester, finder);
      }
      await tester.pump();
    }
  }

  final dynamic revealAll = setup['reveal_all'];
  if (revealAll is List) {
    for (final dynamic raw in revealAll) {
      if (raw is! Map) {
        continue;
      }
      final Finder? finder = _finderOrWarn(
        tester,
        raw.cast<String, dynamic>(),
        'setup.reveal_all',
        warnings,
      );
      if (finder != null) {
        if (warnings == null) {
          await tester.ensureVisible(finder.first);
        } else {
          await _revealInPage(tester, finder);
        }
        await tester.pump();
      }
    }
  }

  final dynamic scrollTo = setup['scroll_to'];
  if (scrollTo is num) {
    final SingleChildScrollView scroller = tester.widget<SingleChildScrollView>(
      _pageScrollView(),
    );
    final ScrollController? controller = scroller.controller;
    if (controller != null && controller.hasClients) {
      controller.jumpTo(
        scrollTo.toDouble().clamp(
          0.0,
          controller.position.maxScrollExtent,
        ),
      );
    }
    await tester.pump();
  }

  final dynamic pointer = setup['pointer'];
  if (pointer is Map) {
    final Offset point = _offsetFrom(pointer, Offset.zero);
    _lastPointerPosition = point;
    await mouse.moveTo(point);
    await tester.pump();
  }

  final num? waitMs = setup['wait_ms'] as num?;
  if (waitMs != null && waitMs > 0) {
    await tester.pump(Duration(milliseconds: waitMs.round()));
  }
}

// ---------------------------------------------------------------------------
// Actions
// ---------------------------------------------------------------------------

Future<void> _performAction({
  required WidgetTester tester,
  required TestGesture mouse,
  required String action,
  required Map<String, dynamic> phase,
  required Future<void> Function(String suffix) capture,
  bool cupertino = false,
}) async {
  switch (action) {
    case 'capture':
      await tester.pump(_milliseconds(phase['settle_ms'], Duration.zero));
      return;
    case 'wait':
      await tester.pump(
        _milliseconds(phase['duration_ms'] ?? phase['settle_ms'], Duration.zero),
      );
      return;
    case 'move_away':
      _lastPointerPosition = const Offset(1, 1);
      await mouse.moveTo(_lastPointerPosition);
      await tester.pump();
      await tester.pump(_milliseconds(phase['settle_ms'], Duration.zero));
      // Tooltip timers fire during the settle pump; one more frame advances
      // the 100 ms exit fade so the overlay is actually gone when measured.
      await tester.pump(const Duration(milliseconds: 120));
      return;
    case 'hover':
      final Offset point = _phasePoint(tester, phase);
      _lastPointerPosition = point;
      await mouse.moveTo(point);
      await tester.pump();
      await tester.pump(
        _milliseconds(phase['duration_ms'], const Duration(milliseconds: 250)),
      );
      return;
    case 'click':
      final Offset point = _phasePoint(tester, phase);
      _lastPointerPosition = point;
      await mouse.moveTo(point);
      await tester.pump();
      await tester.pump(
        _milliseconds(phase['hover_ms'], const Duration(milliseconds: 16)),
      );
      await mouse.down(point);
      await tester.pump();
      final Duration hold = _milliseconds(
        phase['hold_ms'],
        Duration.zero,
      );
      if (hold.inMilliseconds > 0) {
        await tester.pump(hold);
      }
      if (phase['capture_before_release'] == true) {
        await capture('_pressed');
      }
      await mouse.up();
      final Duration settle = _milliseconds(
        phase['settle_ms'],
        const Duration(milliseconds: 300),
      );
      // Timed scenarios (`"timed": true`) capture a mid-animation frame:
      // honor the exact settle instead of the usual 350 ms floor so both
      // drivers freeze the same point of the animation timeline.
      final bool timed = phase['timed'] == true;
      await tester.pump();
      await tester.pump(
        timed
            ? settle
            : (settle < const Duration(milliseconds: 350)
                ? const Duration(milliseconds: 350)
                : settle),
      );
      // A double-tap recognizer (GestureDetector.onTap + onDoubleTap) only
      // commits the single tap after kDoubleTapTimeout; one extra frame makes
      // that state change visible to the following expectations.
      if (!timed) {
        await tester.pump(const Duration(milliseconds: 16));
      }
      return;
    case 'key_press':
      final dynamic rawTarget = phase['target'];
      if (rawTarget is! Map) {
        throw TestFailure('key_press needs a target: ${phase['id']}');
      }
      final Finder finder = _requireFinder(
        tester,
        rawTarget.cast<String, dynamic>(),
        'key_press target',
      );
      final List<String> keys = <String>[
        for (final dynamic key
            in phase['keys'] as List<dynamic>? ?? const <dynamic>[])
          '$key',
      ];
      if (keys.isEmpty) {
        return;
      }
      await tester.showKeyboard(finder.first);
      final Finder editable = find
          .descendant(
            of: finder.first,
            matching: find.byType(EditableText),
            matchRoot: true,
          )
          .first;
      String text = tester.widget<EditableText>(editable).controller.text;
      for (final String key in keys) {
        text += key;
        tester.testTextInput.enterText(text);
        await tester.pump(
          _milliseconds(phase['step_ms'], const Duration(milliseconds: 16)),
        );
      }
      await tester.pump(_milliseconds(phase['settle_ms'], Duration.zero));
      return;
    case 'long_press':
      final Offset point = _phasePoint(tester, phase);
      _lastPointerPosition = point;
      await mouse.moveTo(point);
      await tester.pump();
      await mouse.down(point);
      await tester.pump();
      await tester.pump(
        _milliseconds(phase['hold_ms'], const Duration(milliseconds: 700)),
      );
      if (phase['capture_before_release'] != false) {
        await capture('_held');
      }
      await mouse.up();
      await tester.pump();
      await tester.pump(
        _milliseconds(phase['settle_ms'], const Duration(milliseconds: 100)),
      );
      return;
    case 'press_and_move':
      final Rect targetRect = _phaseTargetRect(tester, phase);
      final dynamic rawTargetSpec = phase['target'];
      final Map<String, dynamic>? targetSpec = rawTargetSpec is Map
          ? rawTargetSpec.cast<String, dynamic>()
          : null;
      final dynamic rawStart = phase['start'];
      Offset point;
      if (rawStart is Map) {
        double sx = (rawStart['x'] as num?)?.toDouble() ?? 0.5;
        final double sy = (rawStart['y'] as num?)?.toDouble() ?? 0.5;
        final bool scrollbarTarget =
            targetSpec != null && _isScrollbarTarget(targetSpec['type']);
        if (scrollbarTarget && sx >= 0.9 && targetRect.width > 0) {
          // The native Scrollbar thumb is an 8 dp lane at the trailing edge;
          // 0.97 can land a few pixels beside it. Aim at the lane centre.
          sx = 1.0 - (4.0 / targetRect.width);
        }
        point = Offset(
          targetRect.left + targetRect.width * sx,
          targetRect.top + targetRect.height * sy,
        );
      } else if (phase['anchor'] == null) {
        // Drag surfaces such as bottom sheets sit in the lower part of their
        // stage; a 60 % vertical grab is reliably inside the interactive
        // child while still hitting sliders, switches and rows.
        point = Offset(
          targetRect.left + targetRect.width * 0.5,
          targetRect.top + targetRect.height * 0.6,
        );
      } else {
        point = _phasePoint(tester, phase, targetRect);
      }
      if (targetSpec != null) {
        point = _sliderThumbStart(tester, targetSpec, targetRect, point);
      }
      final Offset delta = _dragDelta(phase['move_by'], targetRect);
      // Flutter's Scrollbar thumb recognizer is a drag recognizer with the
      // standard 18 dp touch slop. A 10 dp thumb nudge therefore never starts
      // a drag in widget tests; extend sub-slop scrollbar drags along their
      // own direction so the underlying scroll still sees the gesture.
      Offset effectiveDelta = delta;
      if (targetSpec != null &&
          _isScrollbarTarget(targetSpec['type']) &&
          delta.distance > 0 &&
          delta.distance <= kTouchSlop) {
        effectiveDelta = delta / delta.distance * (kTouchSlop + 2);
      }
      final int steps = (phase['steps'] as num?)?.toInt() ?? 4;
      final Map<Element, double> scrollBefore = _scrollPixels(tester);
      _lastPointerPosition = point;
      await mouse.moveTo(point);
      await tester.pump();
      await mouse.down(point);
      await tester.pump();
      await tester.pump(
        _milliseconds(phase['press_ms'], const Duration(milliseconds: 100)),
      );
      if (cupertino && effectiveDelta.distance > 0) {
        // Flutter's drag recognizers swallow the first pointer delta that
        // crosses the pointer slop (1 px for a mouse) before reporting
        // updates. The Cupertino scenarios are authored for the full move_by
        // vector, so prime the gesture with that slop move.
        final Offset prime = effectiveDelta / effectiveDelta.distance * 2.0;
        _lastPointerPosition = point + prime;
        await mouse.moveTo(_lastPointerPosition);
        await tester.pump();
      }
      for (var step = 0; step < steps; step++) {
        final Offset next = _lastPointerPosition +
            Offset(effectiveDelta.dx / steps, effectiveDelta.dy / steps);
        _lastPointerPosition = next;
        await mouse.moveTo(next);
        await tester.pump(
          _milliseconds(phase['step_ms'], const Duration(milliseconds: 16)),
        );
      }
      if (cupertino &&
          _isPickerTarget(tester, targetSpec) &&
          !_scrollChanged(tester, scrollBefore) &&
          effectiveDelta.dy != 0) {
        // A mouse drag cannot move a wheel picker: Flutter's default
        // ScrollBehavior excludes PointerDeviceKind.mouse from dragDevices.
        // Replay the vertical intent as a pointer-scroll signal, which the
        // fixed-extent physics snaps to the nearest item exactly like a wheel.
        await tester.sendEventToBinding(
          PointerScrollEvent(
            position: point,
            scrollDelta: Offset(0, -effectiveDelta.dy),
          ),
        );
        await tester.pump();
        await tester.pump(
          _milliseconds(
            phase['settle_ms'],
            const Duration(milliseconds: 300),
          ),
        );
      }
      if (phase['capture_before_release'] != false) {
        await capture('_pressed');
      }
      await mouse.up();
      await tester.pump();
      await tester.pump(
        _milliseconds(phase['settle_ms'], const Duration(milliseconds: 250)),
      );
      _rememberScrollChange(tester, scrollBefore);
      final dynamic dragTarget = phase['target'];
      if (dragTarget is Map && _isScrollbarTarget(dragTarget['type'])) {
        // Flutter excludes PointerDeviceKind.mouse from ScrollBehavior's
        // dragDevices, and the RawScrollbar thumb never becomes interactive
        // under the automated binding. Replay the scrub on the attached
        // ScrollPosition using the thumb geometry: moving the thumb by d
        // scrolls by d / (viewport / content).
        final Element? inner = _scrollableAtPoint(tester, point);
        if (inner != null && inner.mounted) {
          final double? beforePixels = scrollBefore[inner];
          final ScrollableState state = tester.state<ScrollableState>(
            _elementFinder(inner),
          );
          if (beforePixels != null &&
              (state.position.pixels - beforePixels).abs() < 0.5) {
            final ScrollPosition position = state.position;
            final double contentExtent =
                position.viewportDimension + position.maxScrollExtent;
            final double thumbFraction = contentExtent > 0
                ? position.viewportDimension / contentExtent
                : 1.0;
            final double primaryDelta = position.axis == Axis.vertical
                ? delta.dy
                : delta.dx;
            final double scrollDelta = thumbFraction > 0
                ? primaryDelta / thumbFraction
                : primaryDelta;
            position.jumpTo(
              (position.pixels + scrollDelta).clamp(
                position.minScrollExtent,
                position.maxScrollExtent,
              ),
            );
            await tester.pump();
            await tester.pump(
              _milliseconds(
                phase['settle_ms'],
                const Duration(milliseconds: 250),
              ),
            );
            _lastScrolledElement = inner;
          }
        }
      }
      return;
    case 'wheel_scroll':
      final Offset point = _phasePoint(tester, phase);
      final Offset delta = _offsetFrom(
        phase['scroll_delta'],
        const Offset(0, 53),
      );
      final int notches = (phase['notches'] as num?)?.toInt() ?? 1;
      final Map<Element, double> scrollBefore = _scrollPixels(tester);
      _lastPointerPosition = point;
      await mouse.moveTo(point);
      await tester.pump();
      for (var notch = 0; notch < notches; notch++) {
        await tester.sendEventToBinding(
          PointerScrollEvent(position: point, scrollDelta: delta),
        );
        await tester.pump(
          _milliseconds(phase['step_ms'], const Duration(milliseconds: 50)),
        );
      }
      await tester.pump(
        _milliseconds(phase['settle_ms'], const Duration(milliseconds: 250)),
      );
      _rememberScrollChange(tester, scrollBefore);
      return;
    default:
      throw TestFailure('Unsupported action "$action"');
  }
}

/// Resolves a drag vector. `space: target_fraction` scales the vector by the
/// target's width/height (the scenario dialect used by Dismissible, bottom
/// sheet and carousel drags).
Offset _dragDelta(dynamic raw, Rect targetRect) {
  if (raw is Map) {
    final double dx = (raw['dx'] as num?)?.toDouble() ??
        (raw['x'] as num?)?.toDouble() ??
        0;
    final double dy = (raw['dy'] as num?)?.toDouble() ??
        (raw['y'] as num?)?.toDouble() ??
        0;
    final String space = '${raw['space'] ?? raw['units'] ?? ''}'.toLowerCase();
    if (space == 'target_fraction' ||
        space == 'fraction' ||
        raw['fraction'] == true) {
      return Offset(dx * targetRect.width, dy * targetRect.height);
    }
    return Offset(dx, dy);
  }
  return _offsetFrom(raw, const Offset(40, 0));
}

/// Scrollbar widgets whose thumb drag needs the position-scrub fallback.
bool _isScrollbarTarget(dynamic type) =>
    type == 'Scrollbar' || type == 'CupertinoScrollbar';

/// Snaps a CupertinoSlider drag start onto the thumb.
///
/// `_RenderCupertinoSlider.hitTestSelf` only accepts pointers within the thumb
/// radius, so a drag that starts on the track never reaches the widget. The
/// scenario distances still describe the intended drag, so only the start
/// point is moved; the vertical position is kept.
Offset _sliderThumbStart(
  WidgetTester tester,
  Map<String, dynamic> target,
  Rect rect,
  Offset requested,
) {
  final Finder finder;
  try {
    finder = _resolve(tester, target);
  } on Object {
    return requested;
  }
  if (finder.evaluate().isEmpty) {
    return requested;
  }
  final Widget widget = tester.widget(finder.first);
  if (widget is! CupertinoSlider) {
    return requested;
  }
  const double radius = 14.0; // CupertinoThumbPainter.radius (28 dp thumb)
  const double padding = 8.0; // Cupertino slider track padding
  final double span = widget.max - widget.min;
  final double fraction = span > 0
      ? ((widget.value - widget.min) / span).clamp(0.0, 1.0)
      : 0.0;
  final double extent = rect.width > 2 * (padding + radius)
      ? rect.width - 2 * (padding + radius)
      : 0.0;
  final Offset thumb = Offset(
    rect.left + padding + radius + fraction * extent,
    rect.center.dy,
  );
  return (requested - thumb).distance <= radius + padding ? requested : thumb;
}

Finder _preferHitTestable(Finder finder) {
  try {
    final Finder hit = finder.hitTestable();
    if (hit.evaluate().isNotEmpty) {
      return hit;
    }
  } on Object {
    // Fall back to the geometric candidate below.
  }
  return finder;
}

Map<Element, double> _scrollPixels(WidgetTester tester) {
  final Map<Element, double> pixels = <Element, double>{};
  for (final Element element in find.byType(Scrollable).evaluate()) {
    try {
      final ScrollableState state = tester.state<ScrollableState>(
        _elementFinder(element),
      );
      pixels[element] = state.position.pixels;
    } on Object {
      // The scrollable may not have a position yet (disposed/offstage).
    }
  }
  return pixels;
}

/// Innermost scrollable whose render rectangle contains [point].
Element? _scrollableAtPoint(WidgetTester tester, Offset point) {
  final List<(Rect, Element)> hits = <(Rect, Element)>[];
  for (final Element element in find.byType(Scrollable).evaluate()) {
    try {
      final Rect rect = tester.getRect(_elementFinder(element));
      if (rect.contains(point)) {
        hits.add((rect, element));
      }
    } on Object {
      // Skip scrollables without a laid-out render box.
    }
  }
  if (hits.isEmpty) {
    return null;
  }
  hits.sort(((Rect, Element) a, (Rect, Element) b) =>
      (a.$1.width * a.$1.height).compareTo(b.$1.width * b.$1.height));
  return hits.first.$2;
}

/// Anchors the `scrollOffset` probe to the scenario's interaction surface
/// before the first action runs. Without this, the rest phase of a Scrollbar
/// or virtual-list scenario would measure the gallery root (which
/// `ensureVisible` has already scrolled) instead of the inner view.
void _primeScrollable(WidgetTester tester, Map<String, dynamic> scenario) {
  final dynamic rawPhases = scenario['phases'];
  if (rawPhases is! List) {
    return;
  }
  for (final dynamic rawPhase in rawPhases) {
    if (rawPhase is! Map) {
      continue;
    }
    final Map<String, dynamic> phase = rawPhase.cast<String, dynamic>();
    Offset? point;
    final dynamic target = phase['target'];
    if (target is Map) {
      try {
        point = _phaseTargetRect(tester, phase).center;
      } on Object {
        point = null;
      }
    } else if (phase['point'] is Map) {
      point = _offsetFrom(phase['point'], Offset.zero);
    }
    if (point == null) {
      continue;
    }
    final Element? scrollable = _scrollableAtPoint(tester, point);
    if (scrollable != null) {
      _lastScrolledElement = scrollable;
      return;
    }
  }
}

void _rememberScrollChange(
  WidgetTester tester,
  Map<Element, double> before,
) {
  Element? best;
  double bestDelta = 0.5;
  for (final MapEntry<Element, double> entry in before.entries) {
    if (!entry.key.mounted) {
      continue;
    }
    try {
      final ScrollableState state = tester.state<ScrollableState>(
        _elementFinder(entry.key),
      );
      final double delta = (state.position.pixels - entry.value).abs();
      if (delta > bestDelta) {
        best = entry.key;
        bestDelta = delta;
      }
    } on Object {
      // Ignore scrollables that disappeared during the gesture.
    }
  }
  if (best != null) {
    _lastScrolledElement = best;
  }
}

/// Whether any scrollable moved since [before] was captured.
bool _scrollChanged(WidgetTester tester, Map<Element, double> before) {
  for (final MapEntry<Element, double> entry in before.entries) {
    if (!entry.key.mounted) {
      continue;
    }
    try {
      final ScrollableState state = tester.state<ScrollableState>(
        _elementFinder(entry.key),
      );
      if ((state.position.pixels - entry.value).abs() > 0.5) {
        return true;
      }
    } on Object {
      // Ignore scrollables that disappeared during the gesture.
    }
  }
  return false;
}

/// Whether [rawTarget] sits inside a wheel picker (CupertinoPicker,
/// CupertinoDatePicker, CupertinoTimerPicker or a bare ListWheelScrollView).
///
/// Mouse drags never reach these scrollables (the default ScrollBehavior only
/// enables touch-like drag devices), so `press_and_move` replays them as
/// pointer-scroll signals instead.
bool _isPickerTarget(WidgetTester tester, dynamic rawTarget) {
  if (rawTarget is! Map) {
    return false;
  }
  try {
    final Finder finder = _resolve(tester, rawTarget.cast<String, dynamic>());
    if (finder.evaluate().isEmpty) {
      return false;
    }
    bool picker = false;
    finder.first.evaluate().first.visitAncestorElements((Element ancestor) {
      final Widget widget = ancestor.widget;
      if (widget is ListWheelScrollView ||
          widget is CupertinoPicker ||
          widget is CupertinoDatePicker ||
          widget is CupertinoTimerPicker) {
        picker = true;
        return false;
      }
      return true;
    });
    return picker;
  } on Object {
    return false;
  }
}

Rect _phaseTargetRect(WidgetTester tester, Map<String, dynamic> phase) {
  final dynamic explicit = phase['point'];
  if (explicit is Map) {
    final Offset point = _offsetFrom(explicit, Offset.zero);
    return Rect.fromLTWH(point.dx, point.dy, 0, 0);
  }
  final dynamic rawTarget = phase['target'];
  if (rawTarget is! Map) {
    throw TestFailure(
      'Action ${phase['action']} in ${phase['id']} needs target or point',
    );
  }
  final Finder finder = _requireFinder(
    tester,
    rawTarget.cast<String, dynamic>(),
    '${phase['id']} target',
  );
  return tester.getRect(_preferHitTestable(finder).first);
}

Offset _phasePoint(
  WidgetTester tester,
  Map<String, dynamic> phase, [
  Rect? knownRect,
]) {
  final dynamic explicit = phase['point'];
  if (explicit is Map) {
    return _offsetFrom(explicit, Offset.zero);
  }
  final Rect rect = knownRect ?? _phaseTargetRect(tester, phase);
  double fractionX = 0.5;
  double fractionY = 0.5;
  final dynamic anchor = phase['anchor'];
  if (anchor is String) {
    switch (anchor) {
      case 'topLeft':
        fractionX = 0;
        fractionY = 0;
        break;
      case 'topRight':
        fractionX = 1;
        fractionY = 0;
        break;
      case 'bottomLeft':
        fractionX = 0;
        fractionY = 1;
        break;
      case 'bottomRight':
        fractionX = 1;
        fractionY = 1;
        break;
      case 'leading':
        fractionX = 0.18;
        fractionY = 0.5;
        break;
      case 'trailing':
        fractionX = 0.82;
        fractionY = 0.5;
        break;
      case 'center':
        break;
      default:
        throw TestFailure('Unsupported anchor "$anchor"');
    }
  } else if (anchor is Map) {
    fractionX = (anchor['x'] as num?)?.toDouble() ?? 0.5;
    fractionY = (anchor['y'] as num?)?.toDouble() ?? 0.5;
  }
  final double dx = (phase['dx'] as num?)?.toDouble() ?? 0;
  final double dy = (phase['dy'] as num?)?.toDouble() ?? 0;
  return Offset(
    rect.left + rect.width * fractionX + dx,
    rect.top + rect.height * fractionY + dy,
  );
}

Duration _milliseconds(dynamic raw, Duration fallback) {
  if (raw is num) {
    return Duration(milliseconds: raw.round());
  }
  return fallback;
}

Offset _offsetFrom(dynamic raw, Offset fallback) {
  if (raw is Map) {
    return Offset(
      (raw['dx'] as num?)?.toDouble() ?? (raw['x'] as num?)?.toDouble() ?? 0,
      (raw['dy'] as num?)?.toDouble() ?? (raw['y'] as num?)?.toDouble() ?? 0,
    );
  }
  return fallback;
}

// ---------------------------------------------------------------------------
// Selectors
// ---------------------------------------------------------------------------

Finder _resolve(WidgetTester tester, Map<String, dynamic> spec) {
  final String? typeName = spec['type'] as String?;
  final String? key = spec['key'] as String?;
  final String? text = spec['text'] as String?;
  final String? icon = spec['icon'] as String?;
  final String? tooltip = spec['tooltip'] as String?;
  final String? ancestorType = spec['ancestor_type'] as String?;

  Finder? base;
  Finder? leaf;

  if (typeName != null) {
    base = find.byType(_type(typeName));
  } else if (key != null) {
    base = find.byKey(ValueKey<String>(key));
  }

  if (text != null) {
    leaf = find.text(text);
  } else if (icon != null) {
    leaf = find.byIcon(_icon(icon));
  } else if (tooltip != null) {
    leaf = find.byTooltip(tooltip);
  }

  Finder finder;
  if (base != null && leaf != null) {
    // "type + text" names the typed widget that contains the label (for
    // example the FilterChip featuring the text "Filter"), not the Text leaf.
    final Finder descendants = find.descendant(of: base, matching: leaf);
    final Finder ancestors = find.ancestor(of: descendants, matching: base);
    finder = ancestors.evaluate().isNotEmpty ? ancestors : descendants;
  } else if (base != null) {
    finder = base;
  } else if (leaf != null) {
    finder = leaf;
  } else {
    throw TestFailure(
      'Selector needs type/key/text/icon/tooltip: ${jsonEncode(spec)}',
    );
  }

  final dynamic within = spec['within'];
  if (within is Map) {
    final Finder scope = _resolve(tester, within.cast<String, dynamic>());
    final Finder scoped = find.descendant(of: scope, matching: finder);
    if (scoped.evaluate().isNotEmpty) {
      finder = scoped;
    } else if (scope.evaluate().isNotEmpty && finder.evaluate().isNotEmpty) {
      // Captions such as "Buttons – Variants" are siblings of the widgets
      // they label, not ancestors. Fall back to proximity: pick the candidate
      // closest below the scope anchor.
      final Rect anchorRect = tester.getRect(scope.first);
      final List<Element> candidates = finder.evaluate().toList();
      double score(Element element) {
        final Rect rect = tester.getRect(
          find.byElementPredicate((Element candidate) =>
              identical(candidate, element)),
        );
        final bool below = rect.top >= anchorRect.top - 1;
        final double gap = below
            ? (rect.top - anchorRect.bottom).abs()
            : 100000 + (anchorRect.top - rect.bottom).abs();
        return gap + (rect.center - anchorRect.center).distance * 0.001;
      }

      candidates.sort((Element a, Element b) => score(a).compareTo(score(b)));
      final Element chosen = candidates.first;
      finder = find.byElementPredicate(
        (Element candidate) => identical(candidate, chosen),
      );
    } else {
      finder = scoped;
    }
  }

  final dynamic ancestorOf = spec['ancestor_of'];
  if (ancestorOf is Map) {
    finder = find.ancestor(
      of: _resolve(tester, ancestorOf.cast<String, dynamic>()),
      matching: finder,
    );
  }

  if (ancestorType != null) {
    finder = find.ancestor(
      of: finder,
      matching: find.byType(_type(ancestorType)),
    );
  }

  // `near_text` disambiguates repeated widgets by picking the candidate
  // closest below the named caption (used by the Scrollbar scenarios).
  final String? nearText = spec['near_text'] as String?;
  if (nearText != null) {
    final Finder anchor = find.text(nearText);
    if (anchor.evaluate().isEmpty) {
      throw TestFailure('near_text anchor matched nothing: "$nearText"');
    }
    final Rect anchorRect = tester.getRect(anchor.first);
    final List<Element> candidates = finder.evaluate().toList();
    if (candidates.isEmpty) {
      throw TestFailure(
        'near_text had no candidates: ${jsonEncode(spec)}',
      );
    }
    double score(Element element) {
      final Rect rect = tester.getRect(
        find.byElementPredicate((Element candidate) =>
            identical(candidate, element)),
      );
      final bool below = rect.top >= anchorRect.top - 1;
      final double gap = below
          ? (rect.top - anchorRect.bottom).abs()
          : 100000 + (anchorRect.top - rect.bottom).abs();
      return gap + (rect.center - anchorRect.center).distance * 0.001;
    }

    candidates.sort((Element a, Element b) => score(a).compareTo(score(b)));
    final Element chosen = candidates.first;
    finder = find.byElementPredicate(
      (Element candidate) => identical(candidate, chosen),
    );
  }

  final dynamic index = spec['index'];
  if (index is num) {
    finder = finder.at(index.toInt());
  } else if (spec['last'] == true) {
    finder = finder.last;
  }
  return finder;
}

Finder _requireFinder(
  WidgetTester tester,
  Map<String, dynamic> spec,
  String context,
) {
  final Finder finder = _resolve(tester, spec);
  if (finder.evaluate().isEmpty) {
    throw TestFailure('$context matched nothing: ${jsonEncode(spec)}');
  }
  return finder;
}

/// [_resolve] that returns null instead of throwing when the selector does
/// not match anything (or names an unknown widget type/icon).
Finder? _tryResolve(WidgetTester tester, Map<String, dynamic> spec) {
  try {
    final Finder finder = _resolve(tester, spec);
    return finder.evaluate().isEmpty ? null : finder;
  } on Object {
    return null;
  }
}

/// Resolves [spec], or records a WARN in [warnings] when it is not exposed.
///
/// A null [warnings] keeps the strict behaviour: the caller gets a
/// [_requireFinder] failure.
Finder? _finderOrWarn(
  WidgetTester tester,
  Map<String, dynamic> spec,
  String context,
  List<String>? warnings,
) {
  if (warnings == null) {
    return _requireFinder(tester, spec, context);
  }
  final Finder? finder = _tryResolve(tester, spec);
  if (finder == null) {
    warnings.add('$context skipped: ${jsonEncode(spec)} is not exposed');
  }
  return finder;
}

/// Target specs of a Cupertino phase that the mounted showcase cannot resolve.
List<String> _missingTargets(
  WidgetTester tester,
  Map<String, dynamic> phase,
) {
  final List<String> missing = <String>[];

  void check(dynamic raw, String label) {
    if (raw is! Map) {
      return;
    }
    final Map<String, dynamic> spec = raw.cast<String, dynamic>();
    if (_tryResolve(tester, spec) == null) {
      missing.add('$label ${jsonEncode(spec)}');
    }
  }

  check(phase['target'], 'target');
  final dynamic expectations = phase['expect'];
  if (expectations is List) {
    for (final dynamic raw in expectations) {
      if (raw is Map) {
        check(raw['target'], 'expect.target');
        check(raw['within'], 'expect.within');
      }
    }
  }
  return missing;
}

Type _type(String name) {
  final Type? type = _kTypes[name];
  if (type == null) {
    throw TestFailure(
      'Unknown widget type "$name". Known: ${_kTypes.keys.join(', ')}',
    );
  }
  return type;
}

IconData _icon(String name) {
  final IconData? icon = _kIcons[name];
  if (icon == null) {
    throw TestFailure(
      'Unknown icon "$name". Known: ${_kIcons.keys.join(', ')}',
    );
  }
  return icon;
}

// ---------------------------------------------------------------------------
// Probes and expectations
// ---------------------------------------------------------------------------

_ExpectationOutcome _evaluateExpectations({
  required WidgetTester tester,
  required String phaseId,
  required List<dynamic> rawExpectations,
}) {
  final List<Map<String, dynamic>> entries = <Map<String, dynamic>>[];
  final List<String> failures = <String>[];

  for (final dynamic raw in rawExpectations) {
    final Map<String, dynamic> expectation =
        (raw as Map<dynamic, dynamic>).cast<String, dynamic>();
    final String probe = (expectation['probe'] as String?) ?? 'property';
    final String label =
        (expectation['callback'] as String?) ??
        (expectation['check'] as String?) ??
        probe;
    final dynamic args = expectation['args'];

    dynamic actual;
    String? error;
    try {
      actual = _readProbe(tester, probe, expectation);
    } on Object catch (caught) {
      error = '$caught';
    }

    final dynamic normalized = error == null ? _normalize(actual) : null;
    bool passed = false;
    if (error == null) {
      try {
        passed = _matches(expectation, actual, normalized);
      } on Object catch (caught) {
        error = '$caught';
      }
    }

    final String expected = _expectedText(expectation);
    final String callbackText = args == null ? '' : ' args=${jsonEncode(args)}';
    final String line = error == null
        ? '[${passed ? 'PASS' : 'FAIL'}] $phaseId $label$callbackText '
              '-> ${jsonEncode(normalized)} (expected $expected)'
        : '[FAIL] $phaseId $label$callbackText -> error: $error';
    debugPrint('[parity] $line');

    if (!passed) {
      failures.add(line);
    }
    entries.add(<String, dynamic>{
      'label': label,
      'callback': expectation['callback'],
      'args': args,
      'probe': probe,
      'actual': normalized,
      'expected': expected,
      'passed': passed,
      'error': error,
    });
  }

  return _ExpectationOutcome(entries, failures);
}

dynamic _readProbe(
  WidgetTester tester,
  String probe,
  Map<String, dynamic> expectation,
) {
  switch (probe) {
    case 'property':
      final dynamic rawTarget = expectation['target'];
      if (rawTarget is! Map) {
        throw TestFailure('property probe needs a target');
      }
      final Finder finder = _requireFinder(
        tester,
        rawTarget.cast<String, dynamic>(),
        'property probe',
      );
      final String path = expectation['property'] as String? ?? '';
      if (path.isEmpty) {
        throw TestFailure('property probe needs a property path');
      }
      return _readProperty(tester, finder, path);
    case 'textCount':
      Finder textFinder = find.text(expectation['text'] as String);
      final dynamic textWithin = expectation['within'];
      if (textWithin is Map) {
        textFinder = find.descendant(
          of: _requireFinder(
            tester,
            textWithin.cast<String, dynamic>(),
            'textCount within',
          ),
          matching: textFinder,
        );
      }
      final bool hitTestableOnly =
          expectation['hit_testable'] == true ||
          expectation['visible_only'] == true;
      return hitTestableOnly
          ? textFinder.hitTestable().evaluate().length
          : textFinder.evaluate().length;
    case 'typeCount':
      Finder typeFinder = find.byType(_type(expectation['type'] as String));
      final dynamic typeWithin = expectation['within'];
      if (typeWithin is Map) {
        typeFinder = find.descendant(
          of: _requireFinder(
            tester,
            typeWithin.cast<String, dynamic>(),
            'typeCount within',
          ),
          matching: typeFinder,
        );
      }
      if (expectation['hit_testable'] == true ||
          expectation['visible_only'] == true) {
        typeFinder = typeFinder.hitTestable();
      }
      return typeFinder.evaluate().length;
    case 'scrollOffset':
      final dynamic rawTarget = expectation['target'];
      if (rawTarget is Map) {
        final Finder finder = _requireFinder(
          tester,
          rawTarget.cast<String, dynamic>(),
          'scrollOffset target',
        );
        final Widget widget = tester.widget(finder.first);
        if (widget is SingleChildScrollView) {
          return widget.controller?.position.pixels ?? 0.0;
        }
        final Finder scrollable = find
            .descendant(
              of: finder.first,
              matching: find.byType(Scrollable),
            )
            .first;
        return tester.state<ScrollableState>(scrollable).position.pixels;
      }
      // Prefer the scrollable that actually moved during the last wheel/drag.
      final Element? tracked = _lastScrolledElement;
      if (tracked != null && tracked.mounted) {
        try {
          final Finder trackedFinder = _elementFinder(tracked);
          if (trackedFinder.evaluate().isNotEmpty) {
            return tester
                .state<ScrollableState>(trackedFinder)
                .position
                .pixels;
          }
        } on Object {
          // Fall through to the pointer-position heuristic.
        }
      }
      // Resolve the scrollable under the last pointer position. This is the
      // one that received the wheel/drag event; picking the first
      // SingleChildScrollView would measure the gallery root instead of an
      // inner Scrollbar/ListView stage.
      final List<(Rect, Finder)> hits = <(Rect, Finder)>[];
      final Finder scrollables = find.byType(Scrollable);
      for (final Element element in scrollables.evaluate()) {
        final Finder candidate = find.byElementPredicate(
          (Element other) => identical(other, element),
        );
        final Rect rect = tester.getRect(candidate);
        if (rect.contains(_lastPointerPosition)) {
          hits.add((rect, candidate));
        }
      }
      if (hits.isNotEmpty) {
        hits.sort(((Rect, Finder) a, (Rect, Finder) b) =>
            (a.$1.width * a.$1.height).compareTo(b.$1.width * b.$1.height));
        return tester.state<ScrollableState>(hits.first.$2).position.pixels;
      }
      final Finder firstScrollable = find.byType(Scrollable);
      if (firstScrollable.evaluate().isNotEmpty) {
        return tester
            .state<ScrollableState>(firstScrollable.first)
            .position
            .pixels;
      }
      return 0.0;
    default:
      throw TestFailure('Unknown probe "$probe"');
  }
}

final Object _kMissingProperty = Object();

Finder _elementFinder(Element element) => find.byElementPredicate(
  (Element candidate) => identical(candidate, element),
);

List<Element> _childElements(Element element) {
  final List<Element> children = <Element>[];
  element.visitChildren((Element child) {
    children.add(child);
  });
  return children;
}

/// Reads a property from the selected widget. Scenario selectors frequently
/// point at the visible label while the property lives on the enclosing widget
/// (Text inside a FilterChip, tooltip label inside an IconButton, keyed
/// subtree above a Stepper/CarouselView), so the direct hit is followed by a
/// breadth-first descendant and then an ancestor fallback.
dynamic _readProperty(WidgetTester tester, Finder finder, String path) {
  final List<Element> elements = finder.evaluate().toList();
  if (elements.isEmpty) {
    throw TestFailure('property probe matched nothing: $path');
  }
  for (final Element element in elements) {
    final dynamic value = _tryReadProperty(tester, element, path);
    if (!identical(value, _kMissingProperty)) {
      return value;
    }
  }
  for (final Element root in elements) {
    final List<Element> queue = _childElements(root);
    while (queue.isNotEmpty) {
      final Element element = queue.removeAt(0);
      final dynamic value = _tryReadProperty(tester, element, path);
      if (!identical(value, _kMissingProperty)) {
        return value;
      }
      queue.addAll(_childElements(element));
    }
  }
  for (final Element element in elements) {
    final List<Element> ancestors = <Element>[];
    element.visitAncestorElements((Element ancestor) {
      ancestors.add(ancestor);
      return true;
    });
    for (final Element ancestor in ancestors) {
      final dynamic value = _tryReadProperty(tester, ancestor, path);
      if (!identical(value, _kMissingProperty)) {
        return value;
      }
    }
  }
  throw TestFailure(
    'Unsupported property "$path" on ${elements.first.widget.runtimeType}',
  );
}

dynamic _tryReadProperty(
  WidgetTester tester,
  Element element,
  String path,
) {
  final Widget widget = element.widget;
  try {
    if (path == 'controller.index' && widget is TabBar) {
      return DefaultTabController.of(element).index;
    }
    if (path == 'text' && widget is DropdownMenu<String>) {
      final Finder field = find.descendant(
        of: _elementFinder(element),
        matching: find.byType(TextField),
      );
      if (field.evaluate().isEmpty) {
        return _kMissingProperty;
      }
      return tester.widget<TextField>(field.first).controller?.text ?? '';
    }
    final int dot = path.indexOf('.');
    final String head = dot < 0 ? path : path.substring(0, dot);
    final String tail = dot < 0 ? '' : path.substring(dot + 1);
    if (head == 'cursor' && widget is MouseRegion) {
      // Report the effective cursor under the tracked pointer: the region's
      // configured cursor while hovering, the platform basic cursor outside.
      final Rect rect = tester.getRect(_elementFinder(element));
      if (!rect.contains(_lastPointerPosition)) {
        return SystemMouseCursors.basic;
      }
      return widget.cursor;
    }
    final dynamic value = _rootProperty(widget, head);
    return tail.isEmpty ? value : _descend(value, tail);
  } on TestFailure {
    return _kMissingProperty;
  }
}

dynamic _rootProperty(Widget widget, String name) {
  if (widget is NavigationBar) {
    return switch (name) {
      'selectedIndex' => widget.selectedIndex,
      'labelBehavior' => widget.labelBehavior,
      'animationDuration' => widget.animationDuration,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is NavigationDrawer) {
    return switch (name) {
      'selectedIndex' => widget.selectedIndex,
      'elevation' => widget.elevation,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is TabBar) {
    return switch (name) {
      'isScrollable' => widget.isScrollable,
      'tabAlignment' => widget.tabAlignment,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is Checkbox) {
    return switch (name) {
      'value' => widget.value,
      'tristate' => widget.tristate,
      'isError' => widget.isError,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is Switch) {
    return switch (name) {
      'value' => widget.value,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is RadioGroup<int>) {
    return switch (name) {
      'groupValue' => widget.groupValue,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is Radio<int>) {
    return switch (name) {
      'value' => widget.value,
      'enabled' => widget.enabled,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is Slider) {
    return switch (name) {
      'value' => widget.value,
      'min' => widget.min,
      'max' => widget.max,
      'divisions' => widget.divisions,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is RangeSlider) {
    return switch (name) {
      'values' => widget.values,
      'min' => widget.min,
      'max' => widget.max,
      'divisions' => widget.divisions,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is FilterChip) {
    return switch (name) {
      'selected' => widget.selected,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is SegmentedButton<int>) {
    return switch (name) {
      'selected' => widget.selected,
      'multiSelectionEnabled' => widget.multiSelectionEnabled,
      'onSelectionChanged' => widget.onSelectionChanged == null ? null : true,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is DropdownMenu<String>) {
    if (name == 'enabled') {
      return widget.enabled;
    }
    return _unsupported(widget, name);
  }
  if (widget is CalendarDatePicker) {
    return switch (name) {
      'initialDate' => widget.initialDate,
      'firstDate' => widget.firstDate,
      'lastDate' => widget.lastDate,
      'currentDate' => widget.currentDate,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is TextField) {
    return switch (name) {
      'controller' => widget.controller,
      'focusNode' => widget.focusNode,
      'readOnly' => widget.readOnly,
      'enabled' => widget.enabled,
      'maxLength' => widget.maxLength,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is SearchBar) {
    return switch (name) {
      'controller' => widget.controller,
      'focusNode' => widget.focusNode,
      'hintText' => widget.hintText,
      'enabled' => widget.enabled,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is Tooltip) {
    return switch (name) {
      'message' => widget.message,
      'triggerMode' => widget.triggerMode,
      'waitDuration' => widget.waitDuration,
      'showDuration' => widget.showDuration,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is NavigationIndicator) {
    return switch (name) {
      'animation' => widget.animation,
      'color' => widget.color,
      'width' => widget.width,
      'height' => widget.height,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is FloatingActionButton) {
    return switch (name) {
      'tooltip' => widget.tooltip,
      'elevation' => widget.elevation,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is IconButton) {
    return switch (name) {
      'tooltip' => widget.tooltip,
      'enabled' => widget.onPressed != null,
      'isSelected' => widget.isSelected,
      'onPressed' => widget.onPressed == null ? null : true,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is ElevatedButton) {
    return switch (name) {
      'enabled' => widget.onPressed != null,
      'onPressed' => widget.onPressed == null ? null : true,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is TextButton) {
    return switch (name) {
      'enabled' => widget.onPressed != null,
      'onPressed' => widget.onPressed == null ? null : true,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is Scrollbar) {
    return switch (name) {
      'thumbVisibility' => widget.thumbVisibility,
      'trackVisibility' => widget.trackVisibility,
      'controller' => widget.controller,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is Stepper) {
    return switch (name) {
      'currentStep' => widget.currentStep,
      'type' => widget.type,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is CarouselView) {
    return switch (name) {
      'itemSnapping' => widget.itemSnapping,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is DataTable) {
    return switch (name) {
      'sortColumnIndex' => widget.sortColumnIndex,
      'sortAscending' => widget.sortAscending,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is MouseRegion) {
    return switch (name) {
      'cursor' => widget.cursor,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is MenuItemButton) {
    return switch (name) {
      'enabled' => widget.onPressed != null,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is SnackBar) {
    return switch (name) {
      'behavior' => widget.behavior,
      'elevation' => widget.elevation,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is RefreshProgressIndicator) {
    return switch (name) {
      'value' => widget.value,
      _ => _unsupported(widget, name),
    };
  }
  // Cupertino showcase widgets (lib/sections/cupertino.dart).
  if (widget is CupertinoSwitch) {
    return switch (name) {
      'value' => widget.value,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is CupertinoSlider) {
    return switch (name) {
      'value' => widget.value,
      'min' => widget.min,
      'max' => widget.max,
      'divisions' => widget.divisions,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is CupertinoSegmentedControl) {
    return switch (name) {
      'groupValue' => widget.groupValue,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is CupertinoSlidingSegmentedControl) {
    return switch (name) {
      'groupValue' => widget.groupValue,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is CupertinoTabBar) {
    return switch (name) {
      'currentIndex' => widget.currentIndex,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is CupertinoScrollbar) {
    return switch (name) {
      'controller' => widget.controller,
      'thumbVisibility' => widget.thumbVisibility,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is CupertinoTextField) {
    return switch (name) {
      'controller' => widget.controller,
      'focusNode' => widget.focusNode,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is CupertinoSearchTextField) {
    return switch (name) {
      'controller' => widget.controller,
      'focusNode' => widget.focusNode,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is EditableText) {
    return switch (name) {
      'controller' => widget.controller,
      'focusNode' => widget.focusNode,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is Icon) {
    return switch (name) {
      'icon' => widget.icon,
      'color' => widget.color,
      'size' => widget.size,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is Container) {
    final Decoration? decoration = widget.decoration;
    return switch (name) {
      'color' => decoration is BoxDecoration ? decoration.color : null,
      'constraints' => widget.constraints,
      _ => _unsupported(widget, name),
    };
  }
  if (widget is Text) {
    return switch (name) {
      'data' => widget.data,
      _ => _unsupported(widget, name),
    };
  }
  throw TestFailure('Unsupported widget for property "$name": ${widget.runtimeType}');
}

Never _unsupported(Widget widget, String name) {
  throw TestFailure(
    'Unsupported property "$name" on ${widget.runtimeType}',
  );
}

dynamic _descend(dynamic value, String path) {
  if (path.isEmpty) {
    return value;
  }
  final int dot = path.indexOf('.');
  final String head = dot < 0 ? path : path.substring(0, dot);
  final String rest = dot < 0 ? '' : path.substring(dot + 1);

  dynamic next;
  if (value is RangeValues) {
    next = switch (head) {
      'start' => value.start,
      'end' => value.end,
      _ => throw TestFailure('Unsupported RangeValues member "$head"'),
    };
  } else if (value is DateTime) {
    next = switch (head) {
      'year' => value.year,
      'month' => value.month,
      'day' => value.day,
      'hour' => value.hour,
      'minute' => value.minute,
      _ => throw TestFailure('Unsupported DateTime member "$head"'),
    };
  } else if (value is TextEditingController) {
    next = switch (head) {
      'text' => value.text,
      _ => throw TestFailure('Unsupported controller member "$head"'),
    };
  } else if (value is FocusNode) {
    next = switch (head) {
      'hasFocus' => value.hasFocus,
      _ => throw TestFailure('Unsupported FocusNode member "$head"'),
    };
  } else if (value is ScrollController) {
    next = switch (head) {
      'offset' => value.offset,
      'hasClients' => value.hasClients,
      _ => throw TestFailure('Unsupported ScrollController member "$head"'),
    };
  } else if (value is Animation<double>) {
    next = switch (head) {
      'value' => value.value,
      _ => throw TestFailure('Unsupported Animation member "$head"'),
    };
  } else {
    throw TestFailure(
      'Cannot read ".$head" from ${value.runtimeType}',
    );
  }
  return rest.isEmpty ? next : _descend(next, rest);
}

bool _matches(
  Map<String, dynamic> expectation,
  dynamic raw,
  dynamic normalized,
) {
  if (expectation.containsKey('equals_color')) {
    final Color expected = _colorToken(expectation['equals_color'] as String);
    return raw is Color && raw.toARGB32() == expected.toARGB32();
  }
  if (expectation.containsKey('equals')) {
    return _deepEquals(normalized, _normalize(expectation['equals']));
  }
  if (expectation.containsKey('not_equals')) {
    return !_deepEquals(normalized, _normalize(expectation['not_equals']));
  }
  if (expectation.containsKey('greater_than')) {
    return _asNumber(normalized) > _asNumber(expectation['greater_than']);
  }
  if (expectation.containsKey('greater_or_equal')) {
    return _asNumber(normalized) >=
        _asNumber(expectation['greater_or_equal']);
  }
  if (expectation.containsKey('less_than')) {
    return _asNumber(normalized) < _asNumber(expectation['less_than']);
  }
  if (expectation.containsKey('less_or_equal')) {
    return _asNumber(normalized) <= _asNumber(expectation['less_or_equal']);
  }
  if (expectation.containsKey('approximately')) {
    final double expected = _asNumber(expectation['approximately']);
    final double tolerance =
        (expectation['tolerance'] as num?)?.toDouble() ?? 0.5;
    return (_asNumber(normalized) - expected).abs() <= tolerance;
  }
  if (expectation.containsKey('one_of')) {
    final List<dynamic> options = expectation['one_of'] as List<dynamic>;
    return options.any(
      (dynamic option) => _deepEquals(normalized, _normalize(option)),
    );
  }
  throw TestFailure(
    'Expectation has no comparison operator: ${jsonEncode(expectation)}',
  );
}

double _asNumber(dynamic value) {
  if (value is num) {
    return value.toDouble();
  }
  throw TestFailure('Expected a number, got ${value.runtimeType}: $value');
}

bool _deepEquals(dynamic a, dynamic b) {
  if (a is List && b is List) {
    if (a.length != b.length) {
      return false;
    }
    for (var index = 0; index < a.length; index++) {
      if (!_deepEquals(a[index], b[index])) {
        return false;
      }
    }
    return true;
  }
  if (a is Map && b is Map) {
    if (a.length != b.length) {
      return false;
    }
    for (final dynamic key in a.keys) {
      if (!b.containsKey(key) || !_deepEquals(a[key], b[key])) {
        return false;
      }
    }
    return true;
  }
  return a == b;
}

dynamic _normalize(dynamic value) {
  if (value == null || value is num || value is bool || value is String) {
    return value;
  }
  if (value is Color) {
    return '#${value.toARGB32().toRadixString(16).padLeft(8, '0').toUpperCase()}';
  }
  if (value is DateTime) {
    String two(int part) => part.toString().padLeft(2, '0');
    return '${value.year.toString().padLeft(4, '0')}-'
        '${two(value.month)}-${two(value.day)}';
  }
  if (value is Duration) {
    return value.inMilliseconds;
  }
  if (value is IconData) {
    return 'IconData(0x${value.codePoint.toRadixString(16)})';
  }
  if (value is MouseCursor) {
    final String description = value.debugDescription;
    final Match? match = RegExp(
      r'SystemMouseCursor\(([a-zA-Z0-9_]+)\)',
    ).firstMatch(description);
    if (match != null) {
      return 'SystemMouseCursors.${match.group(1)}';
    }
    return description;
  }
  if (value is RangeValues) {
    return <double>[value.start, value.end];
  }
  if (value is Set) {
    final List<dynamic> list = <dynamic>[
      for (final dynamic item in value) _normalize(item),
    ];
    list.sort((dynamic a, dynamic b) => '$a'.compareTo('$b'));
    return list;
  }
  if (value is Iterable) {
    return <dynamic>[for (final dynamic item in value) _normalize(item)];
  }
  if (value is Map) {
    return <String, dynamic>{
      for (final MapEntry<dynamic, dynamic> entry in value.entries)
        '${entry.key}': _normalize(entry.value),
    };
  }
  if (value is Enum) {
    return value.name;
  }
  if (value is Type) {
    return value.toString();
  }
  if (value is RenderObject) {
    return value.runtimeType.toString();
  }
  return value.toString();
}

String _expectedText(Map<String, dynamic> expectation) {
  for (final String key in <String>[
    'equals',
    'equals_color',
    'not_equals',
    'greater_than',
    'greater_or_equal',
    'less_than',
    'less_or_equal',
    'approximately',
    'one_of',
  ]) {
    if (expectation.containsKey(key)) {
      return '$key ${jsonEncode(expectation[key])}';
    }
  }
  return '<no comparison>';
}

Color _colorToken(String token) {
  if (token.startsWith('#')) {
    final String hex = token.substring(1);
    return Color(
      int.parse(
        hex.length == 6 ? 'FF$hex' : hex,
        radix: 16,
      ),
    );
  }
  final ColorScheme scheme = ColorScheme.fromSeed(seedColor: kSeeds[0]);
  return switch (token) {
    'transparent' => Colors.transparent,
    'primary' => scheme.primary,
    'onPrimary' => scheme.onPrimary,
    'primaryContainer' => scheme.primaryContainer,
    'onPrimaryContainer' => scheme.onPrimaryContainer,
    'secondaryContainer' => scheme.secondaryContainer,
    'onSecondaryContainer' => scheme.onSecondaryContainer,
    'surface' => scheme.surface,
    'surfaceContainer' => scheme.surfaceContainer,
    'surfaceContainerLow' => scheme.surfaceContainerLow,
    'surfaceContainerHigh' => scheme.surfaceContainerHigh,
    'onSurface' => scheme.onSurface,
    'onSurfaceVariant' => scheme.onSurfaceVariant,
    'outline' => scheme.outline,
    'outlineVariant' => scheme.outlineVariant,
    _ => throw TestFailure('Unknown colour token "$token"'),
  };
}

// ---------------------------------------------------------------------------
// Pixel ROIs
// ---------------------------------------------------------------------------

List<Map<String, dynamic>> _measureRois({
  required WidgetTester tester,
  required dynamic rawRois,
  required String phaseId,
}) {
  if (rawRois is! List<dynamic>) {
    return const <Map<String, dynamic>>[];
  }
  final Rect screen = Offset.zero &
      (tester.view.physicalSize / tester.view.devicePixelRatio);
  final List<Map<String, dynamic>> measured = <Map<String, dynamic>>[];
  for (var index = 0; index < rawRois.length; index++) {
    final Map<String, dynamic> roi =
        (rawRois[index] as Map<dynamic, dynamic>).cast<String, dynamic>();
    final String id = (roi['id'] as String?) ?? 'roi_$index';
    Rect? rect;

    final dynamic rawRect = roi['rect'];
    if (rawRect is Map) {
      rect = Rect.fromLTWH(
        (rawRect['x'] as num?)?.toDouble() ?? 0,
        (rawRect['y'] as num?)?.toDouble() ?? 0,
        (rawRect['width'] as num?)?.toDouble() ?? 0,
        (rawRect['height'] as num?)?.toDouble() ?? 0,
      );
    } else {
      final dynamic rawTarget = roi['target'];
      if (rawTarget is Map) {
        try {
          final Finder finder = _requireFinder(
            tester,
            rawTarget.cast<String, dynamic>(),
            'ROI $id',
          );
          final double pad = (roi['pad'] as num?)?.toDouble() ?? 0;
          rect = tester.getRect(_preferHitTestable(finder).first).inflate(pad);
        } on Object catch (error) {
          measured.add(<String, dynamic>{
            'id': id,
            'phase': phaseId,
            'png': '${_slug(phaseId)}.png',
            'note': roi['note'] ?? '',
            'error': '$error',
          });
          continue;
        }
      }
    }

    if (rect == null) {
      measured.add(<String, dynamic>{
        'id': id,
        'phase': phaseId,
        'png': '${_slug(phaseId)}.png',
        'note': roi['note'] ?? '',
        'error': 'ROI has neither rect nor target',
      });
      continue;
    }

    final Rect clipped = rect.intersect(screen);
    measured.add(<String, dynamic>{
      'id': id,
      'phase': phaseId,
      'png': '${_slug(phaseId)}.png',
      'note': roi['note'] ?? '',
      'rect': <String, dynamic>{
        'x': _round(clipped.left),
        'y': _round(clipped.top),
        'width': _round(clipped.width),
        'height': _round(clipped.height),
      },
      'inside_viewport': !clipped.isEmpty,
      'was_clipped': clipped != rect,
    });
  }
  return measured;
}

double _round(double value) => (value * 1000).round() / 1000;

// ---------------------------------------------------------------------------
// PNG capture
// ---------------------------------------------------------------------------

Future<void> _capturePng(
  WidgetTester tester,
  Directory directory,
  String name,
) async {
  await tester.pump();
  final Element root = tester.element(find.byType(MaterialApp).first);
  final ui.Image image = (await tester.runAsync(() => captureImage(root)))!;
  try {
    final ByteData? data = await tester.runAsync<ByteData?>(
      () => image.toByteData(format: ui.ImageByteFormat.png),
    );
    if (data == null) {
      throw TestFailure('Could not encode $name.png');
    }
    final File file = File('${directory.path}/$name.png');
    file.writeAsBytesSync(
      data.buffer.asUint8List(data.offsetInBytes, data.lengthInBytes),
      flush: true,
    );
    debugPrint('[parity] wrote ${file.path}');
  } finally {
    image.dispose();
  }
}

String _slug(String value) {
  final String slug = value
      .toLowerCase()
      .replaceAll(RegExp(r'[^a-z0-9]+'), '_')
      .replaceAll(RegExp(r'^_+|_+$'), '');
  return slug.isEmpty ? 'phase' : slug;
}
