// Runtime interaction tests for the "selection" sections of the MD3 gallery.
//
// The gallery imports `package:material_ui/material_ui.dart`; with Flutter
// 3.50 the Material library lives in that package, so source citations point
// at
//   ~/.pub-cache/hosted/pub.dev/material_ui-1.12.0/lib/src/<file>:<line>
// (resolved version from pubspec.lock).
//
// Rules honoured here: one section filter at a time (the gallery collapses all
// other sections), time only advances through `tester.pump(Duration)`, no
// `pumpAndSettle`, no golden/capture comparisons, and all helpers stay inside
// this file.

import 'dart:math' as math;
import 'dart:ui' show CheckedState, Tristate;

import 'package:flutter/gestures.dart';
import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:md3_gallery_flutter/main.dart';
import 'package:material_ui/material_ui.dart';

/// Fixed logical gallery viewport used by the reference captures.
const Size _galleryViewport = Size(1280, 900);

/// Hovers a mouse pointer over [target] and leaves it there.
///
/// The pointer is added in the far bottom-right corner so it cannot hover an
/// interactive widget before the move.
Future<TestGesture> _hover(WidgetTester tester, Finder target) async {
  final TestGesture gesture = await tester.createGesture(
    kind: PointerDeviceKind.mouse,
  );
  await gesture.addPointer(location: const Offset(1279, 899));
  addTearDown(gesture.removePointer);
  await tester.pump();
  await gesture.moveTo(tester.getCenter(target));
  await tester.pump();
  return gesture;
}

/// Moves an already added mouse pointer back to neutral space.
Future<void> _unhover(WidgetTester tester, TestGesture gesture) async {
  await gesture.moveTo(const Offset(1279, 899));
  await tester.pump();
}

/// Pumps the gallery with exactly one component section visible.
///
/// A unique key forces a new `GalleryApp` state: `gallerySectionFilter` is a
/// library-global that is only assigned in `initState` (main.dart:122).
Future<void> _pumpSection(
  WidgetTester tester,
  String title, {
  Size viewport = _galleryViewport,
}) async {
  tester.view.devicePixelRatio = 1.0;
  tester.view.physicalSize = viewport;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    GalleryApp(
      key: ValueKey<String>('interaction-selection-$title'),
      sectionFilter: title,
      initialReducedMotion: false,
    ),
  );
  await tester.pump();
}

/// Scrolls [finder] into the viewport without an animation.
Future<void> _show(WidgetTester tester, Finder finder) async {
  await tester.ensureVisible(finder);
  await tester.pump();
}

/// Scrolls [finder] to the middle of the viewport.
///
/// `tester.ensureVisible` aligns the leading edge, which can leave the target
/// underneath the gallery's sticky top bar; hits and hovers then land on the
/// bar instead of the target.
Future<void> _showCentered(WidgetTester tester, Finder finder) async {
  await Scrollable.ensureVisible(tester.element(finder), alignment: 0.5);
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

/// The [ToggleablePainter] of the control under [scope].
///
/// Switch, Checkbox and Radio all paint through the shared
/// `ToggleablePainter` from `flutter/lib/src/widgets/toggleable.dart:406`.
ToggleablePainter _toggleablePainter(WidgetTester tester, Finder scope) {
  final Iterable<CustomPaint> paints = tester.widgetList<CustomPaint>(
    find.descendant(of: scope, matching: find.byType(CustomPaint)),
  );
  return paints
      .map((CustomPaint paint) => paint.painter)
      .whereType<ToggleablePainter>()
      .single;
}

List<bool> _switchValues(WidgetTester tester, {Finder? of}) => tester
    .widgetList<Switch>(of ?? find.byType(Switch))
    .map((Switch widget) => widget.value)
    .toList();

List<bool?> _checkboxValues(WidgetTester tester, {Finder? of}) => tester
    .widgetList<Checkbox>(of ?? find.byType(Checkbox))
    .map((Checkbox widget) => widget.value)
    .toList();

Finder _checkboxRow() =>
    find.byKey(const ValueKey<String>('selection-checkbox-row'));

Finder _switchRow() =>
    find.byKey(const ValueKey<String>('selection-switch-row'));

Finder _radioEnabledGroup() =>
    find.byKey(const ValueKey<String>('selection-radio-enabled-group'));

Finder _radioDisabledGroup() =>
    find.byKey(const ValueKey<String>('selection-radio-disabled-group'));

Finder _dropdown(String id) =>
    find.byKey(ValueKey<String>('selection-dropdown-$id'));

ColorScheme _scheme(WidgetTester tester, Finder context) =>
    Theme.of(tester.element(context)).colorScheme;

/// Whether the [InkWell] of [scope] is currently in the hovered state.
///
/// ButtonStyleButton shares its [MaterialStatesController] with the InkWell
/// (button_style_button.dart:597), so the resolved state set is observable.
bool _inkWellHovered(WidgetTester tester, Finder scope) {
  final InkWell inkWell = tester.widget<InkWell>(
    find.descendant(of: scope, matching: find.byType(InkWell)).first,
  );
  return inkWell.statesController!.value.contains(WidgetState.hovered);
}

// ---------------------------------------------------------------------------
// Chip helpers
// ---------------------------------------------------------------------------

Finder _chip(String label) => find
    .ancestor(
      of: find.text(label),
      matching: find.byWidgetPredicate(
        (Widget widget) =>
            widget is ActionChip ||
            widget is FilterChip ||
            widget is InputChip ||
            widget is ChoiceChip,
      ),
    )
    .first;

Color? _chipColor(WidgetTester tester, Finder chip) {
  final Iterable<Ink> inks = tester.widgetList<Ink>(
    find.descendant(of: chip, matching: find.byType(Ink)),
  );
  for (final Ink ink in inks) {
    final Decoration? decoration = ink.decoration;
    if (decoration is ShapeDecoration && decoration.color != null) {
      return decoration.color;
    }
  }
  return null;
}

Color? _chipBorder(WidgetTester tester, Finder chip) {
  final Material material = tester.widget<Material>(
    find.descendant(of: chip, matching: find.byType(Material)).first,
  );
  final ShapeBorder? shape = material.shape;
  return shape is RoundedRectangleBorder ? shape.side.color : null;
}

InkWell _chipInkWell(WidgetTester tester, Finder chip) =>
    tester.widget<InkWell>(
      find.descendant(of: chip, matching: find.byType(InkWell)).first,
    );

// ---------------------------------------------------------------------------
// Segmented button helpers
// ---------------------------------------------------------------------------

Finder _segmentedButton(int index) =>
    find.byType(SegmentedButton<int>).at(index);

Set<int> _segmentSelection(WidgetTester tester, int index) =>
    tester.widget<SegmentedButton<int>>(_segmentedButton(index)).selected;

Finder _segmentButton(String label) => find
    .ancestor(of: find.text(label), matching: find.byType(TextButton))
    .first;

bool _segmentCheckVisible(WidgetTester tester, String label) => tester
    .widget<Visibility>(
      find
          .descendant(
            of: _segmentButton(label),
            matching: find.byType(Visibility),
          )
          .first,
    )
    .visible;

// ---------------------------------------------------------------------------
// Date picker helpers
// ---------------------------------------------------------------------------

Finder _calendar(int index) => find.byType(CalendarDatePicker).at(index);

Finder _calendarCard(int index) =>
    find.ancestor(of: _calendar(index), matching: find.byType(Column)).first;

Finder _day(int calendar, String day) =>
    find.descendant(of: _calendar(calendar), matching: find.text(day));

Color? _dayColor(WidgetTester tester, Finder day) =>
    tester.widget<Text>(day).style?.color;

/// Width of the card surface behind a picker preview.
double _dateCardWidth(WidgetTester tester, String id) {
  final Finder material = find
      .descendant(
        of: find.byKey(ValueKey<String>('selection-date-$id')),
        matching: find.byType(Material),
      )
      .first;
  return tester.getSize(material).width;
}

// ---------------------------------------------------------------------------
// Time picker helpers
// ---------------------------------------------------------------------------

Finder _insideDialog(Finder finder) =>
    find.descendant(of: find.byType(TimePickerDialog), matching: finder);

/// The painted clock face of the open [TimePickerDialog].
Finder _dialFace() => find.byWidgetPredicate(
  (Widget widget) =>
      widget is CustomPaint &&
      widget.painter != null &&
      widget.painter.runtimeType.toString() == '_DialPainter',
);

/// Global position of [hour] on the 12-hour dial (labels sit 28 dp inside the
/// face, `time_picker.dart:1046,1319`).
Offset _dialPoint(WidgetTester tester, int hour) {
  final Rect rect = tester.getRect(_dialFace().first);
  final double radius = rect.shortestSide / 2 - 28;
  final double theta = (math.pi / 2) - (hour % 12) / 12 * 2 * math.pi;
  return rect.center +
      Offset(radius * math.cos(theta), -radius * math.sin(theta));
}

void main() {
  // The gallery uses Inter for all labels; the default test font is much
  // wider and makes the fixed-width label slots overflow.
  setUpAll(() async {
    final FontLoader inter = FontLoader('Inter')
      ..addFont(rootBundle.load('assets/fonts/Inter-Variable.ttf'));
    await inter.load();
    try {
      final FontLoader icons = FontLoader('MaterialIcons')
        ..addFont(rootBundle.load('fonts/MaterialIcons-Regular.otf'));
      await icons.load();
    } on Object {
      // The icon font is optional for the assertions below.
    }
  });

  // Widget tests start on the Android platform without a connected mouse, so
  // `FocusHighlightMode` is `touch` and `FocusableActionDetector` suppresses
  // hover highlights until a highlight-mode notification arrives
  // (flutter/lib/src/widgets/actions.dart:1273-1296, focus_manager.dart:2339-
  // 2370). Forcing the traditional strategy makes mouse hover observable.
  setUp(() {
    FocusManager.instance.highlightStrategy =
        FocusHighlightStrategy.alwaysTraditional;
  });
  tearDown(() {
    FocusManager.instance.highlightStrategy = FocusHighlightStrategy.automatic;
  });

  group('Selection overview', () {
    testWidgets('checkbox, switch and radio share the section state', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Selection');

      // The overview builds one Checkbox, one Switch and a RadioGroup<int>
      // (lib/sections/selection.dart).
      expect(find.byType(Checkbox), findsOneWidget);
      expect(find.byType(Switch), findsOneWidget);
      expect(find.byType(RadioGroup<int>), findsOneWidget);

      final Finder checkbox = find.byType(Checkbox);
      final Finder switchControl = find.byType(Switch);
      final Finder groupFinder = find.byType(RadioGroup<int>);

      // Initial values from the section state.
      expect(tester.widget<Checkbox>(checkbox).value, isTrue);
      expect(tester.widget<Switch>(switchControl).value, isTrue);
      expect(tester.widget<RadioGroup<int>>(groupFinder).groupValue, 0);

      // A tap toggles a checkbox: `onChanged` receives `!value`
      // (checkbox.dart:215-220, _handleTap in
      // flutter/lib/src/widgets/toggleable.dart:242-256).
      await tester.tap(checkbox);
      await tester.pump();
      expect(tester.widget<Checkbox>(checkbox).value, isFalse);

      // A tap toggles a switch (switch.dart:243-256 delegates to the same
      // ToggleableStateMixin tap path).
      await tester.tap(switchControl);
      await tester.pump();
      expect(tester.widget<Switch>(switchControl).value, isFalse);

      // Tapping a Radio moves the RadioGroup value to that radio's value
      // (radio.dart:476-516; RadioGroup owns the selection).
      await tester.tap(find.byType(Radio<int>).at(1));
      await tester.pump();
      expect(tester.widget<RadioGroup<int>>(groupFinder).groupValue, 1);

      // The Rust overview asks for `Md3Switch::new(true).with_icons()`, so the
      // real switch carries a thumb icon as well.
      final Switch overviewSwitch = tester.widget<Switch>(switchControl);
      expect(overviewSwitch.thumbIcon, isNotNull);
      expect(
        overviewSwitch.thumbIcon!.resolve(<WidgetState>{WidgetState.selected}),
        isA<Icon>(),
      );
    });
  });

  group('Checkboxes', () {
    testWidgets('tap cycles checked, unchecked and indeterminate entries', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Checkboxes');

      final Finder checkboxes = find.descendant(
        of: _checkboxRow(),
        matching: find.byType(Checkbox),
      );
      expect(checkboxes, findsNWidgets(7));

      expect(_checkboxValues(tester, of: checkboxes), <bool?>[
        true,
        false,
        null,
        true,
        false,
        true,
        false,
      ]);

      // Only the indeterminate preview is `tristate` (value == null).
      final List<bool> tristate = tester
          .widgetList<Checkbox>(checkboxes)
          .map((Checkbox widget) => widget.tristate)
          .toList();
      expect(tristate, <bool>[false, false, true, false, false, false, false]);

      // false -> true (toggleable.dart:246-248).
      await tester.tap(checkboxes.at(1));
      await tester.pump();
      expect(_checkboxValues(tester, of: checkboxes)[1], isTrue);

      // true -> false.
      await tester.tap(checkboxes.at(0));
      await tester.pump();
      expect(_checkboxValues(tester, of: checkboxes)[0], isFalse);

      // Tristate cycle: the indeterminate preview keeps `tristate`, so the
      // control cycles null -> false -> true -> null like the Rust crate
      // (`toggles.rs:337-342`, `toggleable.dart:242-256`).
      await tester.tap(checkboxes.at(2));
      await tester.pump();
      expect(_checkboxValues(tester, of: checkboxes)[2], isFalse);
      await tester.tap(checkboxes.at(2));
      await tester.pump();
      expect(_checkboxValues(tester, of: checkboxes)[2], isTrue);
      await tester.tap(checkboxes.at(2));
      await tester.pump();
      expect(_checkboxValues(tester, of: checkboxes)[2], isNull);

      // The checked preview also toggles.
      await tester.tap(checkboxes.at(3));
      await tester.pump();
      expect(_checkboxValues(tester, of: checkboxes)[3], isFalse);
    });

    testWidgets('disabled rows ignore taps and drags and use M3 disabled '
        'tokens', (WidgetTester tester) async {
      await _pumpSection(tester, 'Checkboxes');

      final Finder disabledChecked = find
          .descendant(of: _checkboxRow(), matching: find.byType(Checkbox))
          .at(5);
      final Finder disabledUnchecked = find
          .descendant(of: _checkboxRow(), matching: find.byType(Checkbox))
          .at(6);

      // `onChanged: null` is exactly what disables the control
      // (checkbox.dart:212-213).
      expect(tester.widget<Checkbox>(disabledChecked).onChanged, isNull);
      expect(tester.widget<Checkbox>(disabledUnchecked).onChanged, isNull);
      expect(tester.widget<Checkbox>(disabledChecked).value, isTrue);
      expect(tester.widget<Checkbox>(disabledUnchecked).value, isFalse);

      // The gallery no longer hard-codes enabled colours: the M3 disabled
      // tokens resolve the 38 %/12 % colours from the defaults.
      for (final Checkbox checkbox in <Checkbox>[
        tester.widget<Checkbox>(disabledChecked),
        tester.widget<Checkbox>(disabledUnchecked),
      ]) {
        expect(checkbox.side, isNull);
        expect(checkbox.fillColor, isNull);
        expect(checkbox.checkColor, isNull);
      }

      // The painted disabled fill is the M3 38 % `onSurface` content token.
      final ColorScheme scheme = _scheme(tester, disabledChecked);
      final Color disabledFill = _toggleablePainter(
        tester,
        disabledChecked,
      ).activeColor;
      expect(disabledFill.r, closeTo(scheme.onSurface.r, 0.01));
      expect(disabledFill.a, closeTo(0.38, 0.01));

      // Disabled labels dim to the same 38 % `onSurface` content token.
      for (final String label in <String>[
        'Disabled checked',
        'Disabled unchecked',
      ]) {
        final Color labelColor = tester
            .widget<Text>(find.text(label))
            .style!
            .color!;
        expect(labelColor.r, closeTo(scheme.onSurface.r, 0.01));
        expect(labelColor.a, closeTo(0.38, 0.01));
      }

      await tester.tap(disabledChecked);
      await tester.pump();
      await tester.tap(disabledUnchecked);
      await tester.pump();
      await tester.drag(disabledUnchecked, const Offset(24, 0));
      await tester.pump();

      expect(
        _checkboxValues(
          tester,
          of: find.descendant(
            of: _checkboxRow(),
            matching: find.byType(Checkbox),
          ),
        )[5],
        isTrue,
      );
      expect(
        _checkboxValues(
          tester,
          of: find.descendant(
            of: _checkboxRow(),
            matching: find.byType(Checkbox),
          ),
        )[6],
        isFalse,
      );
    });

    testWidgets('error rows use Checkbox.isError and WidgetState.error', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Checkboxes');

      final List<Checkbox> checkboxes = tester
          .widgetList<Checkbox>(
            find.descendant(
              of: _checkboxRow(),
              matching: find.byType(Checkbox),
            ),
          )
          .toList();

      for (final int index in <int>[3, 4]) {
        final Checkbox checkbox = checkboxes[index];
        // The error state now goes through the real flag
        // (checkbox.dart:571-580, 639); the colour resolvers stay untouched so
        // a CheckboxTheme keyed on `WidgetState.error` applies
        // (checkbox_defaults_m3.g.dart:20-54).
        expect(checkbox.isError, isTrue);
        expect(checkbox.side, isNull);
        expect(checkbox.fillColor, isNull);
        expect(checkbox.checkColor, isNull);
      }

      // The control's checked/enabled semantics are still intact.
      final SemanticsData checked = tester
          .getSemantics(
            find
                .descendant(of: _checkboxRow(), matching: find.byType(Checkbox))
                .at(3),
          )
          .getSemanticsData();
      expect(checked.flagsCollection.isChecked, CheckedState.isTrue);
      expect(checked.flagsCollection.isEnabled, Tristate.isTrue);
      final SemanticsData empty = tester
          .getSemantics(
            find
                .descendant(of: _checkboxRow(), matching: find.byType(Checkbox))
                .at(4),
          )
          .getSemanticsData();
      expect(empty.flagsCollection.isChecked, CheckedState.isFalse);
    });

    testWidgets(
      'press shows the 100 ms radial reaction and cancel restores it',
      (WidgetTester tester) async {
        await _pumpSection(tester, 'Checkboxes');

        final Finder checkbox = find
            .descendant(of: _checkboxRow(), matching: find.byType(Checkbox))
            .at(1);
        final TestGesture gesture = await tester.startGesture(
          tester.getCenter(checkbox),
        );
        // `_handleTapDown` records the down position and forwards the reaction;
        // Checkbox uses kRadialReactionDuration = 100 ms
        // (checkbox.dart:481, constants.dart:45).
        await tester.pump(const Duration(milliseconds: 120));
        expect(_toggleablePainter(tester, checkbox).downPosition, isNotNull);
        expect(
          _toggleablePainter(tester, checkbox).reaction.value,
          lessThan(1.0),
        );
        await tester.pump(const Duration(milliseconds: 50));
        expect(
          _toggleablePainter(tester, checkbox).reaction.value,
          greaterThan(0.0),
        );
        await tester.pump(const Duration(milliseconds: 50));
        expect(
          _toggleablePainter(tester, checkbox).reaction.value,
          moreOrLessEquals(1.0),
        );

        // Cancelling must not toggle the value and must clear the pressed state
        // (onTapCancel -> `_handleTapEnd`, toggleable.dart:392-394, 258-266).
        await gesture.cancel();
        await tester.pump();
        expect(
          _checkboxValues(
            tester,
            of: find.descendant(
              of: _checkboxRow(),
              matching: find.byType(Checkbox),
            ),
          )[1],
          isFalse,
        );
        expect(_toggleablePainter(tester, checkbox).downPosition, isNull);
        await tester.pump(const Duration(milliseconds: 120));
        expect(
          _toggleablePainter(tester, checkbox).reaction.value,
          moreOrLessEquals(0.0),
        );
      },
    );

    testWidgets('hover shows the 50 ms state-layer fade only when enabled', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Checkboxes');

      final Finder enabled = find
          .descendant(of: _checkboxRow(), matching: find.byType(Checkbox))
          .at(0);
      final Finder disabled = find
          .descendant(of: _checkboxRow(), matching: find.byType(Checkbox))
          .at(5);

      expect(_toggleablePainter(tester, enabled).isHovered, isFalse);
      expect(_toggleablePainter(tester, disabled).isHovered, isFalse);

      final TestGesture gesture = await _hover(tester, enabled);
      // `_handleHoverChanged` sets WidgetState.hovered and forwards the
      // reaction fade (toggleable.dart:280-290); the fade duration is 50 ms
      // (`_kReactionFadeDuration`, toggleable.dart:26, 169-172).
      await tester.pump(const Duration(milliseconds: 25));
      final double midFade = _toggleablePainter(
        tester,
        enabled,
      ).reactionHoverFade.value;
      expect(midFade, greaterThan(0.0));
      expect(midFade, lessThan(1.0));
      await tester.pump(const Duration(milliseconds: 25));
      expect(_toggleablePainter(tester, enabled).isHovered, isTrue);
      expect(
        _toggleablePainter(tester, enabled).reactionHoverFade.value,
        moreOrLessEquals(1.0),
      );

      // Checkbox uses WidgetStateMouseCursor.adaptiveClickable, which resolves
      // to `basic` on non-web platforms (widget_state.dart:430-440).
      expect(
        tester
            .widget<MouseRegion>(
              find
                  .descendant(of: enabled, matching: find.byType(MouseRegion))
                  .first,
            )
            .cursor,
        SystemMouseCursors.basic,
      );

      // Disabled toggles never report a hover highlight
      // (FocusableActionDetector.shouldShowHoverHighlight requires `enabled`,
      // flutter/lib/src/widgets/actions.dart:1336-1340).
      await gesture.moveTo(tester.getCenter(disabled));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 60));
      expect(_toggleablePainter(tester, disabled).isHovered, isFalse);

      await _unhover(tester, gesture);
      await tester.pump(const Duration(milliseconds: 60));
      expect(_toggleablePainter(tester, enabled).isHovered, isFalse);
      expect(
        _toggleablePainter(tester, enabled).reactionHoverFade.value,
        moreOrLessEquals(0.0),
      );
    });
  });

  group('Switches', () {
    testWidgets('tap toggles every enabled switch', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Switches');

      final Finder switches = find.descendant(
        of: _switchRow(),
        matching: find.byType(Switch),
      );
      expect(switches, findsNWidgets(7));
      expect(_switchValues(tester, of: switches), <bool>[
        true,
        false,
        true,
        false,
        true,
        true,
        false,
      ]);

      await tester.tap(switches.at(0));
      await tester.pump();
      expect(tester.widget<Switch>(switches.at(0)).value, isFalse);
      await tester.tap(switches.at(1));
      await tester.pump();
      expect(tester.widget<Switch>(switches.at(1)).value, isTrue);

      // The error switch keeps the enabled path; its error colours do not
      // change the state machine.
      await tester.tap(switches.at(4));
      await tester.pump();
      expect(tester.widget<Switch>(switches.at(4)).value, isFalse);
    });

    testWidgets('icon previews draw a real thumb icon', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Switches');

      final Finder switches = find.descendant(
        of: _switchRow(),
        matching: find.byType(Switch),
      );
      // "Icons on" (index 2) and "Icons off" (index 3) are the `with_icons`
      // variants (`switch.dart:153, 462`).
      final Switch iconsOn = tester.widget<Switch>(switches.at(2));
      final Switch iconsOff = tester.widget<Switch>(switches.at(3));
      expect(iconsOn.thumbIcon, isNotNull);
      expect(iconsOff.thumbIcon, isNotNull);

      final Icon selected = iconsOn.thumbIcon!.resolve(<WidgetState>{
        WidgetState.selected,
      })!;
      final Icon unselected = iconsOff.thumbIcon!.resolve(<WidgetState>{})!;
      expect(selected.icon, Icons.check);
      expect(unselected.icon, Icons.close);

      // Normal switches stay icon-free.
      expect(tester.widget<Switch>(switches.at(0)).thumbIcon, isNull);
    });

    testWidgets('tapping a disabled switch changes nothing and disabled '
        'tokens apply', (WidgetTester tester) async {
      await _pumpSection(tester, 'Switches');

      final Finder disabledOn = find
          .descendant(of: _switchRow(), matching: find.byType(Switch))
          .at(5);
      final Finder disabledOff = find
          .descendant(of: _switchRow(), matching: find.byType(Switch))
          .at(6);
      expect(tester.widget<Switch>(disabledOn).onChanged, isNull);
      expect(tester.widget<Switch>(disabledOff).onChanged, isNull);

      final ColorScheme scheme = _scheme(tester, disabledOn);
      final Switch disabled = tester.widget<Switch>(disabledOn);
      final Color thumb = disabled.thumbColor!.resolve(<WidgetState>{
        WidgetState.disabled,
        WidgetState.selected,
      })!;
      final Color track = disabled.trackColor!.resolve(<WidgetState>{
        WidgetState.disabled,
        WidgetState.selected,
      })!;
      // M3 disabled tokens (switch_defaults_m3.g.dart:18-57).
      expect(thumb, scheme.surface);
      expect(track.r, moreOrLessEquals(scheme.onSurface.r));
      expect(track.a, moreOrLessEquals(0.12, epsilon: 0.01));

      // Disabled off: content (thumb) 38 % `onSurface`, container (track) and
      // outline 12 %.
      final Switch disabledOffWidget = tester.widget<Switch>(disabledOff);
      final Color offThumb = disabledOffWidget.thumbColor!.resolve(
        <WidgetState>{WidgetState.disabled},
      )!;
      expect(offThumb.r, moreOrLessEquals(scheme.onSurface.r));
      expect(offThumb.a, moreOrLessEquals(0.38, epsilon: 0.01));
      final Color offOutline = disabledOffWidget.trackOutlineColor!.resolve(
        <WidgetState>{WidgetState.disabled},
      )!;
      expect(offOutline.r, moreOrLessEquals(scheme.onSurface.r));
      expect(offOutline.a, moreOrLessEquals(0.12, epsilon: 0.01));

      // Disabled labels dim to the 38 % `onSurface` content token as well.
      for (final String label in <String>['Disabled on', 'Disabled off']) {
        final Color labelColor = tester
            .widget<Text>(find.text(label))
            .style!
            .color!;
        expect(labelColor.r, moreOrLessEquals(scheme.onSurface.r));
        expect(labelColor.a, moreOrLessEquals(0.38, epsilon: 0.01));
      }

      await tester.tap(disabledOn);
      await tester.pump();
      await tester.tap(disabledOff);
      await tester.pump();
      await tester.drag(disabledOff, const Offset(24, 0));
      await tester.pump();

      expect(
        _switchValues(
          tester,
          of: find.descendant(of: _switchRow(), matching: find.byType(Switch)),
        )[5],
        isTrue,
      );
      expect(
        _switchValues(
          tester,
          of: find.descendant(of: _switchRow(), matching: find.byType(Switch)),
        )[6],
        isFalse,
      );
    });

    testWidgets('dragging the thumb past the midpoint toggles the value', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Switches');

      final Finder switches = find.descendant(
        of: _switchRow(),
        matching: find.byType(Switch),
      );
      // The drag delta is divided by the 20 dp inner track length
      // (`_trackInnerLength` = 52 - 2 * (32 / 2), switch.dart:800-820). A
      // 40 dp drag covers the touch slop plus a full track. `_handleDragEnd`
      // only calls onChanged when the visual position is on the other side of
      // 0.5 (switch.dart:842-858).
      await tester.drag(switches.at(0), const Offset(-40, 0));
      await tester.pump();
      expect(tester.widget<Switch>(switches.at(0)).value, isFalse);

      await tester.drag(switches.at(1), const Offset(40, 0));
      await tester.pump();
      expect(tester.widget<Switch>(switches.at(1)).value, isTrue);

      // A drag that moves away from the toggled direction stays on the same
      // half and must not toggle.
      await tester.drag(switches.at(2), const Offset(40, 0));
      await tester.pump();
      expect(tester.widget<Switch>(switches.at(2)).value, isTrue);
      await tester.drag(switches.at(3), const Offset(-40, 0));
      await tester.pump();
      expect(tester.widget<Switch>(switches.at(3)).value, isFalse);
    });

    testWidgets('hover uses the click cursor and an 8 % state layer', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Switches');

      final Finder onSwitch = find
          .descendant(of: _switchRow(), matching: find.byType(Switch))
          .at(0);
      final ColorScheme scheme = _scheme(tester, onSwitch);

      final TestGesture gesture = await _hover(tester, onSwitch);
      await tester.pump(const Duration(milliseconds: 25));
      final double mid = _toggleablePainter(
        tester,
        onSwitch,
      ).reactionHoverFade.value;
      expect(mid, greaterThan(0.0));
      expect(mid, lessThan(1.0));
      await tester.pump(const Duration(milliseconds: 25));

      final ToggleablePainter painter = _toggleablePainter(tester, onSwitch);
      expect(painter.isHovered, isTrue);
      expect(painter.reactionHoverFade.value, moreOrLessEquals(1.0));
      // `_SwitchDefaultsM3.overlayColor` returns primary at 8 % for the
      // hovered-on state (generated/switch_defaults_m3.g.dart:98-124), and
      // `_SwitchConfigM3.mouseCursor` is the click cursor.
      expect(painter.hoverColor.r, moreOrLessEquals(scheme.primary.r));
      expect(painter.hoverColor.g, moreOrLessEquals(scheme.primary.g));
      expect(painter.hoverColor.b, moreOrLessEquals(scheme.primary.b));
      expect(painter.hoverColor.a, moreOrLessEquals(0.08, epsilon: 0.01));
      expect(
        tester
            .widget<MouseRegion>(
              find
                  .descendant(of: onSwitch, matching: find.byType(MouseRegion))
                  .first,
            )
            .cursor,
        SystemMouseCursors.click,
      );

      await _unhover(tester, gesture);
      await tester.pump(const Duration(milliseconds: 60));
      expect(_toggleablePainter(tester, onSwitch).isHovered, isFalse);
    });

    testWidgets('pressing shows the 100 ms radial reaction and releases', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Switches');

      final Finder onSwitch = find
          .descendant(of: _switchRow(), matching: find.byType(Switch))
          .at(0);
      final TestGesture gesture = await tester.startGesture(
        tester.getCenter(onSwitch),
      );
      // TapGestureRecognizer resolves the tap arena after kPressTimeout, so
      // `_handleTapDown` -- which records the down position and forwards the
      // reaction -- runs at about 100 ms (gestures/tap.dart, `deadline`).
      await tester.pump(const Duration(milliseconds: 120));

      final ToggleablePainter pressed = _toggleablePainter(tester, onSwitch);
      expect(pressed.downPosition, isNotNull);
      expect(pressed.reaction.value, lessThan(1.0));

      await tester.pump(const Duration(milliseconds: 50));
      expect(
        _toggleablePainter(tester, onSwitch).reaction.value,
        greaterThan(0.0),
      );
      await tester.pump(const Duration(milliseconds: 50));
      expect(
        _toggleablePainter(tester, onSwitch).reaction.value,
        moreOrLessEquals(1.0),
      );

      await gesture.up();
      await tester.pump();
      expect(tester.widget<Switch>(onSwitch).value, isFalse);
      expect(_toggleablePainter(tester, onSwitch).downPosition, isNull);

      await tester.pump(const Duration(milliseconds: 100));
      expect(
        _toggleablePainter(tester, onSwitch).reaction.value,
        moreOrLessEquals(0.0),
      );
    });

    testWidgets('thumb position animates for 300 ms', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Switches');

      final Finder onSwitch = find
          .descendant(of: _switchRow(), matching: find.byType(Switch))
          .at(0);
      expect(_toggleablePainter(tester, onSwitch).position.value, 1.0);

      await tester.tap(onSwitch);
      // The next frame rebuilds the Switch with the new value...
      await tester.pump();
      expect(tester.widget<Switch>(onSwitch).value, isFalse);
      // ...while the thumb travels back over the M3 toggle duration of 300 ms
      // (generated/switch_defaults_m3.g.dart:219-221, applied at
      // switch.dart:931).
      await tester.pump(const Duration(milliseconds: 150));
      final ToggleablePainter animating = _toggleablePainter(tester, onSwitch);
      // `position` uses `Curves.easeOutBack.flipped` while reversing
      // (switch.dart:773-784), which overshoots past the target; the status
      // therefore still reports `reverse` and is the robust mid-animation
      // signal.
      expect(animating.position.status, AnimationStatus.reverse);
      expect(animating.position.value, lessThan(0.95));

      await tester.pump(const Duration(milliseconds: 200));
      expect(_toggleablePainter(tester, onSwitch).position.value, 0.0);
      expect(
        _toggleablePainter(tester, onSwitch).position.status,
        AnimationStatus.dismissed,
      );
      expect(tester.binding.hasScheduledFrame, isFalse);
    });
  });

  group('Chips', () {
    testWidgets('real chip kinds replace the custom surfaces', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Chips');

      // Assist/Suggestion/Elevated/Disabled are ActionChips, the two filters
      // are FilterChips and the three inputs are InputChips (material_ui 1.12
      // folded AssistChip/SuggestionChip into ActionChip).
      expect(find.byType(ActionChip), findsNWidgets(4));
      expect(find.byType(FilterChip), findsNWidgets(2));
      expect(find.byType(InputChip), findsNWidgets(3));
      expect(find.text('Assist'), findsOneWidget);
      expect(find.text('Filter'), findsOneWidget);
      expect(find.text('Filter selected'), findsOneWidget);
      expect(find.text('Input'), findsOneWidget);
      expect(find.text('Input icon'), findsOneWidget);
      expect(find.text('Input removable'), findsOneWidget);
      expect(find.text('Suggestion'), findsOneWidget);
      expect(find.text('Elevated'), findsOneWidget);
      expect(find.text('Disabled'), findsOneWidget);

      // The crate now paints the 24 dp avatar, the 18 dp leading icon and the
      // 18 dp delete affordance (`toggles.rs:2518-2585`), so the Flutter
      // previews expose the matching real slots again.
      final InputChip input = tester.widget<InputChip>(_chip('Input'));
      expect(input.avatar, isA<CircleAvatar>());
      expect(input.onDeleted, isNull);
      expect(
        tester.getSize(
          find.descendant(
            of: _chip('Input'),
            matching: find.byType(CircleAvatar),
          ),
        ),
        const Size(24, 24),
      );

      final InputChip icon = tester.widget<InputChip>(_chip('Input icon'));
      final Icon iconAvatar = icon.avatar! as Icon;
      expect(iconAvatar.icon, Icons.person);
      expect(iconAvatar.size, 18);
      expect(icon.onDeleted, isNull);

      final InputChip removable = tester.widget<InputChip>(
        _chip('Input removable'),
      );
      expect(removable.avatar, isA<CircleAvatar>());
      expect(removable.onDeleted, isNotNull);
      expect((removable.deleteIcon! as Icon).size, 18);

      // The assist chip carries the crate's 18 dp leading icon.
      final ActionChip assist = tester.widget<ActionChip>(_chip('Assist'));
      final Icon assistIcon = assist.avatar! as Icon;
      expect(assistIcon.icon, Icons.add);
      expect(assistIcon.size, 18);
    });

    testWidgets('input chip delete action removes the chip', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Chips');

      final Finder deleteIcon = find.descendant(
        of: _chip('Input removable'),
        matching: find.byIcon(Icons.close),
      );
      expect(deleteIcon, findsOneWidget);
      expect(tester.getSize(deleteIcon), const Size(18, 18));

      await tester.tap(deleteIcon);
      await tester.pump();
      expect(find.text('Input removable'), findsNothing);
      expect(find.byType(InputChip), findsNWidgets(2));
      await tester.pump(const Duration(milliseconds: 300));
      expect(tester.binding.hasScheduledFrame, isFalse);
    });

    testWidgets('chip widths and disabled tokens follow the Rust crate', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Chips');
      final ColorScheme scheme = _scheme(tester, find.text('Assist'));

      // The Rust surface is label + 24 dp of horizontal padding + 2 dp of
      // border, i.e. +26 dp over the label advance. The Flutter chip adds
      // 4 dp component padding + 8 dp label padding on each side, which lands
      // within the ±2 dp tolerance for every chip without a checkmark.
      for (final String label in <String>[
        'Filter',
        'Suggestion',
        'Elevated',
        'Disabled',
      ]) {
        final double chipWidth = tester.getSize(_chip(label)).width;
        final double labelWidth = tester.getSize(find.text(label)).width;
        expect(chipWidth - labelWidth, closeTo(26, 2), reason: label);
        expect(tester.getSize(_chip(label)).height, 32, reason: label);
      }

      // The selected filter chip reserves the Rust check slot: a 16 dp glyph
      // plus its 6 dp gap (22 dp) instead of Flutter's default 32 dp content
      // box. The gallery shrinks that box with 5 dp vertical chip padding, so
      // the surface is label + 24 dp padding + 22 dp = +46 dp (Rust paints
      // +48 dp including its 2 dp border, i.e. 142 px for `Filter selected`).
      expect(
        tester.widget<FilterChip>(_chip('Filter selected')).selected,
        isTrue,
      );
      expect(tester.getSize(_chip('Filter selected')).height, 32);
      expect(
        tester.getSize(_chip('Filter selected')).width -
            tester.getSize(find.text('Filter selected')).width,
        closeTo(46, 2),
      );
      expect(
        _chipColor(tester, _chip('Filter selected')),
        scheme.secondaryContainer,
      );

      // Disabled chip: content 38 % `onSurface`, container and border 12 %
      // `onSurface` (M3 disabled tokens, matching the Rust crate).
      final Finder disabled = _chip('Disabled');
      expect(tester.getSize(disabled).height, 32);
      final Color container = _chipColor(tester, disabled)!;
      expect(container.r, closeTo(scheme.onSurface.r, 0.01));
      expect(container.g, closeTo(scheme.onSurface.g, 0.01));
      expect(container.b, closeTo(scheme.onSurface.b, 0.01));
      expect(container.a, closeTo(0.12, 0.01));

      final TextStyle labelStyle = DefaultTextStyle.of(
        tester.element(find.text('Disabled')),
      ).style;
      expect(labelStyle.color!.r, closeTo(scheme.onSurface.r, 0.01));
      expect(labelStyle.color!.a, closeTo(0.38, 0.01));

      final Color border = _chipBorder(tester, disabled)!;
      expect(border.r, closeTo(scheme.onSurface.r, 0.01));
      expect(border.a, closeTo(0.12, 0.01));
    });

    testWidgets('filter chips toggle fill, border and selected semantics', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Chips');

      final ColorScheme scheme = _scheme(tester, find.text('Filter'));
      final Finder filter = _chip('Filter');
      final Finder filterSelected = _chip('Filter selected');

      expect(tester.widget<FilterChip>(filter).selected, isFalse);
      expect(tester.widget<FilterChip>(filterSelected).selected, isTrue);
      expect(_chipColor(tester, filter), scheme.surface);
      expect(_chipColor(tester, filterSelected), scheme.secondaryContainer);
      expect(_chipBorder(tester, filter), scheme.outlineVariant);
      expect(_chipBorder(tester, filterSelected), scheme.secondaryContainer);

      // Selected semantics are exposed by FilterChip's own Semantics node.
      expect(
        tester
            .getSemantics(filterSelected)
            .getSemanticsData()
            .flagsCollection
            .isSelected,
        Tristate.isTrue,
      );
      expect(
        tester
            .getSemantics(filter)
            .getSemanticsData()
            .flagsCollection
            .isSelected,
        Tristate.isFalse,
      );

      await tester.tap(filter);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 300));
      expect(tester.widget<FilterChip>(filter).selected, isTrue);
      expect(_chipColor(tester, filter), scheme.secondaryContainer);
      expect(_chipBorder(tester, filter), scheme.secondaryContainer);

      await tester.tap(filterSelected);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 300));
      expect(tester.widget<FilterChip>(filterSelected).selected, isFalse);
      expect(_chipColor(tester, filterSelected), scheme.surface);
    });

    testWidgets('chips expose hover, press and focus through their InkWell', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Chips');

      final Finder filter = _chip('Filter');
      final InkWell inkWell = _chipInkWell(tester, filter);
      expect(inkWell.onTap, isNotNull);
      expect(inkWell.onHover, isNotNull);
      // The chip can take keyboard focus (RawChip creates the node itself).
      expect(inkWell.canRequestFocus, isTrue);

      // Hover starts the state-layer fade.
      final TestGesture gesture = await _hover(tester, filter);
      expect(tester.binding.hasScheduledFrame, isTrue);
      await tester.pump(const Duration(milliseconds: 200));
      expect(tester.binding.hasScheduledFrame, isFalse);
      await _unhover(tester, gesture);
      await tester.pump(const Duration(milliseconds: 200));

      // Holding the chip does not toggle it; releasing does.
      final TestGesture press = await tester.startGesture(
        tester.getCenter(filter),
      );
      await tester.pump(const Duration(milliseconds: 120));
      expect(tester.widget<FilterChip>(filter).selected, isFalse);
      expect(tester.binding.hasScheduledFrame, isTrue);
      await press.up();
      await tester.pump();
      expect(tester.widget<FilterChip>(filter).selected, isTrue);
      await _pumpFor(tester, const Duration(seconds: 1));
      expect(tester.binding.hasScheduledFrame, isFalse);
    });

    testWidgets('action and input chips are inert but keep real interactions', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Chips');

      final ColorScheme scheme = _scheme(tester, find.text('Assist'));

      // Empty callbacks keep the painted surface stable while the InkWell
      // still provides hover/press feedback.
      expect(_chipColor(tester, _chip('Assist')), scheme.surface);
      await tester.tap(find.text('Assist'));
      await tester.pump();
      expect(_chipColor(tester, _chip('Assist')), scheme.surface);
      expect(_chipInkWell(tester, _chip('Assist')).onTap, isNotNull);

      expect(_chipColor(tester, _chip('Elevated')), scheme.surfaceContainerLow);
      expect(_chipColor(tester, _chip('Input')), scheme.surfaceContainerHigh);

      // The disabled chip dims through the M3 disabled tokens and has no
      // callback and therefore no tap semantics.
      final Finder disabled = _chip('Disabled');
      expect(tester.widget<ActionChip>(disabled).onPressed, isNull);
      final SemanticsData semantics = tester
          .getSemantics(disabled)
          .getSemanticsData();
      expect(semantics.hasAction(SemanticsAction.tap), isFalse);
      expect(semantics.flagsCollection.isEnabled, Tristate.isFalse);
      final Color before = _chipColor(tester, disabled)!;
      await tester.tap(disabled);
      await tester.pump();
      expect(_chipColor(tester, disabled), before);
    });
  });

  group('Segmented buttons', () {
    testWidgets('single select replaces the selection; multi select toggles', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Segmented buttons');

      // Single select starts at index 0 (Favourite), multi select at {0,2}.
      expect(find.byType(SegmentedButton<int>), findsNWidgets(2));
      expect(_segmentSelection(tester, 0), <int>{0});
      expect(_segmentSelection(tester, 1), <int>{0, 2});

      await tester.tap(find.text('Share'));
      await tester.pump();
      expect(_segmentSelection(tester, 0), <int>{1});
      expect(_segmentCheckVisible(tester, 'Favourite'), isFalse);
      expect(_segmentCheckVisible(tester, 'Share'), isTrue);

      await tester.tap(find.text('Favourite'));
      await tester.pump();
      expect(_segmentSelection(tester, 0), <int>{0});

      // Multi select toggles one index at a time and may even end up empty.
      await tester.tap(find.text('Italic'));
      await tester.pump();
      expect(_segmentSelection(tester, 1), <int>{0, 1, 2});
      await tester.tap(find.text('Bold'));
      await tester.pump();
      expect(_segmentSelection(tester, 1), <int>{1, 2});
    });

    testWidgets('geometry keeps the Rust 48/40 dp and reserved check slot', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Segmented buttons');

      final Finder single = _segmentedButton(0);
      // 48 dp tap target with a 40 dp visual surface (Rust constants).
      expect(tester.getSize(single).height, 48);
      final Finder favourite = _segmentButton('Favourite');
      expect(tester.getSize(favourite).height, 48);

      // Rust lays every segment out at the widest intrinsic width, so all
      // segments of a group share one width.
      final double favouriteWidth = tester.getSize(favourite).width;
      for (final String label in <String>['Share', 'More']) {
        expect(
          tester.getSize(_segmentButton(label)).width,
          moreOrLessEquals(favouriteWidth),
          reason: label,
        );
      }
      expect(favouriteWidth, greaterThan(48));

      // The connected bar carries a 1 dp outline (12 % `onSurface` when
      // disabled); selected segments only add their secondaryContainer fill.
      final SegmentedButton<int> group = tester.widget<SegmentedButton<int>>(
        single,
      );
      final ColorScheme scheme = _scheme(tester, single);
      expect(
        group.style!.side!.resolve(<WidgetState>{})!.color,
        scheme.outline,
      );
      final Color disabledSide = group.style!.side!.resolve(<WidgetState>{
        WidgetState.disabled,
      })!.color;
      expect(disabledSide.r, closeTo(scheme.onSurface.r, 0.01));
      expect(disabledSide.a, closeTo(0.12, 0.01));

      // The checkmark keeps its 18 dp slot even while hidden.
      final Finder checkSlot = find
          .descendant(of: favourite, matching: find.byType(Visibility))
          .first;
      final Visibility visibility = tester.widget<Visibility>(checkSlot);
      expect(visibility.maintainSize, isTrue);
      expect(visibility.visible, isTrue);
      expect(
        tester.getSize(
          find.descendant(of: favourite, matching: find.byType(Icon)).first,
        ),
        const Size(18, 18),
      );

      // Unselected segments show their own icon (not Flutter's selectedIcon,
      // which would replace it); selected Favourite shows the checkmark in the
      // trailing slot.
      expect(
        find.descendant(
          of: _segmentButton('Share'),
          matching: find.byIcon(Icons.share),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(of: favourite, matching: find.byIcon(Icons.check)),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: _segmentButton('More'),
          matching: find.byType(Visibility),
        ),
        findsOneWidget,
      );
    });

    testWidgets('segments expose hover, press, focus and selected semantics', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Segmented buttons');

      final Finder share = _segmentButton('Share');
      // TextButton/InkWell provide the M3 state layer.
      final InkWell inkWell = tester.widget<InkWell>(
        find.descendant(of: share, matching: find.byType(InkWell)).first,
      );
      expect(inkWell.statesController, isNotNull);
      expect(inkWell.canRequestFocus, isTrue);

      final TestGesture hover = await _hover(tester, find.text('Share'));
      await tester.pump();
      expect(_inkWellHovered(tester, share), isTrue);
      await _unhover(tester, hover);
      await tester.pump(const Duration(milliseconds: 250));
      expect(_inkWellHovered(tester, share), isFalse);

      // Selected semantics come from SegmentedButton's own Semantics wrapper
      // (segmented_button.dart:651-657).
      expect(
        tester
            .getSemantics(find.text('Favourite').first)
            .getSemanticsData()
            .flagsCollection
            .isSelected,
        Tristate.isTrue,
      );
      expect(
        tester
            .getSemantics(find.text('Share').first)
            .getSemanticsData()
            .flagsCollection
            .isSelected,
        Tristate.isFalse,
      );

      // Holding the segment does not change the selection; releasing does.
      final TestGesture press = await tester.startGesture(
        tester.getCenter(find.text('Share')),
      );
      await tester.pump(const Duration(milliseconds: 120));
      expect(_segmentSelection(tester, 0), <int>{0});
      expect(tester.binding.hasScheduledFrame, isTrue);
      await press.up();
      await tester.pump();
      expect(_segmentSelection(tester, 0), <int>{1});
      await _pumpFor(tester, const Duration(seconds: 1));
      expect(tester.binding.hasScheduledFrame, isFalse);
    });
  });

  group('Sliders', () {
    testWidgets('continuous slider follows taps and drags and clamps to '
        'min/max', (WidgetTester tester) async {
      await _pumpSection(tester, 'Sliders');

      final Finder slider = find.byType(Slider).at(0);
      expect(tester.getSize(slider), const Size(240, 48));
      expect(tester.widget<Slider>(slider).min, 0.0);
      expect(tester.widget<Slider>(slider).max, 100.0);
      expect(tester.widget<Slider>(slider).value, 40.0);

      // With `padding: EdgeInsets.zero` the track spans the full 240 dp
      // (slider_parts.dart:244-250), so local x maps linearly to [min, max].
      final Offset topLeft = tester.getTopLeft(slider);
      await tester.tapAt(topLeft + const Offset(180, 24));
      await tester.pump();
      expect(tester.widget<Slider>(slider).value, 75.0);
      await tester.tapAt(topLeft + const Offset(12, 24));
      await tester.pump();
      expect(tester.widget<Slider>(slider).value, 5.0);

      // Drags accumulate `primaryDelta` onto the value at drag start
      // (slider.dart:1714-1736) and `_discretize` clamps to [0, 1].
      await tester.dragFrom(tester.getCenter(slider), const Offset(1000, 0));
      await tester.pump();
      expect(tester.widget<Slider>(slider).value, 100.0);

      await tester.dragFrom(tester.getCenter(slider), const Offset(-1000, 0));
      await tester.pump();
      expect(tester.widget<Slider>(slider).value, 0.0);

      // Drag start/end are wired now; the callbacks are safe to invoke.
      final Slider widget = tester.widget<Slider>(slider);
      expect(widget.onChangeStart, isNotNull);
      expect(widget.onChangeEnd, isNotNull);
      widget.onChangeStart!(widget.value);
      widget.onChangeEnd!(widget.value);
      await tester.pump();
      expect(tester.widget<Slider>(slider).value, 0.0);
      expect(tester.binding.hasScheduledFrame, isFalse);
    });

    testWidgets('discrete slider snaps to its five divisions', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Sliders');

      final Finder slider = find.byType(Slider).at(1);
      expect(tester.widget<Slider>(slider).divisions, 5);
      expect(tester.widget<Slider>(slider).label, '40');

      // A discrete rounded track reserves half the 6 dp track height at both
      // ends (slider.dart:1312-1313, 1631-1642): value = (x - 3) / 234.
      final Offset topLeft = tester.getTopLeft(slider);
      await tester.tapAt(topLeft + const Offset(143.4, 24));
      await tester.pump();
      expect(tester.widget<Slider>(slider).value, 60.0);
      expect(tester.widget<Slider>(slider).label, '60');

      // Exactly halfway between 0.4 and 0.6 rounds up to 0.6
      // (`_discretize` uses round(), slider.dart:1645-1651).
      await tester.tapAt(topLeft + const Offset(120, 24));
      await tester.pump();
      expect(tester.widget<Slider>(slider).value, 60.0);

      await tester.tapAt(topLeft + const Offset(49.8, 24));
      await tester.pump();
      expect(tester.widget<Slider>(slider).value, 20.0);
      expect(tester.widget<Slider>(slider).label, '20');

      expect(tester.widget<Slider>(slider).onChangeStart, isNotNull);
      expect(tester.widget<Slider>(slider).onChangeEnd, isNotNull);
    });

    testWidgets('centered, icon and labelled sliders use their own ranges', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Sliders');

      // Centered: min -1, max 1.
      final Finder centered = find.byType(Slider).at(2);
      await _show(tester, centered);
      expect(tester.widget<Slider>(centered).min, -1.0);
      expect(tester.widget<Slider>(centered).max, 1.0);
      await tester.tapAt(tester.getTopLeft(centered) + const Offset(180, 24));
      await tester.pump();
      expect(tester.widget<Slider>(centered).value, 0.5);

      // With icon: Rust's `inset_icon()` only stores a flag, so the Flutter
      // preview deliberately draws no icon.
      final Finder iconSlider = find.byType(Slider).at(3);
      await _show(tester, iconSlider);
      final Finder iconSliderBox = find
          .ancestor(of: iconSlider, matching: find.byType(SizedBox))
          .first;
      expect(
        find.descendant(of: iconSliderBox, matching: find.byType(Icon)),
        findsNothing,
      );
      await tester.tapAt(tester.getTopLeft(iconSlider) + const Offset(120, 24));
      await tester.pump();
      expect(tester.widget<Slider>(iconSlider).value, 50.0);

      // With value label: divisions 10, snapping in 10 % steps.
      final Finder labelSlider = find.byType(Slider).at(4);
      await _show(tester, labelSlider);
      expect(tester.widget<Slider>(labelSlider).divisions, 10);
      await tester.tapAt(
        tester.getTopLeft(labelSlider) + const Offset(49.8, 24),
      );
      await tester.pump();
      expect(tester.widget<Slider>(labelSlider).value, 20.0);
      expect(tester.widget<Slider>(labelSlider).label, '20');
    });

    testWidgets('disabled slider ignores tap, drag and change callbacks', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Sliders');

      final Finder slider = find.byType(Slider).at(5);
      await _show(tester, slider);
      expect(tester.widget<Slider>(slider).onChanged, isNull);
      expect(tester.widget<Slider>(slider).onChangeStart, isNull);
      expect(tester.widget<Slider>(slider).onChangeEnd, isNull);
      expect(tester.widget<Slider>(slider).value, 30.0);

      await tester.tapAt(tester.getTopLeft(slider) + const Offset(180, 24));
      await tester.pump();
      await tester.dragFrom(tester.getCenter(slider), const Offset(-100, 0));
      await tester.pump();
      expect(tester.widget<Slider>(slider).value, 30.0);
    });

    testWidgets('vertical slider maps vertical drags to its value', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Sliders');

      final Finder slider = find.byType(Slider).at(6);
      await _show(tester, slider);
      // Three quarter turns rotate a 240x48 slider into a 48x240 box.
      expect(tester.getSize(find.byType(RotatedBox)), const Size(48, 240));
      expect(tester.getSize(slider), const Size(240, 48));
      expect(tester.widget<Slider>(slider).value, 65.0);
      expect(tester.widget<Slider>(slider).onChangeStart, isNotNull);
      expect(tester.widget<Slider>(slider).onChangeEnd, isNotNull);

      await tester.dragFrom(tester.getCenter(slider), const Offset(0, -40));
      await tester.pump();
      // The drag starts at the centre (50) and adds 40 / 240 * 100.
      expect(tester.widget<Slider>(slider).value, closeTo(200 / 3, 1e-9));

      await tester.dragFrom(tester.getCenter(slider), const Offset(0, 40));
      await tester.pump();
      expect(tester.widget<Slider>(slider).value, closeTo(100 / 3, 1e-9));
    });

    testWidgets('range slider moves each thumb and enforces the 8 dp '
        'separation', (WidgetTester tester) async {
      await _pumpSection(tester, 'Sliders');

      final Finder range = find.byType(RangeSlider).first;
      await _show(tester, range);
      expect(tester.getSize(range), const Size(240, 48));
      expect(
        tester.widget<RangeSlider>(range).values,
        const RangeValues(20, 80),
      );
      expect(tester.widget<RangeSlider>(range).divisions, isNull);

      // The range track is inset by half a 20 dp thumb on both sides,
      // giving a 220 dp gesture width. Start thumb centre = 10 + 0.2 * 220.
      final Offset topLeft = tester.getTopLeft(range);
      await tester.dragFrom(
        topLeft + const Offset(54, 24),
        const Offset(22, 0),
      );
      await tester.pump();
      expect(
        tester.widget<RangeSlider>(range).values,
        const RangeValues(30, 80),
      );

      // End thumb centre = 10 + 0.8 * 220 = 186.
      await tester.dragFrom(
        topLeft + const Offset(186, 24),
        const Offset(22, 0),
      );
      await tester.pump();
      expect(
        tester.widget<RangeSlider>(range).values,
        const RangeValues(30, 90),
      );

      expect(tester.widget<RangeSlider>(range).onChangeStart, isNotNull);
      expect(tester.widget<RangeSlider>(range).onChangeEnd, isNotNull);
    });

    testWidgets('range thumbs clamp at the ends and to the 8 dp minimum '
        'separation', (WidgetTester tester) async {
      await _pumpSection(tester, 'Sliders');

      Finder range = find.byType(RangeSlider).first;
      await _show(tester, range);
      Offset topLeft = tester.getTopLeft(range);
      await tester.dragFrom(
        topLeft + const Offset(54, 24),
        const Offset(1000, 0),
      );
      await tester.pump();
      RangeValues clamped = tester.widget<RangeSlider>(range).values;
      expect(clamped.start, moreOrLessEquals(80 - 8 / 220 * 100));
      expect(clamped.end, 80.0);

      // Fresh gallery: dragging the end before the start clamps to
      // `start + 8 dp`.
      await tester.pumpWidget(
        const GalleryApp(
          key: ValueKey<String>('interaction-selection-range-clamp'),
          sectionFilter: 'Sliders',
          initialReducedMotion: false,
        ),
      );
      await tester.pump();
      range = find.byType(RangeSlider).first;
      await _show(tester, range);
      topLeft = tester.getTopLeft(range);
      await tester.dragFrom(
        topLeft + const Offset(186, 24),
        const Offset(-1000, 0),
      );
      await tester.pump();
      clamped = tester.widget<RangeSlider>(range).values;
      expect(clamped.start, 20.0);
      expect(clamped.end, moreOrLessEquals(20 + 8 / 220 * 100));

      final double endX = 10 + clamped.end / 100 * 220;
      await tester.dragFrom(
        tester.getTopLeft(range) + Offset(endX, 24),
        const Offset(1000, 0),
      );
      await tester.pump();
      expect(tester.widget<RangeSlider>(range).values.end, 100.0);
    });

    testWidgets('slider animations settle and leave no scheduled frames', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Sliders');

      final Finder continuous = find.byType(Slider).at(0);
      final Offset topLeft = tester.getTopLeft(continuous);
      await tester.tapAt(topLeft + const Offset(180, 24));
      await tester.pump();
      expect(tester.widget<Slider>(continuous).value, 75.0);
      expect(tester.binding.hasScheduledFrame, isFalse);

      final Finder discrete = find.byType(Slider).at(1);
      final Offset discreteTopLeft = tester.getTopLeft(discrete);
      final Offset sixty = discreteTopLeft + const Offset(143.4, 24);
      await tester.tapAt(sixty);
      await tester.pump();
      expect(tester.widget<Slider>(discrete).value, 60.0);
      await tester.pump(const Duration(milliseconds: 400));
      expect(tester.binding.hasScheduledFrame, isFalse);

      final TestGesture gesture = await tester.startGesture(sixty);
      await tester.pump(const Duration(milliseconds: 120));
      expect(tester.binding.hasScheduledFrame, isTrue);
      await tester.pump(const Duration(milliseconds: 150));
      expect(tester.binding.hasScheduledFrame, isFalse);

      await gesture.up();
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 300));
      expect(tester.binding.hasScheduledFrame, isFalse);

      await tester.pump(const Duration(milliseconds: 120));
      expect(tester.binding.hasScheduledFrame, isTrue);
      await tester.pump(const Duration(milliseconds: 200));
      expect(tester.binding.hasScheduledFrame, isFalse);
      expect(tester.widget<Slider>(discrete).value, 60.0);
    });

    testWidgets('value indicators cover continuous and discrete sliders', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Sliders');

      expect(find.byType(Slider), findsNWidgets(8));
      expect(find.byType(RangeSlider), findsNWidgets(2));

      // The discrete variant reserves the label bubble through its divisions.
      final Finder discrete = find.byType(Slider).at(4);
      await _show(tester, discrete);
      expect(tester.widget<Slider>(discrete).divisions, 10);
      expect(tester.widget<Slider>(discrete).label, '64');

      // The continuous variant asks for the same bubble on drag.
      final Finder indicator = find.byType(Slider).at(7);
      await _show(tester, indicator);
      expect(tester.widget<Slider>(indicator).divisions, isNull);
      expect(tester.widget<Slider>(indicator).label, '72');
      expect(
        tester.widget<Slider>(indicator).showValueIndicator,
        ShowValueIndicator.onDrag,
      );

      // Range sliders keep the continuous and the discrete variant side by
      // side; only the discrete one shows the label bubble by default.
      final Finder range = find.byType(RangeSlider).first;
      expect(tester.widget<RangeSlider>(range).divisions, isNull);
      expect(tester.widget<RangeSlider>(range).labels, isNotNull);
      final Finder discreteRange = find.byType(RangeSlider).at(1);
      await _show(tester, discreteRange);
      expect(tester.widget<RangeSlider>(discreteRange).divisions, 5);
      expect(
        tester.widget<RangeSlider>(discreteRange).labels,
        const RangeLabels('20', '80'),
      );

      await tester.pump(const Duration(milliseconds: 300));
      expect(tester.binding.hasScheduledFrame, isFalse);
    });
  });

  group('Menus', () {
    /// The panel of [name] rendered in the section flow.
    Finder panel(String name) =>
        find.byKey(ValueKey<String>('selection-menu-panel-$name'));

    /// The caption row that opens and closes [name].
    Finder toggle(String name) =>
        find.byKey(ValueKey<String>('selection-menu-toggle-$name'));

    Finder sectionBox() => find
        .ancestor(of: find.text('Menus'), matching: find.byType(Container))
        .first;

    Future<void> tapToggle(WidgetTester tester, String name) async {
      await tester.tap(toggle(name));
      await tester.pump();
    }

    /// Taps a menu row and lets MenuItemButton's post-frame `onPressed` run
    /// (menu_anchor.dart:1378-1383).
    Future<void> activate(WidgetTester tester, String label) async {
      final Finder row = find.widgetWithText(MenuItemButton, label);
      await _showCentered(tester, row);
      await tester.tap(row);
      await tester.pump();
      await tester.pump();
    }

    /// The [Material] surface of [name].
    Material panelMaterial(WidgetTester tester, String name) =>
        tester.widget<Material>(
          find
              .descendant(of: panel(name), matching: find.byType(Material))
              .first,
        );

    testWidgets('menus are open in the flow with the Rust panel geometry', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Menus');

      // The five real `DropdownMenu`s each own a `MenuAnchor`; the three
      // inline menu panels stay in the flow and never close when the gallery
      // scrolls.
      expect(find.byType(MenuAnchor), findsNWidgets(5));
      expect(find.byType(MenuController), findsNothing);
      expect(find.text('Open menu'), findsNothing);
      // 10 inline rows plus the 12 invisible entry buttons that the dropdown
      // bodies keep for their preferred-width measurement.
      expect(find.byType(MenuItemButton), findsNWidgets(22));

      // All three panels are visible at rest, in Rust order.
      expect(panel('Dropdown menu'), findsOneWidget);
      expect(panel('Vibrant menu'), findsOneWidget);
      expect(panel('Expressive menu'), findsOneWidget);
      for (final String label in <String>[
        'New window',
        'Open',
        'Save',
        'Delete',
        'Cut',
        'Copy',
        'Paste',
        'Home',
        'Profile',
        'Settings',
      ]) {
        expect(find.text(label), findsOneWidget, reason: label);
      }
      expect(find.byType(Divider), findsOneWidget);

      // The Rust section now adds the dropdown group above the menu columns;
      // only the inline panel geometry stays at the documented sizes.
      final double sectionHeight = tester.getSize(sectionBox()).height;
      expect(sectionHeight, greaterThan(709));

      // 280 dp panels, 8 + 8 padding, 48 dp rows, 1 dp divider.
      expect(tester.getSize(panel('Dropdown menu')), const Size(280, 209));
      expect(tester.getSize(panel('Vibrant menu')), const Size(280, 160));
      expect(tester.getSize(panel('Expressive menu')), const Size(280, 176));

      // The body is lifted 5 dp onto the Rust rows (Inter's title line box is
      // 5 dp taller); the translate does not change the section height.
      final Transform lift = tester.widget<Transform>(
        find
            .ancestor(
              of: panel('Dropdown menu'),
              matching: find.byType(Transform),
            )
            .first,
      );
      expect(lift.transform.getTranslation().y, -5);

      final Finder open = find.widgetWithText(MenuItemButton, 'Open');
      expect(tester.getSize(open), const Size(264, 48));

      final ColorScheme scheme = _scheme(tester, panel('Dropdown menu'));
      final Material standard = panelMaterial(tester, 'Dropdown menu');
      expect(standard.color, scheme.surfaceContainer);
      expect(standard.elevation, 3);
      final RoundedRectangleBorder standardShape =
          standard.shape! as RoundedRectangleBorder;
      expect(standardShape.borderRadius, BorderRadius.circular(4));
      expect(standardShape.side.color, scheme.outlineVariant);

      final Material vibrant = panelMaterial(tester, 'Vibrant menu');
      expect(vibrant.color, scheme.secondaryContainer);
      final RoundedRectangleBorder vibrantShape =
          vibrant.shape! as RoundedRectangleBorder;
      expect(vibrantShape.borderRadius, BorderRadius.circular(4));
      expect(vibrantShape.side.color, scheme.outline);

      // The expressive variant uses the 12 dp radius and an 8 dp row gap
      // (48 dp row -> 56 dp pitch).
      final Material expressive = panelMaterial(tester, 'Expressive menu');
      expect(
        (expressive.shape! as RoundedRectangleBorder).borderRadius,
        BorderRadius.circular(12),
      );
      final double homeY = tester.getCenter(find.text('Home')).dy;
      final double profileY = tester.getCenter(find.text('Profile')).dy;
      expect(profileY - homeY, moreOrLessEquals(56));

      // Rust marks the first dropdown entry as selected; the other rows are
      // not selected. Delete is the disabled row.
      expect(
        tester
            .getSemantics(find.widgetWithText(MenuItemButton, 'New window'))
            .getSemanticsData()
            .flagsCollection
            .isSelected,
        Tristate.isTrue,
      );
      expect(
        tester.getSemantics(open).getSemanticsData().flagsCollection.isSelected,
        Tristate.isFalse,
      );
      final Finder delete = find.widgetWithText(MenuItemButton, 'Delete');
      final SemanticsData disabled = tester
          .getSemantics(delete)
          .getSemanticsData();
      expect(disabled.hasAction(SemanticsAction.tap), isFalse);
      expect(disabled.flagsCollection.isEnabled, Tristate.isFalse);
    });

    testWidgets('dropdown menus expose icons, helper, error and disabled', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Menus');

      expect(find.byType(DropdownMenu<String>), findsNWidgets(5));
      for (final String id in <String>[
        'enabled',
        'leading',
        'helper',
        'error',
        'disabled',
      ]) {
        expect(_dropdown(id), findsOneWidget, reason: id);
      }

      final DropdownMenu<String> enabled = tester.widget<DropdownMenu<String>>(
        _dropdown('enabled'),
      );
      expect(enabled.enabled, isTrue);
      expect(enabled.width, 280);
      expect(enabled.dropdownMenuEntries.length, 3);

      final DropdownMenu<String> leading = tester.widget<DropdownMenu<String>>(
        _dropdown('leading'),
      );
      expect((leading.leadingIcon! as Icon).icon, Icons.person);
      expect(
        leading.dropdownMenuEntries.every(
          (DropdownMenuEntry<String> entry) => entry.leadingIcon != null,
        ),
        isTrue,
      );

      // Helper and error text are real InputDecoration slots, matching the
      // caption rows the Rust crate spawns below its unsupported trigger.
      final DropdownMenu<String> helper = tester.widget<DropdownMenu<String>>(
        _dropdown('helper'),
      );
      expect(helper.helperText, 'Helper text');
      expect(find.text('Helper text'), findsOneWidget);
      final DropdownMenu<String> error = tester.widget<DropdownMenu<String>>(
        _dropdown('error'),
      );
      expect(error.errorText, 'Error text');
      expect(find.text('Error text'), findsOneWidget);

      final DropdownMenu<String> disabled = tester.widget<DropdownMenu<String>>(
        _dropdown('disabled'),
      );
      expect(disabled.enabled, isFalse);
      // The disabled body still measures its invisible entries, but tapping it
      // must never open the overlay (one hidden + zero visible items).
      expect(find.widgetWithText(MenuItemButton, 'Blocked'), findsOneWidget);
      await tester.tap(_dropdown('disabled'));
      await tester.pump();
      await _pumpFor(tester, const Duration(milliseconds: 400));
      expect(find.widgetWithText(MenuItemButton, 'Blocked'), findsOneWidget);

      // The enabled dropdown opens on a trigger tap and writes the chosen
      // label back into its text field.
      await tester.tap(_dropdown('enabled'));
      await tester.pump();
      await _pumpFor(tester, const Duration(milliseconds: 400));
      expect(find.widgetWithText(MenuItemButton, 'Gamma'), findsNWidgets(2));
      await tester.tap(find.widgetWithText(MenuItemButton, 'Gamma').last);
      await tester.pump();
      await tester.pump();
      final TextField enabledField = tester.widget<TextField>(
        find.descendant(
          of: _dropdown('enabled'),
          matching: find.byType(TextField),
        ),
      );
      expect(enabledField.controller!.text, 'Gamma');
      await _pumpFor(tester, const Duration(milliseconds: 400));
      expect(tester.binding.hasScheduledFrame, isFalse);

      // The leading-icon dropdown keeps its prefix icon after a selection.
      await tester.tap(_dropdown('leading'));
      await tester.pump();
      await _pumpFor(tester, const Duration(milliseconds: 400));
      await tester.tap(find.widgetWithText(MenuItemButton, 'Sign out').last);
      await tester.pump();
      await tester.pump();
      final TextField leadingField = tester.widget<TextField>(
        find.descendant(
          of: _dropdown('leading'),
          matching: find.byType(TextField),
        ),
      );
      expect(leadingField.controller!.text, 'Sign out');
      expect(
        (tester.widget<DropdownMenu<String>>(_dropdown('leading')).leadingIcon!
                as Icon)
            .icon,
        Icons.person,
      );
      await _pumpFor(tester, const Duration(milliseconds: 400));
      expect(tester.binding.hasScheduledFrame, isFalse);
    });

    testWidgets('the caption toggle collapses and restores the panel', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Menus');
      final double initialHeight = tester.getSize(sectionBox()).height;
      expect(initialHeight, greaterThan(709));
      expect(find.byType(MenuItemButton), findsNWidgets(22));

      // Closing the first menu removes its 209 dp panel plus the 10 dp caption
      // gap; the other two panels stay in the flow.
      await tapToggle(tester, 'Dropdown menu');
      expect(panel('Dropdown menu'), findsNothing);
      expect(find.byType(MenuItemButton), findsNWidgets(18));
      expect(find.text('New window'), findsNothing);
      expect(tester.getSize(sectionBox()).height, initialHeight - 219);
      // The collapsed caption exposes the expand chevron.
      expect(
        find.descendant(
          of: toggle('Dropdown menu'),
          matching: find.byIcon(Icons.expand_more),
        ),
        findsOneWidget,
      );

      // Reopening restores the real rows and the Rust section height.
      await tapToggle(tester, 'Dropdown menu');
      expect(panel('Dropdown menu'), findsOneWidget);
      expect(find.byType(MenuItemButton), findsNWidgets(22));
      expect(tester.getSize(sectionBox()).height, initialHeight);
      expect(
        find.descendant(
          of: toggle('Dropdown menu'),
          matching: find.byIcon(Icons.expand_more),
        ),
        findsNothing,
      );
    });

    testWidgets('rows expose hover, press focus and close on activation', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Menus');

      final Finder open = find.widgetWithText(MenuItemButton, 'Open');
      final Finder delete = find.widgetWithText(MenuItemButton, 'Delete');
      final FocusNode openFocus = tester
          .widget<TextButton>(
            find.descendant(of: open, matching: find.byType(TextButton)),
          )
          .focusNode!;
      final FocusNode deleteFocus = tester
          .widget<TextButton>(
            find.descendant(of: delete, matching: find.byType(TextButton)),
          )
          .focusNode!;
      expect(openFocus.hasFocus, isFalse);
      expect(deleteFocus.hasFocus, isFalse);

      // The menu section is taller than the viewport; centre the row so the
      // pointer does not land on the sticky top bar.
      await _showCentered(tester, open);

      // Hovering an enabled row requests focus and paints the state layer
      // (menu_anchor.dart:1343-1365); the disabled row stays inert.
      final TestGesture hover = await _hover(tester, open);
      await tester.pump();
      expect(openFocus.hasFocus, isTrue);
      expect(_inkWellHovered(tester, open), isTrue);
      await hover.moveTo(tester.getCenter(delete));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 50));
      expect(deleteFocus.hasFocus, isFalse);
      await _unhover(tester, hover);
      await tester.pump(const Duration(milliseconds: 200));
      expect(_inkWellHovered(tester, open), isFalse);

      // Holding a row keeps the menu open; releasing activates it and the M3
      // menu closes while the chosen row keeps its `selected` semantics.
      final TestGesture press = await tester.startGesture(
        tester.getCenter(open),
      );
      await tester.pump(const Duration(milliseconds: 120));
      expect(panel('Dropdown menu'), findsOneWidget);
      await press.up();
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 50));
      expect(panel('Dropdown menu'), findsNothing);
      expect(find.byType(MenuItemButton), findsNWidgets(18));
      await _pumpFor(tester, const Duration(milliseconds: 400));
      expect(tester.binding.hasScheduledFrame, isFalse);

      await tapToggle(tester, 'Dropdown menu');
      expect(
        tester.getSemantics(open).getSemanticsData().flagsCollection.isSelected,
        Tristate.isTrue,
      );
      expect(
        tester
            .getSemantics(find.widgetWithText(MenuItemButton, 'New window'))
            .getSemanticsData()
            .flagsCollection
            .isSelected,
        Tristate.isFalse,
      );
    });

    testWidgets('disabled rows ignore taps and keep the panel open', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Menus');

      final Finder delete = find.widgetWithText(MenuItemButton, 'Delete');
      expect(tester.widget<MenuItemButton>(delete).onPressed, isNull);

      await activate(tester, 'Delete');
      expect(panel('Dropdown menu'), findsOneWidget);
      expect(find.byType(MenuItemButton), findsNWidgets(22));
      expect(
        tester
            .getSemantics(find.widgetWithText(MenuItemButton, 'New window'))
            .getSemanticsData()
            .flagsCollection
            .isSelected,
        Tristate.isTrue,
      );

      // Enabled rows still activate: the menu then closes on selection.
      await activate(tester, 'Save');
      expect(panel('Dropdown menu'), findsNothing);
      await tapToggle(tester, 'Dropdown menu');
      expect(
        tester
            .getSemantics(find.widgetWithText(MenuItemButton, 'Save'))
            .getSemanticsData()
            .flagsCollection
            .isSelected,
        Tristate.isTrue,
      );
      await _pumpFor(tester, const Duration(seconds: 1));
      expect(tester.binding.hasScheduledFrame, isFalse);
    });
  });

  group('Date pickers', () {
    testWidgets('calendar days are real and move the selection', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Date pickers');

      // Three inline calendars (docked, modal and the interactive range card).
      expect(find.byType(CalendarDatePicker), findsNWidgets(3));
      expect(find.text('2026-06'), findsNWidgets(3));
      expect(find.byType(DateRangePickerDialog), findsNothing);

      // All Rust date-picker cards are 368 dp wide.
      expect(_dateCardWidth(tester, 'docked'), 368);
      expect(_dateCardWidth(tester, 'modal'), 368);
      expect(_dateCardWidth(tester, 'range'), 368);

      await _show(tester, _calendar(0));
      final ColorScheme scheme = _scheme(tester, _calendar(0));
      final Finder day15 = _day(0, '15');
      final Finder day16 = _day(0, '16');
      expect(_dayColor(tester, day15), scheme.onPrimary);
      expect(_dayColor(tester, day16), scheme.onSurface);
      // The 342 dp calendar keeps Flutter's landscape grid padding of 8 dp on
      // each side, so a column is (342 - 16) / 7 = 46.571 dp wide.
      expect(tester.getSize(_calendar(0)).width, 342);

      // The day cell is wrapped in a real InkResponse.
      expect(
        find.ancestor(of: day16, matching: find.byType(InkResponse)),
        findsOneWidget,
      );

      await tester.tap(day16);
      await tester.pump();
      expect(_dayColor(tester, day15), scheme.onSurface);
      expect(_dayColor(tester, day16), scheme.onPrimary);
    });

    testWidgets('cards, grid and elevation match the Rust geometry', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Date pickers');

      // M3 elevation: the docked surface is level 0 like the crate, the two
      // modal surfaces keep the gallery's level-3 elevation.
      const Map<String, double> elevations = <String, double>{
        'docked': 0,
        'modal': 3,
        'range': 3,
      };
      for (final MapEntry<String, double> entry in elevations.entries) {
        final Finder card = find
            .descendant(
              of: find.byKey(ValueKey<String>('selection-date-${entry.key}')),
              matching: find.byType(Material),
            )
            .first;
        expect(tester.getSize(card), const Size(368, 424));
        expect(tester.widget<Material>(card).elevation, entry.value);
      }

      // Flutter's calendar is 52 dp header + 7 * 42 dp landscape rows.
      expect(tester.getSize(_calendar(0)), const Size(342, 346));

      // Seven columns share the 326 dp grid width, and the day circle is
      // clipped to the 42 dp row height.
      final Finder ink15 = find
          .ancestor(of: _day(0, '15'), matching: find.byType(InkResponse))
          .first;
      final Size cell = tester.getSize(ink15);
      expect(cell.width, moreOrLessEquals(326 / 7, epsilon: 0.01));
      expect(cell.height, 42);

      // Three 424 dp cards plus three 14 dp captions and five 10 dp body gaps
      // inside the section's 32 dp padding, 2 dp border and 24 dp title row.
      final Finder section = find
          .ancestor(
            of: _calendar(0),
            matching: find.byWidgetPredicate(
              (Widget widget) =>
                  widget is Container &&
                  widget.padding == const EdgeInsets.all(16),
            ),
          )
          .first;
      expect(tester.getSize(section).height, 1434);
    });

    testWidgets('month arrows page the calendar with a 200 ms transition', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Date pickers');
      await _show(tester, _calendar(0));

      final Finder nextMonth = find.descendant(
        of: _calendar(0),
        matching: find.byTooltip('Next month'),
      );
      expect(nextMonth, findsOneWidget);

      await tester.tap(nextMonth);
      await tester.pump();
      // `_monthScrollDuration` is 200 ms (calendar_date_picker.dart:29); the
      // headline still shows the old month mid-animation.
      expect(
        find.descendant(of: _calendar(0), matching: find.text('2026-07')),
        findsNothing,
      );
      await tester.pump(const Duration(milliseconds: 100));
      await tester.pump(const Duration(milliseconds: 120));
      expect(
        find.descendant(of: _calendar(0), matching: find.text('2026-07')),
        findsOneWidget,
      );
      await _pumpFor(tester, const Duration(seconds: 1));
      expect(tester.binding.hasScheduledFrame, isFalse);
    });

    testWidgets('hover and press on a day use the real picker InkResponse', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Date pickers');
      await _show(tester, _calendar(0));

      final Finder day20 = _day(0, '20');
      final Finder inkResponse = find
          .ancestor(of: day20, matching: find.byType(InkResponse))
          .first;
      expect(tester.widget<InkResponse>(inkResponse).onTap, isNotNull);

      final TestGesture hover = await _hover(tester, day20);
      expect(tester.binding.hasScheduledFrame, isTrue);
      await tester.pump(const Duration(milliseconds: 200));
      expect(tester.binding.hasScheduledFrame, isFalse);
      await _unhover(tester, hover);
      await tester.pump(const Duration(milliseconds: 200));

      // Holding does not select; tapping does.
      final TestGesture press = await tester.startGesture(
        tester.getCenter(day20),
      );
      await tester.pump(const Duration(milliseconds: 120));
      final ColorScheme scheme = _scheme(tester, day20);
      expect(_dayColor(tester, _day(0, '15')), scheme.onPrimary);
      await press.up();
      await tester.pump();
      expect(_dayColor(tester, _day(0, '20')), scheme.onPrimary);
      await _pumpFor(tester, const Duration(seconds: 1));
      expect(tester.binding.hasScheduledFrame, isFalse);
    });

    testWidgets('OK commits and Cancel restores the selected day', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Date pickers');
      await _show(tester, _calendar(0));

      final Finder card = _calendarCard(0);
      final Finder ok = find.descendant(
        of: card,
        matching: find.widgetWithText(TextButton, 'OK'),
      );
      final Finder cancel = find.descendant(
        of: card,
        matching: find.widgetWithText(TextButton, 'Cancel'),
      );
      expect(tester.widget<TextButton>(ok).onPressed, isNotNull);
      expect(tester.widget<TextButton>(cancel).onPressed, isNotNull);

      // Select 16 and commit it.
      await tester.tap(_day(0, '16'));
      await tester.pump();
      await tester.tap(ok);
      await tester.pump();

      // Select 10, then Cancel restores the committed 16.
      await tester.tap(_day(0, '10'));
      await tester.pump();
      await tester.tap(cancel);
      await tester.pump();
      final ColorScheme scheme = _scheme(tester, _calendar(0));
      expect(_dayColor(tester, _day(0, '16')), scheme.onPrimary);
      expect(_dayColor(tester, _day(0, '10')), scheme.onSurface);
    });

    testWidgets('range card keeps the Rust geometry and is interactive', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Date pickers');
      expect(find.text('Select range'), findsNothing);
      expect(find.byType(DateRangePickerDialog), findsNothing);

      final Finder range = _calendar(2);
      await _show(tester, range);
      final ColorScheme scheme = _scheme(tester, range);
      const ValueKey<String> rangeKey = ValueKey<String>(
        'selection-date-range',
      );

      // Rust preselects 2026-06-10..2026-06-18 and fills only the endpoints.
      expect(_dayColor(tester, _day(2, '10')), scheme.onPrimary);
      expect(_dayColor(tester, _day(2, '18')), scheme.onPrimary);
      expect(_dayColor(tester, _day(2, '12')), scheme.onSurface);

      // First tap starts a new range: only 12 is filled.
      await tester.tap(_day(2, '12'));
      await tester.pump();
      expect(_dayColor(tester, _day(2, '12')), scheme.onPrimary);
      expect(_dayColor(tester, _day(2, '10')), scheme.onSurface);
      expect(_dayColor(tester, _day(2, '18')), scheme.onSurface);

      // Second tap closes the range: 12 and 16 are filled.
      await tester.tap(_day(2, '16'));
      await tester.pump();
      expect(_dayColor(tester, _day(2, '12')), scheme.onPrimary);
      expect(_dayColor(tester, _day(2, '16')), scheme.onPrimary);
      expect(_dayColor(tester, _day(2, '18')), scheme.onSurface);

      // A third tap begins the next range.
      await tester.tap(_day(2, '5'));
      await tester.pump();
      expect(_dayColor(tester, _day(2, '5')), scheme.onPrimary);
      expect(_dayColor(tester, _day(2, '12')), scheme.onSurface);
      expect(_dayColor(tester, _day(2, '16')), scheme.onSurface);

      // Cancel restores the committed Rust range.
      await tester.tap(
        find.descendant(
          of: find.byKey(rangeKey),
          matching: find.widgetWithText(TextButton, 'Cancel'),
        ),
      );
      await tester.pump();
      expect(_dayColor(tester, _day(2, '10')), scheme.onPrimary);
      expect(_dayColor(tester, _day(2, '18')), scheme.onPrimary);
      expect(_dayColor(tester, _day(2, '5')), scheme.onSurface);

      // OK commits a new range; a later Cancel restores it.
      await tester.tap(_day(2, '12'));
      await tester.pump();
      await tester.tap(_day(2, '16'));
      await tester.pump();
      await tester.tap(
        find.descendant(
          of: find.byKey(rangeKey),
          matching: find.widgetWithText(TextButton, 'OK'),
        ),
      );
      await tester.pump();
      await tester.tap(_day(2, '20'));
      await tester.pump();
      expect(_dayColor(tester, _day(2, '20')), scheme.onPrimary);
      await tester.tap(
        find.descendant(
          of: find.byKey(rangeKey),
          matching: find.widgetWithText(TextButton, 'Cancel'),
        ),
      );
      await tester.pump();
      expect(_dayColor(tester, _day(2, '12')), scheme.onPrimary);
      expect(_dayColor(tester, _day(2, '16')), scheme.onPrimary);
      expect(_dayColor(tester, _day(2, '20')), scheme.onSurface);

      // A pick before the pending start swaps both endpoints (Rust
      // `Md3DatePickerState::select`): starting a new range at 20 and then
      // picking 8 swaps them.
      await tester.tap(_day(2, '20'));
      await tester.pump();
      await tester.tap(_day(2, '8'));
      await tester.pump();
      expect(_dayColor(tester, _day(2, '8')), scheme.onPrimary);
      expect(_dayColor(tester, _day(2, '20')), scheme.onPrimary);
      expect(_dayColor(tester, _day(2, '12')), scheme.onSurface);
      await tester.tap(
        find.descendant(
          of: find.byKey(rangeKey),
          matching: find.widgetWithText(TextButton, 'Cancel'),
        ),
      );
      await tester.pump();
      expect(_dayColor(tester, _day(2, '12')), scheme.onPrimary);
      expect(_dayColor(tester, _day(2, '16')), scheme.onPrimary);
      await _pumpFor(tester, const Duration(seconds: 1));
      expect(tester.binding.hasScheduledFrame, isFalse);
    });
  });

  group('Time pickers', () {
    const ValueKey<String> dialKey = ValueKey<String>('selection-time-dial');
    const ValueKey<String> dial24Key = ValueKey<String>(
      'selection-time-dial-24h',
    );
    const ValueKey<String> inputKey = ValueKey<String>('selection-time-input');
    const ValueKey<String> disabledKey = ValueKey<String>(
      'selection-time-disabled',
    );

    Finder cardInk(ValueKey<String> key) => find
        .descendant(of: find.byKey(key), matching: find.byType(InkWell))
        .first;

    testWidgets('cards and section height match the Rust geometry', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Time pickers');

      // Dial cards are 328x393, input cards keep the 360 dp minimum height,
      // and every surface keeps the gallery's level-3 elevation like the crate.
      for (final (key, size) in <(ValueKey<String>, Size)>[
        (dialKey, const Size(328, 393)),
        (dial24Key, const Size(328, 393)),
        (inputKey, const Size(328, 360)),
        (disabledKey, const Size(328, 360)),
      ]) {
        final Finder card = find
            .descendant(of: find.byKey(key), matching: find.byType(Material))
            .first;
        expect(tester.getSize(card), size);
        expect(tester.widget<Material>(card).elevation, 3);
      }

      // Four groups (caption + 10 dp gap + card) with the wrapping row's 8 dp
      // gap, inside the same section chrome as the date pickers.
      final Finder section = find
          .ancestor(
            of: find.byKey(dialKey),
            matching: find.byWidgetPredicate(
              (Widget widget) =>
                  widget is Container &&
                  widget.padding == const EdgeInsets.all(16),
            ),
          )
          .first;
      expect(tester.getSize(section).height, 1696);
    });

    testWidgets('previews reflect the picker state', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Time pickers');

      // Dial, 24-hour dial and two input cards.
      expect(find.text('10 : 30'), findsOneWidget);
      expect(find.text('14 : 45'), findsOneWidget);
      expect(find.text('AM'), findsNWidgets(2));
      expect(find.text('PM'), findsNothing);
      expect(
        find.descendant(of: find.byKey(inputKey), matching: find.text('09')),
        findsOneWidget,
      );
      expect(
        find.descendant(of: find.byKey(inputKey), matching: find.text('15')),
        findsOneWidget,
      );
      expect(
        find.descendant(of: find.byKey(disabledKey), matching: find.text('07')),
        findsOneWidget,
      );

      // The disabled picker dims its field boxes, digits and actions to the M3
      // disabled tokens (`pickers.rs:1536-1620`).
      final ColorScheme scheme = _scheme(tester, find.byKey(disabledKey));
      final Text disabledHour = tester.widget<Text>(
        find.descendant(of: find.byKey(disabledKey), matching: find.text('07')),
      );
      expect(disabledHour.style!.color!.r, closeTo(scheme.onSurface.r, 0.01));
      expect(disabledHour.style!.color!.a, closeTo(0.38, 0.01));
      final Container disabledField = tester.widget<Container>(
        find
            .ancestor(
              of: find.descendant(
                of: find.byKey(disabledKey),
                matching: find.text('07'),
              ),
              matching: find.byWidgetPredicate(
                (Widget widget) =>
                    widget is Container &&
                    widget.constraints ==
                        const BoxConstraints.tightFor(width: 96, height: 72),
              ),
            )
            .first,
      );
      final Color fieldFill =
          (disabledField.decoration! as BoxDecoration).color!;
      expect(fieldFill.r, closeTo(scheme.onSurface.r, 0.01));
      expect(fieldFill.a, closeTo(0.12, 0.01));
      for (final String action in <String>['Cancel', 'OK']) {
        final Finder button = find.descendant(
          of: find.byKey(disabledKey),
          matching: find.widgetWithText(TextButton, action),
        );
        final TextButton widget = tester.widget<TextButton>(button);
        expect(widget.onPressed, isNull, reason: action);
        final Color foreground = widget.style!.foregroundColor!.resolve(
          <WidgetState>{WidgetState.disabled},
        )!;
        expect(foreground.r, closeTo(scheme.onSurface.r, 0.01), reason: action);
        expect(foreground.a, closeTo(0.38, 0.01), reason: action);
      }

      // Every preview is a real tappable surface that opens showTimePicker.
      expect(tester.widget<InkWell>(cardInk(dialKey)).onTap, isNotNull);
      expect(tester.widget<InkWell>(cardInk(dial24Key)).onTap, isNotNull);
      expect(tester.widget<InkWell>(cardInk(inputKey)).onTap, isNotNull);
    });

    testWidgets('hover and press on the card open the real dial picker', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Time pickers');
      final Finder headline = find.descendant(
        of: find.byKey(dialKey),
        matching: find.text('10 : 30'),
      );
      await _show(tester, headline);

      final InkWell inkWell = tester.widget<InkWell>(cardInk(dialKey));
      expect(inkWell.onTap, isNotNull);

      final TestGesture hover = await _hover(tester, headline);
      expect(tester.binding.hasScheduledFrame, isTrue);
      await _pumpFor(tester, const Duration(seconds: 1));
      expect(tester.binding.hasScheduledFrame, isFalse);
      await _unhover(tester, hover);
      await _pumpFor(tester, const Duration(seconds: 1));

      await tester.tap(headline);
      await tester.pump();
      await _pumpFor(tester, const Duration(seconds: 1));
      expect(find.byType(TimePickerDialog), findsOneWidget);
      // The M3 headline renders hour, colon and minute separately.
      expect(_insideDialog(find.text('10')), findsOneWidget);
      expect(_insideDialog(find.text('30')), findsOneWidget);
      expect(_insideDialog(find.text('Cancel')), findsOneWidget);
      expect(_insideDialog(find.text('OK')), findsOneWidget);
    });

    testWidgets('dial tap selects an hour and OK updates the card', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Time pickers');
      final Finder headline = find.descendant(
        of: find.byKey(dialKey),
        matching: find.text('10 : 30'),
      );
      await _show(tester, headline);

      await tester.tap(headline);
      await tester.pump();
      await _pumpFor(tester, const Duration(seconds: 1));

      // Tapping the "11" digit moves the dial selection. The digits are
      // painted by `_DialPainter`, so the tap uses the clock geometry. The
      // real picker then switches to minute selection automatically.
      await tester.tapAt(_dialPoint(tester, 11));
      await tester.pump();
      expect(_insideDialog(find.text('11')), findsOneWidget);
      expect(_insideDialog(find.text('30')), findsOneWidget);

      // Confirm inside the dialog: the card mirrors the picked value.
      await tester.tap(_insideDialog(find.text('OK')).first);
      await tester.pump();
      await _pumpFor(tester, const Duration(seconds: 1));
      expect(find.byType(TimePickerDialog), findsNothing);
      expect(
        find.descendant(
          of: find.byKey(dialKey),
          matching: find.text('11 : 30'),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: find.byKey(dialKey),
          matching: find.text('10 : 30'),
        ),
        findsNothing,
      );

      // The card's Cancel restores the last committed (initial) time; the
      // dialog's OK only previews the pending value.
      await tester.tap(
        find.descendant(
          of: find.byKey(dialKey),
          matching: find.widgetWithText(TextButton, 'Cancel'),
        ),
      );
      await tester.pump();
      expect(
        find.descendant(
          of: find.byKey(dialKey),
          matching: find.text('10 : 30'),
        ),
        findsOneWidget,
      );
      await _pumpFor(tester, const Duration(seconds: 1));
      expect(tester.binding.hasScheduledFrame, isFalse);
    });

    testWidgets('dragging around the dial selects a different hour', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Time pickers');
      final Finder headline = find.descendant(
        of: find.byKey(dialKey),
        matching: find.text('10 : 30'),
      );
      await _show(tester, headline);
      await tester.tap(headline);
      await tester.pump();
      await _pumpFor(tester, const Duration(seconds: 1));

      // Drag from the 10 digit to the 12 digit. The dial's pan handlers update
      // the selected hour continuously and switch to minute selection on end.
      final Offset start = _dialPoint(tester, 10);
      final Offset end = _dialPoint(tester, 12);
      await tester.dragFrom(start, end - start);
      await tester.pump();
      expect(_insideDialog(find.text('10')), findsNothing);

      await tester.tap(_insideDialog(find.text('Cancel')).first);
      await tester.pump();
      await _pumpFor(tester, const Duration(seconds: 1));
      expect(find.byType(TimePickerDialog), findsNothing);
      // Cancelling does not touch the preview.
      expect(
        find.descendant(
          of: find.byKey(dialKey),
          matching: find.text('10 : 30'),
        ),
        findsOneWidget,
      );
    });

    testWidgets('input card edits HH and MM through the real input picker', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Time pickers');
      await _show(tester, find.byKey(inputKey));

      await tester.tap(
        find.descendant(of: find.byKey(inputKey), matching: find.text('09')),
      );
      await tester.pump();
      await _pumpFor(tester, const Duration(seconds: 1));
      expect(find.byType(TimePickerDialog), findsOneWidget);

      final Finder fields = _insideDialog(find.byType(TextField));
      expect(fields, findsNWidgets(2));
      await tester.enterText(fields.at(0), '11');
      await tester.enterText(fields.at(1), '45');
      await tester.pump();

      await tester.tap(_insideDialog(find.text('OK')).first);
      await tester.pump();
      await _pumpFor(tester, const Duration(seconds: 1));
      expect(find.byType(TimePickerDialog), findsNothing);

      // The input preview now shows 11:45 and still AM.
      expect(
        find.descendant(of: find.byKey(inputKey), matching: find.text('11')),
        findsOneWidget,
      );
      expect(
        find.descendant(of: find.byKey(inputKey), matching: find.text('45')),
        findsOneWidget,
      );
      expect(
        find.descendant(of: find.byKey(inputKey), matching: find.text('AM')),
        findsOneWidget,
      );

      // A PM pick keeps the 12-hour field but flips the badge.
      await tester.tap(
        find.descendant(of: find.byKey(inputKey), matching: find.text('11')),
      );
      await tester.pump();
      await _pumpFor(tester, const Duration(seconds: 1));
      await tester.tap(_insideDialog(find.text('PM')).first);
      await tester.pump();
      await tester.tap(_insideDialog(find.text('OK')).first);
      await tester.pump();
      await _pumpFor(tester, const Duration(seconds: 1));
      expect(
        find.descendant(of: find.byKey(inputKey), matching: find.text('PM')),
        findsOneWidget,
      );
      expect(
        find.descendant(of: find.byKey(inputKey), matching: find.text('11')),
        findsOneWidget,
      );
    });

    testWidgets('cancel inside the dialog leaves the preview unchanged', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Time pickers');
      final Finder headline = find.descendant(
        of: find.byKey(dial24Key),
        matching: find.text('14 : 45'),
      );
      await _show(tester, headline);

      await tester.tap(headline);
      await tester.pump();
      await _pumpFor(tester, const Duration(seconds: 1));
      await tester.tap(_insideDialog(find.text('Cancel')).first);
      await tester.pump();
      await _pumpFor(tester, const Duration(seconds: 1));
      expect(find.byType(TimePickerDialog), findsNothing);
      expect(headline, findsOneWidget);
      expect(tester.binding.hasScheduledFrame, isFalse);
    });

    testWidgets('disabled card has no tap, cursor or footer actions', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Time pickers');
      await _show(tester, find.byKey(disabledKey));

      final InkWell inkWell = tester.widget<InkWell>(cardInk(disabledKey));
      expect(inkWell.onTap, isNull);
      expect(
        tester
            .widget<TextButton>(
              find.descendant(
                of: find.byKey(disabledKey),
                matching: find.widgetWithText(TextButton, 'Cancel'),
              ),
            )
            .onPressed,
        isNull,
      );
      expect(
        tester
            .widget<TextButton>(
              find.descendant(
                of: find.byKey(disabledKey),
                matching: find.widgetWithText(TextButton, 'OK'),
              ),
            )
            .onPressed,
        isNull,
      );

      await tester.tap(
        find.descendant(of: find.byKey(disabledKey), matching: find.text('07')),
      );
      await tester.pump(const Duration(milliseconds: 300));
      expect(find.byType(TimePickerDialog), findsNothing);
    });
  });

  group('Radio buttons', () {
    testWidgets('selection is exclusive and follows the tapped radio', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Radio buttons');

      final Finder radios = find.descendant(
        of: _radioEnabledGroup(),
        matching: find.byType(Radio<int>),
      );
      expect(radios, findsNWidgets(3));

      final Finder enabledGroup = _radioEnabledGroup();
      expect(tester.widget<RadioGroup<int>>(enabledGroup).groupValue, 0);

      await tester.tap(radios.at(2));
      await tester.pump();
      expect(tester.widget<RadioGroup<int>>(enabledGroup).groupValue, 2);

      // Choosing another radio replaces the selection instead of adding to it.
      await tester.tap(radios.at(1));
      await tester.pump();
      expect(tester.widget<RadioGroup<int>>(enabledGroup).groupValue, 1);

      final SemanticsData selected = tester
          .getSemantics(radios.at(1))
          .getSemanticsData();
      expect(selected.flagsCollection.isChecked, CheckedState.isTrue);
      final SemanticsData unselected = tester
          .getSemantics(radios.at(0))
          .getSemanticsData();
      expect(unselected.flagsCollection.isChecked, CheckedState.isFalse);
    });

    testWidgets('hover and press use the shared toggleable machinery', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Radio buttons');

      final Finder radio = find
          .descendant(
            of: _radioEnabledGroup(),
            matching: find.byType(Radio<int>),
          )
          .at(1);
      final Finder group = _radioEnabledGroup();

      final TestGesture hover = await _hover(tester, radio);
      await tester.pump(const Duration(milliseconds: 60));
      expect(_toggleablePainter(tester, radio).isHovered, isTrue);
      expect(
        _toggleablePainter(tester, radio).reactionHoverFade.value,
        moreOrLessEquals(1.0),
      );
      await _unhover(tester, hover);
      await tester.pump(const Duration(milliseconds: 60));
      expect(_toggleablePainter(tester, radio).isHovered, isFalse);

      // Press and cancel: the group value must stay untouched.
      final TestGesture press = await tester.startGesture(
        tester.getCenter(radio),
      );
      await tester.pump(const Duration(milliseconds: 120));
      expect(_toggleablePainter(tester, radio).downPosition, isNotNull);
      expect(_toggleablePainter(tester, radio).reaction.value, lessThan(1.0));
      await tester.pump(const Duration(milliseconds: 110));
      expect(
        _toggleablePainter(tester, radio).reaction.value,
        moreOrLessEquals(1.0),
      );
      await press.cancel();
      await tester.pump();
      expect(tester.widget<RadioGroup<int>>(group).groupValue, 0);
      expect(_toggleablePainter(tester, radio).downPosition, isNull);
      await tester.pump(const Duration(milliseconds: 120));
      expect(
        _toggleablePainter(tester, radio).reaction.value,
        moreOrLessEquals(0.0),
      );
    });

    testWidgets('disabled radios stay inert and use M3 disabled tokens', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Radio buttons');

      final Finder disabledGroup = _radioDisabledGroup();
      final Finder disabledRadios = find.descendant(
        of: disabledGroup,
        matching: find.byType(Radio<int>),
      );
      final Finder disabledSelected = disabledRadios.at(0);
      final Finder disabled = disabledRadios.at(1);

      expect(tester.widget<Radio<int>>(disabledSelected).enabled, isFalse);
      expect(tester.widget<Radio<int>>(disabled).enabled, isFalse);
      expect(tester.widget<RadioGroup<int>>(disabledGroup).groupValue, 0);
      // No hard-coded fill anymore: the M3 disabled resolver applies.
      expect(tester.widget<Radio<int>>(disabledSelected).fillColor, isNull);
      expect(tester.widget<Radio<int>>(disabled).fillColor, isNull);

      // The painted disabled selection uses the 38 % `onSurface` content token.
      final ColorScheme scheme = _scheme(tester, disabledSelected);
      final Color disabledFill = _toggleablePainter(
        tester,
        disabledSelected,
      ).activeColor;
      expect(disabledFill.r, closeTo(scheme.onSurface.r, 0.01));
      expect(disabledFill.a, closeTo(0.38, 0.01));

      // Disabled labels dim to the 38 % `onSurface` content token as well.
      for (final String label in <String>['Disabled selected', 'Disabled']) {
        final Color labelColor = tester
            .widget<Text>(
              find.descendant(of: disabledGroup, matching: find.text(label)),
            )
            .style!
            .color!;
        expect(labelColor.r, closeTo(scheme.onSurface.r, 0.01));
        expect(labelColor.a, closeTo(0.38, 0.01));
      }

      await tester.tap(disabled);
      await tester.pump();
      expect(tester.widget<RadioGroup<int>>(disabledGroup).groupValue, 0);
      await tester.tap(disabledSelected);
      await tester.pump();
      expect(tester.widget<RadioGroup<int>>(disabledGroup).groupValue, 0);
    });
  });

  group('Selection list tiles', () {
    testWidgets(
      'checkbox tiles toggle, cycle tristate and keep control sides',
      (WidgetTester tester) async {
        await _pumpSection(tester, 'Checkboxes');

        final Finder tiles = find.byType(CheckboxListTile);
        expect(tiles, findsNWidgets(4));
        expect(
          find.descendant(of: _checkboxRow(), matching: find.byType(Checkbox)),
          findsNWidgets(7),
        );
        expect(find.byType(Checkbox), findsNWidgets(11));

        final List<CheckboxListTile> widgets = tester
            .widgetList<CheckboxListTile>(tiles)
            .toList();
        expect(
          widgets.map((CheckboxListTile tile) => tile.value).toList(),
          <bool?>[true, false, null, true],
        );
        expect(
          widgets.map((CheckboxListTile tile) => tile.tristate).toList(),
          <bool>[false, false, true, false],
        );
        expect(
          widgets.map((CheckboxListTile tile) => tile.controlAffinity).toList(),
          <ListTileControlAffinity?>[
            ListTileControlAffinity.leading,
            ListTileControlAffinity.trailing,
            null,
            null,
          ],
        );

        // Every subtitle variant keeps the Rust 72 dp tile height.
        for (final CheckboxListTile tile in widgets) {
          expect(tile.subtitle, isNotNull);
          expect(tester.getSize(find.byWidget(tile)).height, 72);
        }
        expect(find.text('ControlAffinity.leading'), findsOneWidget);
        expect(find.text('ControlAffinity.trailing'), findsOneWidget);
        expect(find.text('Cycles null, false, true'), findsOneWidget);
        expect(find.text('Row ignores taps'), findsOneWidget);

        // Tapping the row (not only the checkbox) toggles the control.
        await _show(tester, find.text('Leading checkbox'));
        await tester.tap(find.text('Leading checkbox'));
        await tester.pump();
        expect(tester.widget<CheckboxListTile>(tiles.at(0)).value, isFalse);

        await _show(tester, find.text('Trailing checkbox'));
        await tester.tap(find.text('Trailing checkbox'));
        await tester.pump();
        expect(tester.widget<CheckboxListTile>(tiles.at(1)).value, isTrue);

        // Tristate cycle: null -> false -> true -> null.
        await _show(tester, find.text('Tristate'));
        await tester.tap(find.text('Tristate'));
        await tester.pump();
        expect(tester.widget<CheckboxListTile>(tiles.at(2)).value, isFalse);
        await tester.tap(find.text('Tristate'));
        await tester.pump();
        expect(tester.widget<CheckboxListTile>(tiles.at(2)).value, isTrue);
        await tester.tap(find.text('Tristate'));
        await tester.pump();
        expect(tester.widget<CheckboxListTile>(tiles.at(2)).value, isNull);

        // The disabled row keeps its value and has no callback.
        expect(tester.widget<CheckboxListTile>(tiles.at(3)).onChanged, isNull);
        await _show(tester, find.text('Disabled checkbox'));
        await tester.tap(find.text('Disabled checkbox'));
        await tester.pump();
        expect(tester.widget<CheckboxListTile>(tiles.at(3)).value, isTrue);
      },
    );

    testWidgets('switch tiles toggle from the row and keep control sides', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Switches');

      final Finder tiles = find.byType(SwitchListTile);
      expect(tiles, findsNWidgets(4));
      expect(
        find.descendant(of: _switchRow(), matching: find.byType(Switch)),
        findsNWidgets(7),
      );
      expect(find.byType(Switch), findsNWidgets(11));

      final List<SwitchListTile> widgets = tester
          .widgetList<SwitchListTile>(tiles)
          .toList();
      expect(widgets.map((SwitchListTile tile) => tile.value).toList(), <bool>[
        true,
        false,
        true,
        false,
      ]);
      expect(
        widgets.map((SwitchListTile tile) => tile.controlAffinity).toList(),
        <ListTileControlAffinity?>[
          ListTileControlAffinity.leading,
          ListTileControlAffinity.trailing,
          null,
          null,
        ],
      );
      for (final SwitchListTile tile in widgets) {
        expect(tile.subtitle, isNotNull);
        expect(tester.getSize(find.byWidget(tile)).height, 72);
      }

      await _show(tester, find.text('Leading switch'));
      await tester.tap(find.text('Leading switch'));
      await tester.pump();
      expect(tester.widget<SwitchListTile>(tiles.at(0)).value, isFalse);

      await _show(tester, find.text('Trailing switch'));
      await tester.tap(find.text('Trailing switch'));
      await tester.pump();
      expect(tester.widget<SwitchListTile>(tiles.at(1)).value, isTrue);

      expect(tester.widget<SwitchListTile>(tiles.at(2)).onChanged, isNull);
      expect(tester.widget<SwitchListTile>(tiles.at(3)).onChanged, isNull);
      await _show(tester, find.text('Disabled switch on'));
      await tester.tap(find.text('Disabled switch on'));
      await tester.pump();
      await tester.tap(find.text('Disabled switch off'));
      await tester.pump();
      expect(tester.widget<SwitchListTile>(tiles.at(2)).value, isTrue);
      expect(tester.widget<SwitchListTile>(tiles.at(3)).value, isFalse);
    });

    testWidgets('radio tiles share one group and keep control sides', (
      WidgetTester tester,
    ) async {
      await _pumpSection(tester, 'Radio buttons');

      final Finder tiles = find.byType(RadioListTile<int>);
      expect(tiles, findsNWidgets(4));
      expect(find.byType(Radio<int>), findsNWidgets(9));
      final Finder group = find.byKey(
        const ValueKey<String>('selection-radio-tile-group'),
      );
      expect(tester.widget<RadioGroup<int>>(group).groupValue, 0);

      final List<RadioListTile<int>> widgets = tester
          .widgetList<RadioListTile<int>>(tiles)
          .toList();
      expect(
        widgets.map((RadioListTile<int> tile) => tile.controlAffinity).toList(),
        <ListTileControlAffinity?>[
          ListTileControlAffinity.leading,
          ListTileControlAffinity.trailing,
          null,
          null,
        ],
      );
      expect(widgets[0].selected, isTrue);
      expect(widgets[3].enabled, isFalse);
      for (final RadioListTile<int> tile in widgets) {
        expect(tile.subtitle, isNotNull);
        expect(tester.getSize(find.byWidget(tile)).height, 72);
      }

      // Selecting the trailing tile replaces the group value.
      await _show(tester, find.text('Trailing radio'));
      await tester.tap(find.text('Trailing radio'));
      await tester.pump();
      expect(tester.widget<RadioGroup<int>>(group).groupValue, 1);

      // The disabled tile never moves the group.
      await _show(tester, find.text('Disabled radio'));
      await tester.tap(find.text('Disabled radio'));
      await tester.pump();
      expect(tester.widget<RadioGroup<int>>(group).groupValue, 1);
    });
  });
}
