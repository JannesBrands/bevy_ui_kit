// Runtime interaction tests for the Material 3 gallery's `text_inputs`
// section (Flutter side).
//
// Only the gallery as shipped is exercised: the real `TextField` decorations
// (floating label, error, helper, framework counter) and the real
// `SearchBar`/`SearchAnchor` widgets. No component or gallery file is modified.
//
// Expectations are backed by
// * M3: https://m3.material.io/components/text-fields and
//   https://m3.material.io/components/search
// * Flutter SDK 3.50.1 (`packages/flutter/lib/src/`)
// * `material_ui` 1.12.0, rooted at
//   ~/.pub-cache/hosted/pub.dev/material_ui-1.12.0/lib/src/
//
// Time only advances through `pump(Duration)`; `pumpAndSettle` is not used.
//
// Section title -> widget map (lib/sections/text_input.dart):
//   'Text Inputs'                     -> _TextFieldVariantSection(filled)
//   'Text Fields – Outlined'          -> _TextFieldVariantSection(outlined)
//   'Text Fields – Character Counter' -> _CharacterCounterSection
//   'Search – Search Bar'             -> _SearchBarSection
//   'Search – Search View'            -> _SearchViewSection (SearchAnchor)
//
// Field order inside the two variant sections (same indices in both):
//   0 Name (empty, placeholder)      1 Email (value + supporting)
//   2 Price (prefix/suffix)          3 Email (error)   4 Email (disabled)
//   5 Email (read-only)              6 Search term (clear action, focus-gated)
//   The filled section additionally ends with the selection toolbar preview.
// Field order inside the counter section:
//   0 Display name/20  1 Code/7 (at limit)  2 Code/7 + clear (focused when
//   this section is filtered)  3 outlined/20  4 Code/7 + error
// Bar order inside 'Search – Search Bar':
//   0 Contained  1 With query ('card')  2 Divided  3 Disabled
//   4 Clear action ('card', focus-gated)
// Bar order inside 'Search – Search View':
//   0 Grouped  1 Filtered ('car', clear action, focused when filtered)
//   2 Divided ('but')  3 Clickable suggestions

import 'package:flutter/gestures.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:md3_gallery_flutter/main.dart';

const Size _kSurface = Size(1280, 900);

/// Pumps one filtered gallery section on a 1280x900, DPR 1 surface.
Future<void> _pumpSection(
  WidgetTester tester,
  String section, {
  bool reducedMotion = false,
}) async {
  tester.view.devicePixelRatio = 1.0;
  tester.view.physicalSize = _kSurface;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    GalleryApp(sectionFilter: section, initialReducedMotion: reducedMotion),
  );
  await tester.pump();
}

List<TextField> _fields(WidgetTester tester) =>
    tester.widgetList<TextField>(find.byType(TextField)).toList();

/// The [InputDecorator] that the gallery's [TextField] builds for itself.
Finder _decoratorOf(Finder field) =>
    find.descendant(of: field, matching: find.byType(InputDecorator));

InputDecorator _decorator(WidgetTester tester, Finder field) =>
    tester.widget<InputDecorator>(_decoratorOf(field));

/// The effective hover state of the decorator. material_ui 1.12.0 keeps the
/// state class private, so mirror `InputDecoratorState.isHovering`
/// (input_decorator.dart:2112): `widget.isHovering && decoration.enabled`.
bool _isHovering(WidgetTester tester, Finder field) {
  final decorator = _decorator(tester, field);
  return decorator.isHovering && decorator.decoration.enabled;
}

Finder _editableOf(Finder owner) =>
    find.descendant(of: owner, matching: find.byType(EditableText));

/// The gallery's field shell is an [AnimatedContainer] with
/// `width: double.infinity` and `constraints: BoxConstraints(minHeight: 56)`
/// (lib/sections/text_input.dart). `AnimatedContainer` folds `width` into its
/// constraints, hence the infinite minWidth.
Finder _shellOf(Finder field) => find
    .ancestor(
      of: field,
      matching: find.byWidgetPredicate(
        (widget) =>
            widget is AnimatedContainer &&
            widget.constraints?.minHeight == 56 &&
            widget.constraints?.minWidth == double.infinity,
      ),
    )
    .first;

AnimatedContainer _shell(WidgetTester tester, Finder field) =>
    tester.widget<AnimatedContainer>(_shellOf(field));

/// The currently painted shell border. The border lives in the foreground
/// decoration so the 1 dp -> 2 dp transition never reflows the field.
Border _shellBorder(WidgetTester tester, Finder field) {
  final boxes = tester.widgetList<DecoratedBox>(
    find.descendant(of: _shellOf(field), matching: find.byType(DecoratedBox)),
  );
  final foreground = boxes.firstWhere(
    (box) =>
        box.position == DecorationPosition.foreground &&
        box.decoration is BoxDecoration &&
        (box.decoration as BoxDecoration).border != null,
    orElse: () => throw StateError('no foreground border on shell'),
  );
  return (foreground.decoration as BoxDecoration).border! as Border;
}

Color? _shellFill(WidgetTester tester, Finder field) {
  final decoration = _shell(tester, field).decoration! as BoxDecoration;
  return decoration.color;
}

ColorScheme _scheme(WidgetTester tester, Finder at) =>
    Theme.of(tester.element(at)).colorScheme;

/// The painted ink colour of the first [RenderParagraph] for [text].
Color? _inkColor(WidgetTester tester, Finder text) =>
    tester.renderObject<RenderParagraph>(text).text.style?.color;

Future<void> _reveal(WidgetTester tester, Finder target) async {
  await tester.ensureVisible(target);
  await tester.pump();
}

/// Scrolls [target] to the middle of the viewport.
///
/// `ensureVisible` aligns the leading edge, which can leave a field underneath
/// the gallery's sticky top bar; taps then hit the bar instead of the field.
Future<void> _revealCentered(WidgetTester tester, Finder target) async {
  await Scrollable.ensureVisible(tester.element(target), alignment: 0.5);
  await tester.pump();
}

/// Hovers a mouse pointer over [target] and leaves it there.
Future<TestGesture> _hoverOver(WidgetTester tester, Finder target) async {
  final gesture = await tester.createGesture(kind: PointerDeviceKind.mouse);
  await gesture.addPointer(location: const Offset(2, 2));
  addTearDown(gesture.removePointer);
  await tester.pump();
  await gesture.moveTo(tester.getCenter(target));
  await tester.pump();
  return gesture;
}

Future<void> _moveAway(WidgetTester tester, TestGesture gesture) async {
  await gesture.moveTo(const Offset(2, 2));
  await tester.pump();
}

/// Effective opacity of the fade animation wrapping [text]. The hint of a
/// decorated `TextField` sets `maintainHintSize: true`
/// (input_decorator.dart:2342) and fades over 20 ms
/// (`_kHintFadeTransitionDuration`, input_decorator.dart:63).
double _opacityOf(WidgetTester tester, Finder text) {
  final fade = tester.widget<FadeTransition>(
    find
        .descendant(
          of: find
              .ancestor(of: text, matching: find.byType(AnimatedOpacity))
              .first,
          matching: find.byType(FadeTransition),
        )
        .first,
  );
  return fade.opacity.value;
}

double _hintOpacity(WidgetTester tester, String hint) =>
    _opacityOf(tester, find.text(hint));

double _hintOpacityIn(WidgetTester tester, Finder owner, String hint) =>
    _opacityOf(tester, find.descendant(of: owner, matching: find.text(hint)));

Finder _inkWellOfBar(Finder searchBar) =>
    find.descendant(of: searchBar, matching: find.byType(InkWell)).first;

Set<WidgetState> _inkStates(WidgetTester tester, Finder searchBar) {
  final inkWell = tester.widget<InkWell>(_inkWellOfBar(searchBar));
  expect(inkWell.statesController, isNotNull);
  return inkWell.statesController!.value;
}

FocusNode _innerFocus(WidgetTester tester, Finder searchBar) => tester
    .widget<TextField>(
      find.descendant(of: searchBar, matching: find.byType(TextField)),
    )
    .focusNode!;

/// The inner [TextField] of a [SearchBar] (search_anchor.dart:1840-1855).
Finder _fieldOfBar(Finder bar) =>
    find.descendant(of: bar, matching: find.byType(TextField));

/// The gallery's backdrop [Container] around a 56 px search bar (the nearest
/// ancestor with the stadium/8 dp bar radius, not the 16 dp section card).
/// Disabled bars carry the M3 container/border tokens there.
Container _barContainer(WidgetTester tester, Finder bar) {
  return tester.widget<Container>(_barContainerFinder(bar));
}

Finder _barContainerFinder(Finder bar) {
  return find
      .ancestor(
        of: bar,
        matching: find.byWidgetPredicate(
          (widget) =>
              widget is Container &&
              widget.decoration is BoxDecoration &&
              (widget.decoration! as BoxDecoration).borderRadius ==
                  BorderRadius.circular(28),
        ),
      )
      .first;
}

BoxDecoration _barBackdrop(WidgetTester tester, Finder bar) {
  return _barContainer(tester, bar).decoration! as BoxDecoration;
}

/// The disabled bar border is a foreground decoration so it never adds its
/// 2 dp padding to the 56 dp layout height (`text_input.dart`).
Border? _barForegroundBorder(WidgetTester tester, Finder bar) {
  final Decoration? foreground = _barContainer(
    tester,
    bar,
  ).foregroundDecoration;
  return foreground is BoxDecoration ? foreground.border as Border? : null;
}

/// Rounded 8-bit sRGB channels, the way the rasteriser quantises a [Color].
List<int> _channels(Color color) => <int>[
  (color.r * 255).round(),
  (color.g * 255).round(),
  (color.b * 255).round(),
];

/// Whether the framework counter for [counter] sits in a live region (it is
/// focused state dependent, text_field.dart:1220-1237).
bool _counterIsLive(Finder counter) => find
    .ancestor(of: counter, matching: find.byType(Semantics))
    .evaluate()
    .any(
      (element) => (element.widget as Semantics).properties.liveRegion == true,
    );

/// Opens a [SearchAnchor] view and lets the 600 ms route animation finish
/// (`_kOpenViewMilliseconds`, search_anchor.dart:41).
Future<void> _openView(WidgetTester tester, Finder bar) async {
  await _reveal(tester, bar);
  await tester.tap(bar);
  await tester.pump();
  await tester.pump();
  await tester.pump(const Duration(milliseconds: 600));
}

Future<void> _closeView(WidgetTester tester) async {
  await tester.pump();
  await tester.pump(const Duration(milliseconds: 600));
  // The route is removed one frame after its reverse transition completes.
  await tester.pump();
}

/// Tabs until the primary focus sits inside a suggestion [ListTile] and
/// returns its label. The view's bar is focused on open, so traversal first
/// visits the view actions and then the suggestions.
Future<String?> _tabToSuggestion(WidgetTester tester) async {
  String? labelOfFocusedSuggestion() {
    final context = FocusManager.instance.primaryFocus?.context;
    final tile = context?.findAncestorWidgetOfExactType<ListTile>();
    final title = tile?.title;
    return title is Text ? title.data : null;
  }

  for (var i = 0; i < 8; i++) {
    final label = labelOfFocusedSuggestion();
    if (label != null) {
      return label;
    }
    await tester.sendKeyEvent(LogicalKeyboardKey.tab);
    await tester.pump();
  }
  return null;
}

void main() {
  // -------------------------------------------------------------------------
  // Filled text fields ('Text Inputs')
  // -------------------------------------------------------------------------

  testWidgets('filled fields expose real decorations and their initial state', (
    tester,
  ) async {
    await _pumpSection(tester, 'Text Inputs');
    final fields = _fields(tester);

    // lib/sections/text_input.dart: seven previews per variant (five original
    // plus read-only and the focus-gated clear action).
    expect(fields, hasLength(7));
    expect(find.text('Text Inputs'), findsOneWidget);
    expect(find.text('Multiline – single-line shell'), findsOneWidget);

    // Field 0: the label is a real `labelText` in the always-floated position,
    // the placeholder is the framework hint.
    expect(fields[0].controller!.text, isEmpty);
    expect(fields[0].enabled, isTrue);
    expect(fields[0].decoration!.labelText, 'Name');
    expect(
      fields[0].decoration!.floatingLabelBehavior,
      FloatingLabelBehavior.always,
    );
    expect(fields[0].decoration!.hintText, 'Ada Lovelace');
    expect(fields[0].decoration!.errorText, isNull);
    expect(find.text('Name'), findsOneWidget);

    // Field 1: supporting text is a real helper row.
    expect(fields[1].controller!.text, 'ada@example.com');
    expect(fields[1].decoration!.helperText, 'We will never share it');
    expect(find.text('We will never share it'), findsOneWidget);

    // Field 2: prefix/suffix only render when a value exists.
    expect(fields[2].controller!.text, '12.00');
    expect(find.text(r'$'), findsOneWidget);
    expect(find.text('USD'), findsOneWidget);

    // Field 3: the message is a real error on the TextField, so InputDecorator
    // reports `WidgetState.error` and screen readers see the error.
    expect(fields[3].controller!.text, 'ada@');
    expect(fields[3].enabled, isTrue);
    expect(fields[3].decoration!.errorText, 'Enter a valid email');
    expect(find.text('Enter a valid email'), findsOneWidget);

    // Field 4: disabled reaches the framework, including the M3 disabled
    // tokens instead of the gallery's former full-strength colours.
    expect(fields[4].enabled, isFalse);
    expect(fields[4].controller!.text, 'ada@example.com');
    expect(
      tester
          .widget<EditableText>(_editableOf(find.byType(TextField).at(4)))
          .readOnly,
      isTrue,
    );
    final scheme = _scheme(tester, find.byType(TextField).at(4));
    final disabledBorder = _shellBorder(tester, find.byType(TextField).at(4));
    expect(
      disabledBorder.bottom.color,
      scheme.onSurface.withValues(alpha: 0.38),
    );
    expect(disabledBorder.bottom.width, 1);
    expect(
      _shellFill(tester, find.byType(TextField).at(4)),
      scheme.onSurface.withValues(alpha: 0.04),
    );
    expect(
      _inkColor(tester, find.text('Email').at(2)),
      scheme.onSurface.withValues(alpha: 0.38),
    );

    // Field 5: read-only stays enabled and focusable; only the edit pipeline
    // is blocked (the crate `Md3TextField::read_only`).
    expect(fields[5].readOnly, isTrue);
    expect(fields[5].enabled, isTrue);
    expect(fields[5].controller!.text, 'ada@example.com');
    expect(
      fields[5].decoration!.helperText,
      'Read-only · copy and select still work',
    );

    // Field 6: the opt-in clear action is focus-gated, so it is absent at rest
    // on both the Flutter framework path and the crate shell.
    expect(fields[6].controller!.text, 'haystack');
    expect(fields[6].decoration!.suffixIcon, isNull);
    expect(find.byKey(const ValueKey('text-field-clear')), findsNothing);
  });

  testWidgets('the real label is floated above the value and stays there', (
    tester,
  ) async {
    await _pumpSection(tester, 'Text Inputs');
    final field = find.byType(TextField).at(0);
    await _reveal(tester, field);
    final shell = tester.getRect(_shellOf(field));
    final label = find.text('Name');
    final value = find.text('Ada Lovelace');

    // The label belongs to the InputDecorator now; `always` keeps Bevy's
    // floated position while the framework owns the float/colour path.
    expect(
      find.descendant(of: _decoratorOf(field), matching: label),
      findsOneWidget,
    );
    expect(_fields(tester)[0].decoration!.labelText, 'Name');
    expect(
      _fields(tester)[0].decoration!.floatingLabelBehavior,
      FloatingLabelBehavior.always,
    );

    // Bevy raster: label row starts 7 px below the shell top, the value 22 px
    // below the label top.
    expect(tester.getTopLeft(label).dy - shell.top, moreOrLessEquals(7));
    expect(tester.getTopLeft(value).dy - shell.top, moreOrLessEquals(29));
    expect(
      tester.getBottomLeft(label).dy,
      lessThanOrEqualTo(tester.getTopLeft(value).dy),
    );

    // M3/Rust keeps the label in that row while focused; only its colour
    // transitions (tested below).
    await tester.tap(field);
    await tester.pump();
    expect(tester.getTopLeft(label).dy - shell.top, moreOrLessEquals(7));
  });

  testWidgets(
    'focus animates the indicator and label colour, then stops at the end state',
    (tester) async {
      await _pumpSection(tester, 'Text Inputs');
      final field = find.byType(TextField).at(0);
      await _reveal(tester, field);
      final scheme = _scheme(tester, field);
      final shellHeight = tester.getSize(_shellOf(field)).height;

      // Unfocused: 1 dp onSurfaceVariant bottom border.
      expect(_shellBorder(tester, field).bottom.width, 1);
      expect(_shellBorder(tester, field).bottom.color, scheme.onSurfaceVariant);
      expect(_inkColor(tester, find.text('Name')), scheme.onSurfaceVariant);

      await tester.tap(field);
      await tester.pump();
      expect(_fields(tester)[0].focusNode!.hasFocus, isTrue);
      expect(_decorator(tester, field).isFocused, isTrue);

      // The 167 ms transition is running: mid-way the border is between 1 and
      // 2 dp, and neither the old nor the new colour.
      await tester.pump(const Duration(milliseconds: 80));
      final midBorder = _shellBorder(tester, field).bottom;
      expect(midBorder.width, greaterThan(1));
      expect(midBorder.width, lessThan(2));
      expect(midBorder.color, isNot(scheme.onSurfaceVariant));
      expect(midBorder.color, isNot(scheme.primary));
      final midLabel = _inkColor(tester, find.text('Name'));
      expect(midLabel, isNot(scheme.onSurfaceVariant));
      expect(midLabel, isNot(scheme.primary));

      // End state after the duration.
      await tester.pump(const Duration(milliseconds: 200));
      expect(_shellBorder(tester, field).bottom.width, 2);
      expect(_shellBorder(tester, field).bottom.color, scheme.primary);
      expect(_inkColor(tester, find.text('Name')), scheme.primary);
      // The border is painted in the foreground, so the field keeps its height
      // while the indicator grows.
      expect(tester.getSize(_shellOf(field)).height, shellHeight);

      // `done` unfocuses (editable_text.dart:3797-3803) and animates back.
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await tester.pump();
      expect(_fields(tester)[0].focusNode!.hasFocus, isFalse);
      await tester.pump(const Duration(milliseconds: 200));
      expect(_shellBorder(tester, field).bottom.width, 1);
      expect(_shellBorder(tester, field).bottom.color, scheme.onSurfaceVariant);
      expect(_inkColor(tester, find.text('Name')), scheme.onSurfaceVariant);
      expect(tester.getSize(_shellOf(field)).height, shellHeight);
    },
  );

  testWidgets('reduced motion jumps focus transitions to the end state', (
    tester,
  ) async {
    await _pumpSection(tester, 'Text Inputs', reducedMotion: true);
    final field = find.byType(TextField).at(0);
    await _reveal(tester, field);
    final scheme = _scheme(tester, field);

    // The gallery flag reaches the framework's implicit animations.
    expect(MediaQuery.of(tester.element(field)).disableAnimations, isTrue);
    expect(_shell(tester, field).duration, Duration.zero);

    await tester.tap(field);
    await tester.pump();
    // No intermediate values: the decoration is already at 2 dp/primary.
    expect(_shellBorder(tester, field).bottom.width, 2);
    expect(_shellBorder(tester, field).bottom.color, scheme.primary);
    // The label colour belongs to the framework's AnimatedDefaultTextStyle,
    // whose reduced-motion scaling follows the platform accessibility flag
    // (animation_controller.dart:648-651), not MediaQuery; the end state is
    // reached after the framework's own duration.
    await tester.pump(const Duration(milliseconds: 200));
    expect(_inkColor(tester, find.text('Name')), scheme.primary);

    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pump();
    expect(_shellBorder(tester, field).bottom.width, 1);
    expect(_shellBorder(tester, field).bottom.color, scheme.onSurfaceVariant);
  });

  testWidgets('mouse hover reaches the decorator and the text cursor', (
    tester,
  ) async {
    await _pumpSection(tester, 'Text Inputs');
    final field = find.byType(TextField).at(0);
    await _reveal(tester, field);
    final scheme = _scheme(tester, field);

    final gesture = await _hoverOver(tester, field);
    expect(_isHovering(tester, field), isTrue);
    expect(_fields(tester)[0].focusNode!.hasFocus, isFalse);
    // Hover must not fake a focus ring.
    expect(_shellBorder(tester, field).bottom.color, scheme.onSurfaceVariant);
    expect(
      RendererBinding.instance.mouseTracker.debugDeviceActiveCursor(1),
      SystemMouseCursors.text,
    );

    await _moveAway(tester, gesture);
    expect(_isHovering(tester, field), isFalse);
  });

  testWidgets(
    'typing updates the controller, done unfocuses, clearing restores the hint',
    (tester) async {
      await _pumpSection(tester, 'Text Inputs');
      final field = find.byType(TextField).at(0);
      await _reveal(tester, field);
      expect(_hintOpacity(tester, 'Ada Lovelace'), 1.0);

      await tester.tap(field);
      await tester.pump();
      await tester.enterText(field, 'Grace Hopper');
      await tester.pump();

      final fields = _fields(tester);
      expect(fields[0].controller!.text, 'Grace Hopper');
      expect(fields[0].onSubmitted, isNull);
      expect(find.text('Grace Hopper'), findsOneWidget);
      // The hint fades over 20 ms (input_decorator.dart:63, 2342-2352).
      expect(_hintOpacity(tester, 'Ada Lovelace'), 1.0);
      await tester.pump(const Duration(milliseconds: 10));
      expect(_hintOpacity(tester, 'Ada Lovelace'), inExclusiveRange(0.0, 1.0));
      await tester.pump(const Duration(milliseconds: 40));
      expect(_hintOpacity(tester, 'Ada Lovelace'), 0.0);

      await tester.testTextInput.receiveAction(TextInputAction.done);
      await tester.pump();
      expect(_fields(tester)[0].focusNode!.hasFocus, isFalse);
      expect(_fields(tester)[0].controller!.text, 'Grace Hopper');

      await tester.enterText(field, '');
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 10));
      expect(_hintOpacity(tester, 'Ada Lovelace'), inExclusiveRange(0.0, 1.0));
      await tester.pump(const Duration(milliseconds: 40));
      expect(_fields(tester)[0].controller!.text, isEmpty);
      expect(_hintOpacity(tester, 'Ada Lovelace'), 1.0);
    },
  );

  testWidgets('disabled field rejects pointer focus and hover feedback', (
    tester,
  ) async {
    await _pumpSection(tester, 'Text Inputs');
    final disabled = find.byType(TextField).at(4);
    await _reveal(tester, disabled);

    await tester.tap(disabled, warnIfMissed: false);
    await tester.pump();
    expect(_fields(tester)[4].focusNode!.hasFocus, isFalse);
    expect(_decorator(tester, disabled).isFocused, isFalse);
    expect(_decorator(tester, disabled).decoration.enabled, isFalse);

    // TextField still reports the raw hover, but InputDecoratorState.isHovering
    // ANDs it with decoration.enabled (input_decorator.dart:2065).
    final gesture = await _hoverOver(tester, disabled);
    expect(
      tester.widget<InputDecorator>(_decoratorOf(disabled)).isHovering,
      isTrue,
    );
    expect(_isHovering(tester, disabled), isFalse);
    expect(
      RendererBinding.instance.mouseTracker.debugDeviceActiveCursor(1),
      SystemMouseCursors.basic,
    );

    await _moveAway(tester, gesture);
    expect(_fields(tester)[4].focusNode!.hasFocus, isFalse);
  });

  testWidgets('real errorText clears when the value is corrected', (
    tester,
  ) async {
    await _pumpSection(tester, 'Text Inputs');
    final field = find.byType(TextField).at(3);
    await _reveal(tester, field);
    final scheme = _scheme(tester, field);

    // The error is owned by the TextField decoration: error border, error
    // label, and the error message in the helper slot.
    expect(_fields(tester)[3].decoration!.errorText, 'Enter a valid email');
    expect(_shellBorder(tester, field).bottom.color, scheme.error);
    expect(_inkColor(tester, find.text('Enter a valid email')), scheme.error);
    expect(_inkColor(tester, find.text('Email').at(1)), scheme.error);
    expect(tester.getSize(_shellOf(field)).height, 76);

    // Correcting the address removes the framework error state; the message and
    // the error styling disappear, and the supporting row collapses.
    await tester.tap(field);
    await tester.pump();
    await tester.enterText(field, 'ada@example.com');
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 200));

    expect(_fields(tester)[3].decoration!.errorText, isNull);
    expect(find.text('Enter a valid email'), findsNothing);
    expect(_decorator(tester, field).isFocused, isTrue);
    expect(_shellBorder(tester, field).bottom.color, scheme.primary);
    expect(_inkColor(tester, find.text('Email').at(1)), scheme.primary);
    expect(tester.getSize(_shellOf(field)).height, 59);
  });

  testWidgets('read-only keeps focus and selection but rejects edits', (
    tester,
  ) async {
    await _pumpSection(tester, 'Text Inputs');
    final field = find.byType(TextField).at(5);
    await _revealCentered(tester, field);
    final scheme = _scheme(tester, field);

    expect(_fields(tester)[5].readOnly, isTrue);
    expect(_fields(tester)[5].enabled, isTrue);
    expect(_decorator(tester, field).decoration.enabled, isTrue);

    await tester.tap(field);
    await tester.pump();
    expect(_fields(tester)[5].focusNode!.hasFocus, isTrue);
    expect(_decorator(tester, field).isFocused, isTrue);
    await tester.pump(const Duration(milliseconds: 200));
    expect(_shellBorder(tester, field).bottom.color, scheme.primary);

    // `TextField.readOnly` rejects edits at the editable layer; the writable
    // clear field below exercises the same input path successfully.
    expect(tester.widget<EditableText>(_editableOf(field)).readOnly, isTrue);
    expect(_fields(tester)[5].controller!.text, 'ada@example.com');

    // The Name field is scrolled out of view after revealing the read-only
    // row; bring it back before tapping so focus really moves.
    await _revealCentered(tester, find.byType(TextField).at(0));
    await tester.tap(find.byType(TextField).at(0));
    await tester.pump();
    expect(_fields(tester)[5].focusNode!.hasFocus, isFalse);
  });

  testWidgets('trailing clear action clears the field and keeps focus', (
    tester,
  ) async {
    await _pumpSection(tester, 'Text Inputs');
    final field = find.byType(TextField).at(6);
    await _reveal(tester, field);

    expect(find.byKey(const ValueKey('text-field-clear')), findsNothing);

    await tester.tap(field);
    await tester.pump();
    expect(_fields(tester)[6].focusNode!.hasFocus, isTrue);
    expect(find.byKey(const ValueKey('text-field-clear')), findsOneWidget);
    expect(_fields(tester)[6].decoration!.suffixIcon, isNotNull);

    // The action empties the value exactly like `Md3TextFieldState::clear`
    // without dropping focus (and the value label stays floated).
    await tester.tap(find.byKey(const ValueKey('text-field-clear')));
    await tester.pump();
    expect(_fields(tester)[6].controller!.text, isEmpty);
    expect(_fields(tester)[6].focusNode!.hasFocus, isTrue);
    expect(find.byKey(const ValueKey('text-field-clear')), findsNothing);

    // Typing brings the action back while the field still owns focus.
    await tester.enterText(field, 'needle');
    await tester.pump();
    expect(find.byKey(const ValueKey('text-field-clear')), findsOneWidget);
  });

  testWidgets('the selection toolbar previews the real Material actions', (
    tester,
  ) async {
    await _pumpSection(tester, 'Text Inputs');
    final toolbar = find.byKey(const ValueKey('selection-toolbar'));
    await _reveal(tester, toolbar);
    final scheme = _scheme(tester, toolbar);

    // Real `TextSelectionToolbarTextButton`s inside the crate's 44 dp /
    // 22 dp `surface` pill with one dp of elevation.
    expect(toolbar, findsOneWidget);
    expect(find.byType(TextSelectionToolbarTextButton), findsNWidgets(4));
    expect(tester.getSize(toolbar).height, 44);
    final material = tester.widget<Material>(toolbar);
    expect(material.color, scheme.surface);
    expect(material.elevation, 1);
    expect(material.borderRadius, BorderRadius.circular(22));
    for (final label in const <String>['Cut', 'Copy', 'Paste', 'Select all']) {
      expect(find.text(label), findsOneWidget, reason: label);
    }

    // Every action is a real button; activating one reports the request
    // through the toolbar semantics (the crate emits
    // `Md3TextSelectionActionRequested`).
    await tester.tap(find.text('Copy'));
    await tester.pump();
    expect(
      find.byWidgetPredicate(
        (widget) =>
            widget is Semantics &&
            widget.properties.label == 'Text selection · Copy requested',
      ),
      findsOneWidget,
    );
  });

  // -------------------------------------------------------------------------
  // Outlined text fields ('Text Fields – Outlined')
  // -------------------------------------------------------------------------

  testWidgets('outlined fields use real label/error and an animated outline', (
    tester,
  ) async {
    await _pumpSection(tester, 'Text Fields – Outlined');
    final field = find.byType(TextField).at(0);
    await _reveal(tester, field);
    final scheme = _scheme(tester, field);

    expect(_fields(tester)[0].decoration!.labelText, 'Name');
    expect(
      _fields(tester)[0].decoration!.floatingLabelBehavior,
      FloatingLabelBehavior.always,
    );

    var border = _shellBorder(tester, field);
    expect(border.top.color, scheme.outline);
    expect(border.bottom.color, scheme.outline);
    expect(border.top.width, 1);
    expect(border.bottom.width, 1);

    await tester.tap(field);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 80));
    border = _shellBorder(tester, field);
    expect(border.top.width, greaterThan(1));
    expect(border.top.width, lessThan(2));

    await tester.pump(const Duration(milliseconds: 200));
    border = _shellBorder(tester, field);
    expect(_decorator(tester, field).isFocused, isTrue);
    expect(border.top.color, scheme.primary);
    expect(border.bottom.color, scheme.primary);
    expect(border.top.width, 2);
    expect(border.bottom.width, 2);

    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 200));
    border = _shellBorder(tester, field);
    expect(_decorator(tester, field).isFocused, isFalse);
    expect(border.top.width, 1);
    expect(border.top.color, scheme.outline);
  });

  // -------------------------------------------------------------------------
  // Character counter ('Text Fields – Character Counter')
  // -------------------------------------------------------------------------

  testWidgets('the framework counter tracks the text and lives in a region', (
    tester,
  ) async {
    await _pumpSection(tester, 'Text Fields – Character Counter');
    // Autofocus is applied one frame after the section mounts.
    await tester.pump();
    final fields = _fields(tester);

    expect(fields, hasLength(5));
    expect(fields[0].maxLength, 20);
    expect(fields[0].controller!.text, 'Ada');
    expect(fields[1].maxLength, 7);
    expect(fields[1].controller!.text, 'ABC-123');
    expect(fields[2].maxLength, 7);
    expect(fields[2].decoration!.suffixIcon, isNotNull); // focused clear action
    expect(fields[3].maxLength, 20);
    expect(fields[4].maxLength, 7);

    // The gallery no longer suppresses the framework counter via buildCounter.
    expect(fields[0].buildCounter, isNull);
    expect(find.text('3/20'), findsNWidgets(2));
    expect(find.text('7/7'), findsNWidgets(3));

    final counter0 = find.descendant(
      of: _shellOf(find.byType(TextField).at(0)),
      matching: find.text('3/20'),
    );
    // Unfocused: the counter is not a live region.
    expect(_counterIsLive(counter0), isFalse);

    await tester.tap(find.byType(TextField).at(0));
    await tester.pump();
    expect(_counterIsLive(counter0), isTrue);

    await tester.enterText(find.byType(TextField).at(0), 'Grace');
    await tester.pump();
    expect(find.text('5/20'), findsOneWidget);
    expect(find.text('3/20'), findsOneWidget);
  });

  testWidgets('maxLength clamps input and the error counter stays', (
    tester,
  ) async {
    await _pumpSection(tester, 'Text Fields – Character Counter');
    final atLimit = find.byType(TextField).at(1);
    await _reveal(tester, atLimit);

    // LengthLimitingTextInputFormatter rejects a collapsed replacement that
    // exceeds the limit (text_formatter.dart:133-137).
    await tester.enterText(atLimit, 'ABCDEFGHIJ');
    await tester.pump();
    expect(_fields(tester)[1].controller!.text, 'ABC-123');
    expect(find.text('7/7'), findsNWidgets(3));

    await tester.enterText(atLimit, 'ABCD');
    await tester.pump();
    expect(_fields(tester)[1].controller!.text, 'ABCD');
    await tester.enterText(atLimit, 'ABCDEFGHIJ');
    await tester.pump();
    expect(_fields(tester)[1].controller!.text, 'ABCDEFG');
    expect(find.text('7/7'), findsNWidgets(3));

    // Fifth field: real error + framework counter. The expired-code message is
    // not correctable by typing and stays, like the Rust reference.
    final errorWithCounter = find.byType(TextField).at(4);
    await _reveal(tester, errorWithCounter);
    expect(_fields(tester)[4].decoration!.errorText, 'This code has expired');
    await tester.enterText(errorWithCounter, 'ZZZ');
    await tester.pump();
    expect(_fields(tester)[4].controller!.text, 'ZZZ');
    expect(_fields(tester)[4].decoration!.errorText, 'This code has expired');
    expect(find.text('3/7'), findsOneWidget);
  });

  testWidgets(
    'the focused counter clear action empties the field and keeps focus',
    (tester) async {
      await _pumpSection(tester, 'Text Fields – Character Counter');
      final field = find.byType(TextField).at(2);
      await _reveal(tester, field);
      await tester.pump();

      // The filtered capture focuses this short demo so the focus-gated action
      // is visible without moving the captured window.
      expect(_fields(tester)[2].focusNode!.hasFocus, isTrue);
      expect(find.byKey(const ValueKey('text-field-clear')), findsOneWidget);
      expect(find.text('7/7'), findsNWidgets(3));

      await tester.tap(find.byKey(const ValueKey('text-field-clear')));
      await tester.pump();
      expect(_fields(tester)[2].controller!.text, isEmpty);
      expect(_fields(tester)[2].focusNode!.hasFocus, isTrue);
      expect(find.text('0/7'), findsOneWidget);
      expect(find.text('7/7'), findsNWidgets(2));
      expect(find.byKey(const ValueKey('text-field-clear')), findsNothing);
    },
  );

  // -------------------------------------------------------------------------
  // Search bar ('Search – Search Bar')
  // -------------------------------------------------------------------------

  testWidgets(
    'search bars keep the crate inset, query callbacks and no icons',
    (tester) async {
      await _pumpSection(tester, 'Search – Search Bar');
      await tester.pump();
      final bars = tester
          .widgetList<SearchBar>(find.byType(SearchBar))
          .toList();
      expect(bars, hasLength(5));
      expect(bars[1].controller!.text, 'card');

      for (final (index, bar) in bars.indexed) {
        expect(bar.hintText, 'Search components', reason: 'bar $index');
        // The crate's bar renders no leading search icon; the trailing clear
        // action is focus-gated, so no bar shows it at rest.
        expect(bar.leading, isNull, reason: 'bar $index');
        expect(bar.trailing, isNull, reason: 'bar $index');
        expect(bar.onChanged, isNotNull, reason: 'bar $index');
        expect(bar.onSubmitted, isNotNull, reason: 'bar $index');
        // Disabled uses the framework state instead of a read-only lookalike.
        expect(bar.enabled, index != 3, reason: 'bar $index');
        expect(bar.readOnly, isFalse, reason: 'bar $index');
      }
      expect(
        find.descendant(
          of: find.byType(SearchBar),
          matching: find.byIcon(Icons.search),
        ),
        findsNothing,
      );
      expect(
        find.descendant(
          of: find.byType(SearchBar),
          matching: find.byType(IconButton),
        ),
        findsNothing,
      );

      // Geometry: 56 dp bar with the crate's 20 dp text inset (10 dp row
      // padding plus 10 dp around the inner field).
      final bar = find.byType(SearchBar).at(1);
      await _reveal(tester, bar);
      final Rect barRect = tester.getRect(bar);
      expect(barRect.height, 56);
      final Rect fieldRect = tester.getRect(_fieldOfBar(bar));
      expect(
        fieldRect.left - barRect.left,
        moreOrLessEquals(20, epsilon: 0.01),
      );
      expect(
        fieldRect.right,
        moreOrLessEquals(barRect.right - 20, epsilon: 0.01),
      );

      // Hover reaches the bar's InkWell and the inner decorator.
      final gesture = await _hoverOver(tester, bar);
      expect(_inkStates(tester, bar), contains(WidgetState.hovered));
      expect(_isHovering(tester, _fieldOfBar(bar)), isTrue);
      await _moveAway(tester, gesture);
      expect(_inkStates(tester, bar), isNot(contains(WidgetState.hovered)));

      // Typing runs onChanged (surfaced through the live-region status); the
      // hint fades out and no clear affordance appears.
      await tester.enterText(bar, 'cartography');
      await tester.pump();
      expect(bars[1].controller!.text, 'cartography');
      expect(
        find.byWidgetPredicate(
          (widget) =>
              widget is Semantics &&
              widget.properties.label == 'Query: cartography',
        ),
        findsOneWidget,
      );
      expect(_hintOpacityIn(tester, bar, 'Search components'), 0.0);
      expect(
        find.descendant(of: bar, matching: find.byType(IconButton)),
        findsNothing,
      );

      // The keyboard action runs onSubmitted and drops focus.
      await tester.tap(bar);
      await tester.pump();
      await tester.enterText(bar, 'cards');
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await tester.pump();
      expect(_innerFocus(tester, bar).hasFocus, isFalse);
      expect(
        find.byWidgetPredicate(
          (widget) =>
              widget is Semantics &&
              widget.properties.label == 'Query: cards, submitted: cards',
        ),
        findsOneWidget,
      );
    },
  );

  testWidgets('search clear action appears on focus and empties the query', (
    tester,
  ) async {
    await _pumpSection(tester, 'Search – Search Bar');
    final bar = find.byType(SearchBar).at(4);
    await _reveal(tester, bar);
    await tester.pump();

    // Focus-gated, like `Md3SearchClearButton`.
    expect(find.byKey(const ValueKey('search-clear')), findsNothing);
    await tester.tap(bar);
    await tester.pump();
    expect(_innerFocus(tester, bar).hasFocus, isTrue);
    expect(find.byKey(const ValueKey('search-clear')), findsOneWidget);

    // Focus elsewhere and the action disappears again.
    await tester.tap(find.byType(SearchBar).at(1));
    await tester.pump();
    expect(_innerFocus(tester, bar).hasFocus, isFalse);
    expect(find.byKey(const ValueKey('search-clear')), findsNothing);

    await tester.tap(bar);
    await tester.pump();
    expect(find.byKey(const ValueKey('search-clear')), findsOneWidget);

    await tester.tap(find.byKey(const ValueKey('search-clear')));
    await tester.pump();
    expect(tester.widget<SearchBar>(bar).controller!.text, isEmpty);
    expect(_innerFocus(tester, bar).hasFocus, isTrue);
    expect(find.byKey(const ValueKey('search-clear')), findsNothing);
    // The cleared query is reported through the same live-region status the
    // gallery already exposes for typing.
    expect(
      find.byWidgetPredicate(
        (widget) => widget is Semantics && widget.properties.label == 'Query: ',
      ),
      findsOneWidget,
    );

    await tester.enterText(bar, 'chip');
    await tester.pump();
    expect(find.byKey(const ValueKey('search-clear')), findsOneWidget);
  });

  testWidgets('holding a field selects a word and keeps the selection', (
    tester,
  ) async {
    await _pumpSection(tester, 'Text Inputs');
    final field = find.byType(TextField).at(1);
    await _reveal(tester, field);
    final editable = tester.state<EditableTextState>(_editableOf(field));
    expect(editable.textEditingValue.selection.isCollapsed, isTrue);

    final gesture = await tester.startGesture(
      tester.getTopLeft(_editableOf(field)) + const Offset(24, 10),
    );
    await tester.pump(const Duration(milliseconds: 700));
    final held = tester.state<EditableTextState>(_editableOf(field));
    expect(held.textEditingValue.selection.isCollapsed, isFalse);
    expect(
      held.textEditingValue.selection.textInside(held.textEditingValue.text),
      isNotEmpty,
    );

    await gesture.up();
    await tester.pump();
    // Releasing a hold keeps the selection and focus.
    expect(_fields(tester)[1].focusNode!.hasFocus, isTrue);
    expect(
      tester
          .state<EditableTextState>(_editableOf(field))
          .textEditingValue
          .selection
          .isCollapsed,
      isFalse,
    );
  });

  testWidgets('disabled search bar uses the framework disabled state', (
    tester,
  ) async {
    await _pumpSection(tester, 'Search – Search Bar');
    final disabledBar = find.byType(SearchBar).at(3);
    await _reveal(tester, disabledBar);

    final bar = tester.widget<SearchBar>(disabledBar);
    expect(bar.enabled, isFalse);
    expect(bar.readOnly, isFalse);
    expect(tester.widget<TextField>(_fieldOfBar(disabledBar)).enabled, isFalse);

    // SearchBar dims the whole surface to 38 % and ignores pointers
    // (search_anchor.dart:1766-1775). M3 applies the 38 % to the content, so
    // the gallery keeps the inner surface transparent and paints the 12 %
    // `onSurface` container (and border) behind it. The opaque colour is the
    // linear-light composite Bevy produces; see `_linearBlend`.
    final backdrop = _barBackdrop(tester, disabledBar);
    expect(_channels(backdrop.color!), <int>[234, 237, 228]);
    expect(
      _channels(_barForegroundBorder(tester, disabledBar)!.top.color),
      <int>[234, 237, 228],
    );
    expect(backdrop.boxShadow ?? const <BoxShadow>[], isEmpty);
    // The 1 px foreground border must not add layout height: the backdrop and
    // the bar both stay 56 dp (the old `decoration.border` made them 58 dp).
    expect(tester.getSize(_barContainerFinder(disabledBar)).height, 56);
    expect(tester.getSize(disabledBar).height, 56);

    final opacity = tester.widgetList<Opacity>(
      find.descendant(of: disabledBar, matching: find.byType(Opacity)),
    );
    expect(opacity.any((widget) => widget.opacity == 0.38), isTrue);
    expect(
      bar.backgroundColor!.resolve(const <WidgetState>{}),
      Colors.transparent,
    );
    expect(bar.side!.resolve(const <WidgetState>{}), BorderSide.none);

    await tester.tap(disabledBar, warnIfMissed: false);
    await tester.pump();
    expect(_innerFocus(tester, disabledBar).hasFocus, isFalse);

    final gesture = await _hoverOver(tester, disabledBar);
    expect(_inkStates(tester, disabledBar), isEmpty);
    expect(_isHovering(tester, _fieldOfBar(disabledBar)), isFalse);
    expect(
      RendererBinding.instance.mouseTracker.debugDeviceActiveCursor(1),
      SystemMouseCursors.basic,
    );
    await _moveAway(tester, gesture);
  });

  testWidgets('disabled search bar paints the measured Rust colours', (
    tester,
  ) async {
    await _pumpSection(tester, 'Search – Search Bar');
    final disabledBar = find.byType(SearchBar).at(3);
    await _reveal(tester, disabledBar);

    // `full_bevy_search_search_bar.png`, rows 347-402: container and 1 px
    // border are both onSurface 12 % over surface (233,237,228); the disabled
    // placeholder is onSurface 38 % over that (189,192,185). The opaque
    // values below are the same tokens blended in linear light, because the
    // sRGB-only Flutter raster would otherwise come out ~13/255 darker.
    final backdrop = _barBackdrop(tester, disabledBar);
    expect(_channels(backdrop.color!), <int>[234, 237, 228]);
    expect(
      _channels(_barForegroundBorder(tester, disabledBar)!.top.color),
      <int>[234, 237, 228],
    );
    expect(backdrop.boxShadow ?? const <BoxShadow>[], isEmpty);

    // SearchBar still wraps the content in Opacity(0.38), so the ink handed to
    // it is pre-divided; the composited hint/query must land on the Rust 38 %
    // `onSurface` value.
    final bar = tester.widget<SearchBar>(disabledBar);
    final hintInk = bar.hintStyle!.resolve(const <WidgetState>{})!.color!;
    expect(_channels(hintInk), <int>[118, 120, 114]);
    expect(
      _channels(bar.textStyle!.resolve(const <WidgetState>{})!.color!),
      <int>[118, 120, 114],
    );
    final container = backdrop.color!;
    int painted(double ink, double background) =>
        ((0.62 * background + 0.38 * ink) * 255).round();
    expect(painted(hintInk.r, container.r), closeTo(189, 1));
    expect(painted(hintInk.g, container.g), closeTo(192, 1));
    expect(painted(hintInk.b, container.b), closeTo(185, 1));
  });

  // -------------------------------------------------------------------------
  // Search view ('Search – Search View')
  // -------------------------------------------------------------------------

  testWidgets('search view uses real anchors over the expanded panel', (
    tester,
  ) async {
    await _pumpSection(tester, 'Search – Search View');
    expect(find.byType(SearchBar), findsNWidgets(4));
    expect(find.byType(SearchAnchor), findsNWidgets(4));
    expect(find.byType(EditableText), findsNWidgets(4));

    // The expanded state is still rendered below the bar, but from the same
    // ordered source that feeds the anchor.
    for (final label in <String>[
      'Components',
      'Tokens',
      'Card',
      'Button',
      'Chip',
      'Primary',
      'Surface',
      'Carousel',
      'Button group',
      'Fields',
      'Name',
      'Phone',
    ]) {
      expect(find.text(label), findsWidgets, reason: 'suggestion "$label"');
    }
    expect(find.text('Card'), findsNWidgets(2));
    expect(find.text('Carousel'), findsOneWidget);
    expect(find.text('Button group'), findsOneWidget);
    // The panel is the inert preview; the interactive rows live in the view.
    expect(find.byType(ListTile), findsNothing);
    expect(
      find.ancestor(of: find.text('Carousel'), matching: find.byType(InkWell)),
      findsNothing,
    );

    // The outer elevation shadow sits on a `scheme.surface` backdrop, so it
    // cannot bleed through the pill bar's rounded corner cutouts.
    final Finder anchor = find.byType(SearchAnchor).first;
    final Finder shadowSurface = find
        .ancestor(
          of: anchor,
          matching: find.byWidgetPredicate(
            (widget) =>
                widget is Container &&
                widget.decoration is BoxDecoration &&
                ((widget.decoration! as BoxDecoration).boxShadow?.isNotEmpty ??
                    false),
          ),
        )
        .first;
    final BoxDecoration shadowDecoration =
        tester.widget<Container>(shadowSurface).decoration! as BoxDecoration;
    expect(shadowDecoration.color, _scheme(tester, anchor).surface);
  });

  testWidgets('typing in a bar filters the expanded panel live', (
    tester,
  ) async {
    await _pumpSection(tester, 'Search – Search View');
    final filteredBar = find.byType(SearchBar).at(1);
    await _reveal(tester, filteredBar);
    expect(tester.widget<SearchBar>(filteredBar).controller!.text, 'car');

    await tester.enterText(filteredBar, 'zzz');
    await tester.pump();
    expect(tester.widget<SearchBar>(filteredBar).controller!.text, 'zzz');
    // Only the grouped panel still shows 'Card'; the filtered panel is empty.
    expect(find.text('Card'), findsOneWidget);
    expect(find.text('Carousel'), findsNothing);
    expect(find.text('Components'), findsNWidgets(2));

    await tester.enterText(filteredBar, 'car');
    await tester.pump();
    expect(find.text('Card'), findsNWidgets(2));
    expect(find.text('Carousel'), findsOneWidget);
    expect(find.text('Components'), findsNWidgets(3));
  });

  testWidgets('tapping a bar opens the real SearchView with filtered rows', (
    tester,
  ) async {
    await _pumpSection(tester, 'Search – Search View');
    final filteredBar = find.byType(SearchBar).at(1);
    await _openView(tester, filteredBar);

    // The route builds its list from the query; group headers are plain text,
    // the entries are selectable ListTiles.
    expect(find.byType(ListTile), findsNWidgets(2));
    expect(find.widgetWithText(ListTile, 'Card'), findsOneWidget);
    expect(find.widgetWithText(ListTile, 'Carousel'), findsOneWidget);

    // Typing in the view filters the suggestions and the inline panel alike.
    final viewBar = find.byType(SearchBar).last;
    await tester.enterText(viewBar, 'zzz');
    await tester.pump();
    await tester.pump();
    expect(find.byType(ListTile), findsNothing);
    expect(find.text('Carousel'), findsNothing);

    await tester.enterText(viewBar, 'car');
    await tester.pump();
    await tester.pump();
    expect(find.byType(ListTile), findsNWidgets(2));

    // Selecting a suggestion closes the view and commits its label.
    await tester.tap(find.widgetWithText(ListTile, 'Carousel'));
    await _closeView(tester);
    expect(find.byType(ListTile), findsNothing);
    expect(find.widgetWithText(ListTile, 'Carousel'), findsNothing);
    expect(tester.widget<SearchBar>(filteredBar).controller!.text, 'Carousel');
    // The filtered panel now shows only the selected entry; 'Card' remains in
    // the grouped preview's panel.
    expect(find.text('Carousel'), findsWidgets);
    expect(find.text('Card'), findsOneWidget);
  });

  testWidgets('keyboard traversal reaches suggestions and enter selects one', (
    tester,
  ) async {
    await _pumpSection(tester, 'Search – Search View');
    final groupedBar = find.byType(SearchBar).at(0);
    await _openView(tester, groupedBar);
    expect(find.byType(ListTile), findsNWidgets(5));

    // Tab moves focus from the view bar to the action buttons and then into
    // the suggestion list (WidgetsApp maps Tab to NextFocusIntent,
    // app.dart:1278).
    final label = await _tabToSuggestion(tester);
    expect(label, isNotNull);
    expect(tester.widget<SearchBar>(groupedBar).controller!.text, isNot(label));

    // Enter activates the focused ListTile and commits its label.
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await _closeView(tester);
    expect(find.byType(ListTile), findsNothing);
    expect(tester.widget<SearchBar>(groupedBar).controller!.text, label);
    expect(find.text(label!), findsWidgets);
  });

  testWidgets('escape closes the search view without changing the query', (
    tester,
  ) async {
    await _pumpSection(tester, 'Search – Search View');
    final filteredBar = find.byType(SearchBar).at(1);
    await _openView(tester, filteredBar);
    expect(find.byType(ListTile), findsNWidgets(2));

    // Escape -> DismissIntent -> Navigator.maybePop (routes.dart:975-990); the
    // view route is barrier-dismissible (search_anchor.dart:769).
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await _closeView(tester);
    expect(find.byType(ListTile), findsNothing);
    expect(tester.widget<SearchBar>(filteredBar).controller!.text, 'car');
  });

  testWidgets('clicking an inline suggestion commits its label', (
    tester,
  ) async {
    await _pumpSection(tester, 'Search – Search View');
    final clickableBar = find.byType(SearchBar).at(3);
    await _reveal(tester, clickableBar);
    await _reveal(tester, find.text('Phone'));
    expect(tester.widget<SearchBar>(clickableBar).controller!.text, isEmpty);

    // The row is a real `InkWell`, mirroring the crate's
    // `Md3SearchSuggestionButton` rows.
    expect(
      find.ancestor(of: find.text('Phone'), matching: find.byType(InkWell)),
      findsWidgets,
    );
    await tester.tap(find.text('Phone'));
    await tester.pump();

    expect(tester.widget<SearchBar>(clickableBar).controller!.text, 'Phone');
    // The query filters the inline panel exactly like the crate's
    // `grouped_suggestions`.
    expect(find.text('Name'), findsNothing);
    expect(find.text('Phone'), findsNWidgets(2));
  });

  testWidgets('the focused filtered bar clears into all suggestions', (
    tester,
  ) async {
    await _pumpSection(tester, 'Search – Search View');
    final filteredBar = find.byType(SearchBar).at(1);
    await _reveal(tester, filteredBar);
    await tester.pump();

    // The filtered capture focuses this bar so `Md3SearchClearButton` is part
    // of the screenshot.
    expect(_innerFocus(tester, filteredBar).hasFocus, isTrue);
    expect(find.byKey(const ValueKey('search-clear')), findsOneWidget);
    // 'car' hides 'Chip'; the grouped panel is the only one showing it.
    expect(find.text('Chip'), findsOneWidget);

    await tester.tap(find.byKey(const ValueKey('search-clear')));
    await tester.pump();
    expect(tester.widget<SearchBar>(filteredBar).controller!.text, isEmpty);
    expect(_innerFocus(tester, filteredBar).hasFocus, isTrue);
    // Clearing reveals the third filtered suggestion without closing the
    // inline view (the crate keeps `expanded` while clearing).
    expect(find.text('Chip'), findsNWidgets(2));
    expect(find.text('Carousel'), findsOneWidget);
  });

  testWidgets('back button closes the view and keeps the text', (tester) async {
    await _pumpSection(tester, 'Search – Search View');
    final dividedBar = find.byType(SearchBar).at(2);
    await _openView(tester, dividedBar);
    expect(find.widgetWithText(ListTile, 'Button group'), findsOneWidget);

    await tester.tap(find.byType(BackButton));
    await _closeView(tester);
    expect(find.byType(ListTile), findsNothing);
    expect(tester.widget<SearchBar>(dividedBar).controller!.text, 'but');
  });

  testWidgets('search bars keep their hover and focus runtime paths', (
    tester,
  ) async {
    await _pumpSection(tester, 'Search – Search View');
    final bar = find.byType(SearchBar).at(1);
    await _reveal(tester, bar);

    final gesture = await _hoverOver(tester, bar);
    expect(_inkStates(tester, bar), contains(WidgetState.hovered));
    await _moveAway(tester, gesture);

    await tester.enterText(bar, 'card');
    await tester.pump();
    await tester.enterText(bar, '');
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 60));
    expect(_hintOpacityIn(tester, bar, 'Search components'), 1.0);
  });
}
