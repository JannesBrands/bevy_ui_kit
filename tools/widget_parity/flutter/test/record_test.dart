// Renders every case of `../cases.json` and writes
// `<out>/reference/<case>/<shot>.png`, and every deliberate mistake as
// `<out>/faults/<case>/<shot>/<fault>.png`.
//
//   flutter test test/record_test.dart
//
// `WIDGET_PARITY_OUT` changes the output directory (default `..`).
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:cupertino_ui/cupertino_ui.dart';
import 'package:material_ui/material_ui.dart';
import 'package:widget_parity/cases.dart';
import 'package:widget_parity/cupertino_cases.dart';
import 'package:widget_parity/cupertino_faults.dart';
import 'package:widget_parity/faults.dart';

const double _inset = 24;
const Duration _frame = Duration(milliseconds: 10);
final GlobalKey _canvas = GlobalKey();

void main() {
  final Directory out = Directory(
    Platform.environment['WIDGET_PARITY_OUT'] ?? '..',
  );
  final List<dynamic> cases =
      (jsonDecode(File('../cases.json').readAsStringSync())
              as Map<String, dynamic>)['cases']
          as List<dynamic>;

  setUpAll(() async {
    // Cupertino's default text styles ask for `CupertinoSystemText`
    // and `CupertinoSystemDisplay` (`cupertino/text_theme.dart`); the
    // kit side loads the same Inter file for both names, so register
    // the same file under them here.
    for (final String family in <String>[
      'Inter',
      'Roboto',
      'CupertinoSystemText',
      'CupertinoSystemDisplay',
    ]) {
      await (FontLoader(family)..addFont(
            Future<ByteData>.value(
              ByteData.sublistView(
                File(
                  '../../md3_gallery_flutter/assets/fonts/Inter-Variable.ttf',
                ).readAsBytesSync(),
              ),
            ),
          ))
          .load();
    }
    await (FontLoader(
      'MaterialIcons',
    )..addFont(rootBundle.load('fonts/MaterialIcons-Regular.otf'))).load();
    // Cupertino icons ask for the `CupertinoIcons` family (with the
    // `cupertino_icons` package prefix on `IconData`s); load the same
    // font file the kit side loads from the repo assets.
    for (final String family in <String>[
      'CupertinoIcons',
      'packages/cupertino_icons/CupertinoIcons',
    ]) {
      await (FontLoader(family)..addFont(
            Future<ByteData>.value(
              ByteData.sublistView(
                File('../../../assets/fonts/CupertinoIcons.ttf')
                    .readAsBytesSync(),
              ),
            ),
          ))
          .load();
    }
  });

  final Map<String, Fault> allFaults = <String, Fault>{
    ...faults,
    ...cupertinoFaults,
  };
  final Map<String, WidgetBuilder> allCases = <String, WidgetBuilder>{
    ...widgetCases,
    ...cupertinoCases,
  };

  String systemOf(Map<String, dynamic> spec) =>
      spec['system'] as String? ?? 'material';

  TargetPlatform platformOf(String system) => switch (system) {
    'cupertino' => TargetPlatform.iOS,
    'material' => TargetPlatform.android,
    _ => fail('unknown design system $system'),
  };

  String widgetOf(Map<String, dynamic> spec) =>
      spec['widget'] as String? ?? spec['id'] as String;

  test('cases.json and cases.dart name the same widgets', () {
    expect(<String>{
      for (final dynamic entry in cases)
        widgetOf(entry as Map<String, dynamic>),
    }, allCases.keys.toSet());
  });

  for (final dynamic entry in cases) {
    final Map<String, dynamic> spec = entry as Map<String, dynamic>;
    final String id = spec['id'] as String;
    _testCase(
      id,
      platformOf(systemOf(spec)),
      (WidgetTester tester) => _record(
        tester,
        spec,
        allCases[widgetOf(spec)]!,
        systemOf(spec),
        Directory('${out.path}/reference/$id'),
      ),
    );
  }

  for (final MapEntry<String, Fault> fault in allFaults.entries) {
    final String caseId = fault.value.caseId;
    _testCase(
      'fault ${fault.key}',
      platformOf(fault.value.system),
      (WidgetTester tester) => _record(
        tester,
        <String, dynamic>{
          // The size and appearance of the case, without its steps.
          ...cases.cast<Map<String, dynamic>>().firstWhere(
            (Map<String, dynamic> entry) => entry['id'] == caseId,
          ),
          'steps': <Map<String, dynamic>>[
            <String, dynamic>{'shot': fault.key},
          ],
        },
        fault.value.build,
        fault.value.system,
        Directory('${out.path}/faults/$caseId/${fault.value.shot}'),
      ),
    );
  }

  tearDownAll(() {
    for (final MapEntry<String, Fault> fault in allFaults.entries) {
      _expectVisible(out, fault.key, fault.value);
    }
  });
}

/// A mistake that draws the same picture as the reference proves nothing.
void _expectVisible(Directory out, String name, Fault fault) {
  Uint8List read(String path) =>
      File('${out.path}/$path.png').readAsBytesSync();
  expect(
    listEquals(
      read('faults/${fault.caseId}/${fault.shot}/$name'),
      read('reference/${fault.caseId}/${fault.shot}'),
    ),
    isFalse,
    reason: '$name does not change the picture',
  );
}

void _testCase(
  String name,
  TargetPlatform platform,
  Future<void> Function(WidgetTester) body,
) {
  testWidgets(name, (WidgetTester tester) async {
    // Tests paint shadows as solid black outlines by default.
    debugDisableShadows = false;
    // On Android the focus highlight mode starts in touch mode and mouse
    // events never switch it, which suppresses hover highlights that a
    // desktop widget would show. Force the traditional strategy so the
    // recorded mouse hover matches a real desktop/web app.
    final FocusHighlightStrategy previousStrategy =
        FocusManager.instance.highlightStrategy;
    FocusManager.instance.highlightStrategy =
        FocusHighlightStrategy.alwaysTraditional;
    addTearDown(() {
      FocusManager.instance.highlightStrategy = previousStrategy;
    });
    await body(tester);
    debugDisableShadows = true;
  }, variant: TargetPlatformVariant.only(platform));
}

Future<void> _record(
  WidgetTester tester,
  Map<String, dynamic> spec,
  WidgetBuilder build,
  String system,
  Directory out,
) async {
  final List<dynamic> size = spec['size'] as List<dynamic>;
  final Size canvas = Size(
    (size[0] as num).toDouble(),
    (size[1] as num).toDouble(),
  );
  final double ratio = (spec['dpr'] as num? ?? 2).toDouble();
  final Brightness brightness = spec['brightness'] == 'dark'
      ? Brightness.dark
      : Brightness.light;
  tester.view.devicePixelRatio = ratio;
  tester.view.physicalSize = canvas * ratio;
  addTearDown(tester.view.reset);

  // Same canvas rules on both systems; only the stock app (and with
  // it the default theme and the page background) differs. The
  // Cupertino page background is the theme's scaffold colour
  // (`systemBackground` by default, `cupertino/theme.dart:33`).
  final Widget padded = Padding(
    padding: const EdgeInsets.all(_inset),
    child: Align(
      alignment: Alignment.topLeft,
      child: Builder(builder: build),
    ),
  );
  final Widget directed = spec['direction'] == 'rtl'
      ? Directionality(textDirection: TextDirection.rtl, child: padded)
      : padded;
  await tester.pumpWidget(
    RepaintBoundary(
      key: _canvas,
      child: switch (system) {
        'cupertino' => CupertinoApp(
          debugShowCheckedModeBanner: false,
          theme: brightness == Brightness.dark
              ? const CupertinoThemeData(brightness: Brightness.dark)
              : null,
          home: CupertinoPageScaffold(child: directed),
        ),
        'material' => MaterialApp(
          debugShowCheckedModeBanner: false,
          // Most cases use a scheme generated from this seed; a
          // `baseline` case keeps Flutter's default scheme.
          theme: ThemeData(
            fontFamily: 'Inter',
            brightness: brightness,
            colorSchemeSeed: spec['theme'] == 'baseline'
                ? null
                : const Color(0xFF6750A4),
          ),
          home: Scaffold(body: directed),
        ),
        _ => fail('unknown design system $system'),
      },
    ),
  );
  await tester.pump(const Duration(seconds: 1));

  TestGesture? mouse;
  TestGesture? touch;
  for (final dynamic raw in spec['steps'] as List<dynamic>) {
    final MapEntry<String, dynamic> step =
        (raw as Map<String, dynamic>).entries.single;
    Offset point() {
      final List<dynamic> at = step.value as List<dynamic>;
      return Offset((at[0] as num).toDouble(), (at[1] as num).toDouble());
    }

    switch (step.key) {
      case 'move':
        if (mouse == null) {
          mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
          await mouse.addPointer(location: point());
          addTearDown(mouse.removePointer);
        }
        await mouse.moveTo(point());
      case 'down':
        await mouse!.down(point());
      case 'up':
        await mouse!.up();
      case 'touch_down':
        touch = await tester.startGesture(point());
      case 'touch_move':
        await touch!.moveTo(point());
      case 'touch_up':
        await touch!.up();
      case 'key':
        await tester.sendKeyEvent(
          <String, LogicalKeyboardKey>{
            'Tab': LogicalKeyboardKey.tab,
            'Enter': LogicalKeyboardKey.enter,
            'Space': LogicalKeyboardKey.space,
            'ArrowLeft': LogicalKeyboardKey.arrowLeft,
            'ArrowRight': LogicalKeyboardKey.arrowRight,
            'ArrowUp': LogicalKeyboardKey.arrowUp,
            'ArrowDown': LogicalKeyboardKey.arrowDown,
          }[step.value]!,
        );
      case 'type':
        tester.testTextInput.enterText(step.value as String);
      case 'wait':
        break;
      case 'shot':
        await _write(tester, File('${out.path}/${step.value}.png'), ratio);
        continue;
      default:
        fail('unknown step ${step.key}');
    }
    // One frame handles the event itself; `wait` then runs at 100 Hz.
    await tester.pump();
    if (step.key == 'wait') {
      for (int ms = 0; ms < (step.value as int); ms += _frame.inMilliseconds) {
        await tester.pump(_frame);
      }
    }
  }
}

Future<void> _write(WidgetTester tester, File file, double ratio) async {
  final RenderRepaintBoundary boundary =
      _canvas.currentContext!.findRenderObject()! as RenderRepaintBoundary;
  await tester.runAsync(() async {
    final ui.Image image = await boundary.toImage(pixelRatio: ratio);
    final ByteData? png = await image.toByteData(
      format: ui.ImageByteFormat.png,
    );
    image.dispose();
    file.parent.createSync(recursive: true);
    file.writeAsBytesSync(png!.buffer.asUint8List());
  });
}
