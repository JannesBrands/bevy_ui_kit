// Runtime interaction tests for the Cupertino showcase sections.
//
// The gallery renders the real Cupertino widgets from
// `package:flutter/cupertino.dart`; the helpers mirror the other interaction
// tests: one gallery pump per test, time only advances through
// `tester.pump(Duration)`, no `pumpAndSettle`, and all helpers stay inside this
// file.

import 'package:flutter/cupertino.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:md3_gallery_flutter/main.dart';

/// Fixed logical gallery viewport used by the reference captures.
const Size _galleryViewport = Size(1280, 900);

/// Pumps the gallery in the Cupertino family with reduced motion.
Future<void> _pumpGallery(WidgetTester tester) async {
  tester.view.devicePixelRatio = 1.0;
  tester.view.physicalSize = _galleryViewport;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    const GalleryApp(
      initialFamily: GalleryFamily.cupertino,
      initialReducedMotion: true,
    ),
  );
  await tester.pump();
}

/// Scrolls [target] to the middle of the viewport without an animation.
///
/// `tester.ensureVisible` aligns the leading edge, which can leave the target
/// underneath the gallery's sticky top bar; hits would then land on the bar.
Future<void> _show(WidgetTester tester, Finder target) async {
  await Scrollable.ensureVisible(tester.element(target), alignment: 0.5);
  await tester.pump();
}

/// Advances [total] in 100 ms steps without `pumpAndSettle`.
Future<void> _pumpFor(WidgetTester tester, Duration total) async {
  var remaining = total;
  const Duration step = Duration(milliseconds: 100);
  while (remaining > Duration.zero) {
    final Duration next = remaining > step ? step : remaining;
    await tester.pump(next);
    remaining -= next;
  }
}

Finder _byKey(String key) => find.byKey(ValueKey<String>(key));

/// Pointer position of a [CupertinoSlider]'s thumb.
///
/// `_RenderCupertinoSlider.hitTestSelf` only accepts hits within
/// `CupertinoThumbPainter.radius + _kPadding` of the thumb, so a drag must
/// start on the thumb, not on the widget centre. The thumb centre is the
/// 14 dp radius plus the value fraction of the remaining track width.
Offset _sliderThumb(WidgetTester tester, Finder slider) {
  final Rect rect = tester.getRect(slider);
  final double value = tester.widget<CupertinoSlider>(slider).value;
  const double radius = 14.0;
  return Offset(
    rect.left + radius + (rect.width - 2 * radius) * value,
    rect.center.dy,
  );
}

void main() {
  // The gallery uses Inter for all labels; the default test font is much wider
  // and would change the wheel and segment layouts.
  setUpAll(() async {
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
  });

  group('Cupertino showcase', () {
    testWidgets('registers the eight canonical section titles', (
      WidgetTester tester,
    ) async {
      gallerySectionTitles.clear();
      await _pumpGallery(tester);

      expect(
        gallerySectionTitles,
        containsAll(<String>[
          'Cupertino Buttons',
          'Cupertino Selection',
          'Cupertino Navigation',
          'Cupertino Lists',
          'Cupertino Dialogs',
          'Cupertino Pickers',
          'Cupertino Text Inputs',
          'Cupertino Feedback',
        ]),
      );
    });

    testWidgets('tapping the switch toggles it', (WidgetTester tester) async {
      await _pumpGallery(tester);
      final Finder control = _byKey('cupertino.switch');
      await _show(tester, control);

      expect(tester.widget<CupertinoSwitch>(control).value, isTrue);
      await tester.tap(control);
      await tester.pump();
      expect(tester.widget<CupertinoSwitch>(control).value, isFalse);
      await tester.tap(control);
      await tester.pump();
      expect(tester.widget<CupertinoSwitch>(control).value, isTrue);

      // Let the thumb animation finish before the test tears down.
      await _pumpFor(tester, const Duration(milliseconds: 300));
    });

    testWidgets('dragging the slider changes its value', (
      WidgetTester tester,
    ) async {
      await _pumpGallery(tester);
      final Finder slider = _byKey('cupertino.slider');
      await _show(tester, slider);

      final double before = tester.widget<CupertinoSlider>(slider).value;
      await tester.dragFrom(_sliderThumb(tester, slider), const Offset(80, 0));
      await tester.pump();
      final double after = tester.widget<CupertinoSlider>(slider).value;

      expect(after, isNot(before));
      expect(after, greaterThan(before));

      // A drag to the left lowers the value again.
      await tester.dragFrom(
        _sliderThumb(tester, slider),
        const Offset(-160, 0),
      );
      await tester.pump();
      expect(tester.widget<CupertinoSlider>(slider).value, lessThan(after));
    });

    testWidgets('tapping the CupertinoButton fires its onPressed', (
      WidgetTester tester,
    ) async {
      await _pumpGallery(tester);
      final Finder button = _byKey('cupertino.button');
      final Finder counter = _byKey('cupertino.buttonCount');
      await _show(tester, button);

      expect(tester.widget<Text>(counter).data, 'Taps: 0');
      await tester.tap(button);
      await tester.pump();
      expect(tester.widget<Text>(counter).data, 'Taps: 1');
      await tester.tap(button);
      await tester.pump();
      expect(tester.widget<Text>(counter).data, 'Taps: 2');

      // The disabled variant has no callback and ignores taps.
      final Finder disabled = find.widgetWithText(CupertinoButton, 'Disabled');
      expect(tester.widget<CupertinoButton>(disabled).onPressed, isNull);
      await tester.tap(disabled);
      await tester.pump();
      expect(tester.widget<Text>(counter).data, 'Taps: 2');
    });

    testWidgets('selecting a segment updates the sliding segmented control', (
      WidgetTester tester,
    ) async {
      await _pumpGallery(tester);
      final Finder control = _byKey('cupertino.slidingSegmented');
      await _show(tester, control);

      expect(
        tester
            .widget<CupertinoSlidingSegmentedControl<int>>(control)
            .groupValue,
        0,
      );
      await tester.tap(
        find.descendant(of: control, matching: find.text('Map')),
      );
      await tester.pump();
      expect(
        tester
            .widget<CupertinoSlidingSegmentedControl<int>>(control)
            .groupValue,
        1,
      );
      await tester.tap(
        find.descendant(of: control, matching: find.text('Plan')),
      );
      await tester.pump();
      expect(
        tester
            .widget<CupertinoSlidingSegmentedControl<int>>(control)
            .groupValue,
        2,
      );

      // Let the sliding thumb animation finish.
      await _pumpFor(tester, const Duration(milliseconds: 400));
    });

    testWidgets('entering text in the CupertinoTextField updates it', (
      WidgetTester tester,
    ) async {
      await _pumpGallery(tester);
      final Finder field = _byKey('cupertino.textField');
      final Finder value = _byKey('cupertino.textFieldValue');
      await _show(tester, field);

      expect(tester.widget<CupertinoTextField>(field).controller!.text, '');
      await tester.enterText(field, 'Hello Cupertino');
      await tester.pump();

      expect(
        tester.widget<CupertinoTextField>(field).controller!.text,
        'Hello Cupertino',
      );
      expect(find.text('Hello Cupertino'), findsOneWidget);
      expect(tester.widget<Text>(value).data, 'Value: Hello Cupertino');
    });

    testWidgets('scrolling the CupertinoPicker changes the selected index', (
      WidgetTester tester,
    ) async {
      await _pumpGallery(tester);
      final Finder picker = _byKey('cupertino.picker');
      final Finder label = _byKey('cupertino.pickerValue');
      await _show(tester, picker);

      final FixedExtentScrollController controller = tester
          .widget<CupertinoPicker>(picker)
          .scrollController!;
      expect(controller.selectedItem, 0);
      expect(tester.widget<Text>(label).data, 'Selected: Item 1');

      // One wheel item is 32 dp high; two items up select the third entry.
      await tester.drag(picker, const Offset(0, -64));
      await tester.pump();
      await _pumpFor(tester, const Duration(seconds: 1));

      expect(controller.selectedItem, greaterThan(0));
      expect(
        tester.widget<Text>(label).data,
        'Selected: Item ${controller.selectedItem + 1}',
      );
    });
  });
}
