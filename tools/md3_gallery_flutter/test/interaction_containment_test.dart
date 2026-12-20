// Runtime verification for the `Containment` section of the Material 3 gallery
// (Flutter side only).
//
// Rules followed here:
//  * only real gallery widgets are driven (`Dialog` + `ModalBarrier`,
//    `BottomSheet` + animation controller, `Drawer` side surface, `ListTile`
//    rows, `Card` + `InkWell`, `CarouselView` + `CarouselController`,
//    `ExpansionTile`, `DataTable`, `Stepper`);
//  * time is advanced exclusively with `pump(Duration)` — never
//    `pumpAndSettle`, never the wall clock, never `sleep`;
//  * every expectation is an assertion on widget state, an ink feature,
//    geometry, a scroll offset or a semantics value — no screenshot
//    comparisons.
//
// Source references name the file inside the package the gallery actually
// imports: `material_ui-1.12.0` (material moved out of the Flutter SDK; see the
// deprecation notice for `package:flutter/material.dart`). Gesture and
// animation line numbers refer to the Flutter SDK checkout the toolchain uses.
//
// All helpers live in this file so the test stays self-contained.

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:md3_gallery_flutter/main.dart';

/// Pumps the gallery with only the `Containment` section at 1280x900, DPR 1.
Future<void> _pumpContainment(
  WidgetTester tester, {
  bool reducedMotion = false,
}) async {
  tester.view.devicePixelRatio = 1.0;
  tester.view.physicalSize = const Size(1280, 900);
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    GalleryApp(
      sectionFilter: 'Containment',
      initialReducedMotion: reducedMotion,
    ),
  );
  await tester.pump();
  // The full-screen dialog autofocuses its primary action (the Rust preview
  // shows it focused); the focus change rebuilds the frame after the first
  // pump.
  await tester.pump();
}

/// Scrolls [finder] to the middle of the main gallery scroll view.
///
/// Centering keeps neighbouring rows/stages visible; aligning the target with
/// the leading viewport edge would hide the rest of a list block underneath the
/// control bar.
Future<void> _reveal(WidgetTester tester, Finder finder) async {
  expect(finder, findsWidgets, reason: 'target must be built by the gallery');
  await Scrollable.ensureVisible(
    tester.element(finder.first),
    alignment: 0.5,
    duration: Duration.zero,
  );
  await tester.pump();
}

/// Starts a mouse hover over [finder] and returns the gesture so the caller
/// can move it again or remove it (a tear-down removes it automatically).
Future<TestGesture> _hover(WidgetTester tester, Finder finder) async {
  final gesture = await tester.createGesture(kind: PointerDeviceKind.mouse);
  await gesture.addPointer(location: Offset.zero);
  addTearDown(gesture.removePointer);
  await tester.pump();
  await gesture.moveTo(tester.getCenter(finder));
  await tester.pump();
  return gesture;
}

/// The stage container of a dialog/sheet preview, addressed by its stable key.
Finder _stage(String key) => find.byKey(ValueKey<String>(key));

Finder _dialogStage(String title) => _stage('containment-dialog-$title');

Finder _bottomSheetStage(String title) =>
    _stage('containment-bottom-sheet-$title');

Finder _sideSheetStage(String title) => _stage('containment-side-sheet-$title');

/// The visible pill of a sheet drag handle, addressed by its stable key.
///
/// The key sits on the inner 32x4 (or 4x32) box, not on its padded slot, so
/// `getSize`/`getRect` report the crate's handle geometry.
Finder _dragHandle(String sheetTitle) =>
    find.byKey(ValueKey<String>('containment-drag-handle-Dismiss $sheetTitle'));

/// The stateful frame that `InkWell` builds under its stateless shell.
///
/// In material_ui 1.12 `InkWell` is a `StatelessWidget` (`ink_well.dart:300`,
/// `ink_well.dart:1582`); the pointer/hover bookkeeping lives in the private
/// `_InkResponseStateWidget`. It is addressed by its runtime type because the
/// gallery code cannot pass a `statesController` of its own, and the state's
/// public `statesController` getter (`ink_well.dart:955-956`) is the only way
/// to observe `WidgetState.hovered`/`pressed`/`disabled` at runtime.
Finder _inkResponseState(Finder inkWell) => find.descendant(
  of: inkWell,
  matching: find.byWidgetPredicate(
    (Widget widget) =>
        widget.runtimeType.toString() == '_InkResponseStateWidget',
  ),
);

/// Resolves the `WidgetState`s of the [InkWell] matched by [inkWell].
Set<WidgetState> _states(WidgetTester tester, Finder inkWell) {
  final stateful = _inkResponseState(inkWell);
  expect(stateful, findsOneWidget);
  final dynamic state = tester.state(stateful);
  final dynamic controller = state.statesController;
  return (controller.value as Set<WidgetState>).toSet();
}

/// Ink features currently painted by the nearest `Material` above [context].
///
/// `MaterialInkController` only exposes `addInkFeature`/`removeInkFeature`, but
/// the render object behind it exposes `debugInkFeatures` for tests
/// (Flutter SDK `material.dart:581-587`).
List<InkFeature> _inkFeatures(WidgetTester tester, Finder context) {
  final dynamic controller = Material.of(tester.element(context));
  final dynamic features = controller.debugInkFeatures;
  if (features == null) {
    return const <InkFeature>[];
  }
  return (features as List<InkFeature>).toList();
}

List<InkHighlight> _highlights(WidgetTester tester, Finder context) =>
    _inkFeatures(tester, context).whereType<InkHighlight>().toList();

/// The scroll position owned by the `CarouselView` matched by [carousel].
///
/// `CarouselView` builds a `CustomScrollView` driven by its controller
/// (`carousel.dart:735-758`, `carousel.dart:1924-1934`).
ScrollPosition _carouselPosition(WidgetTester tester, Finder carousel) {
  final scrollable = find
      .descendant(of: carousel, matching: find.byType(Scrollable))
      .first;
  return tester.state<ScrollableState>(scrollable).position;
}

/// Advances a just-released scrollable spring until it is completely at rest.
///
/// `CarouselScrollPhysics` snaps with a `ScrollSpringSimulation`
/// (`carousel.dart:1557-1577`); two one-second pumps leave the analytic spring
/// within well below a pixel and stop every ticker.
Future<void> _settle(WidgetTester tester) async {
  await tester.pump(const Duration(seconds: 1));
  await tester.pump(const Duration(seconds: 1));
}

/// The `InkWell` that fills the interactive card.
Finder get _interactiveCardInkWell => find.ancestor(
  of: find.text('Interactive card'),
  matching: find.byType(InkWell),
);

/// The `InkWell` inside [widget] (buttons wrap exactly one, a card one).
Finder _inkWellInside(Finder widget) =>
    find.descendant(of: widget, matching: find.byType(InkWell));

/// The `ListTile` that shows [label].
Finder _listTile(String label) =>
    find.ancestor(of: find.text(label), matching: find.byType(ListTile)).first;

/// The `ExpansionTile` whose header shows [title].
Finder _expansionTile(String title) => find
    .ancestor(of: find.text(title), matching: find.byType(ExpansionTile))
    .first;

/// The stepper stage of the given axis (`vertical` or `horizontal`).
Finder _stepper(String axis) =>
    find.byKey(ValueKey<String>('containment-stepper-$axis'));

/// The real `Stepper` inside [_stepper].
Finder _stepperWidget(String axis) =>
    find.descendant(of: _stepper(axis), matching: find.byType(Stepper));

/// The 8-bit sRGB channels of [color], as the raster paints them.
///
/// The disabled tones are opaque linear-light composites (see `_linearBlend`
/// in `text_input.dart`), so the assertions compare concrete channels like the
/// text-input section does.
List<int> _channels(Color color) => <int>[
  (color.r * 255).round(),
  (color.g * 255).round(),
  (color.b * 255).round(),
];

/// The 3 dp dialog focus-indicator ring (a decorated box with a border).
Finder _focusRing(Finder stage) => find.descendant(
  of: stage,
  matching: find.byWidgetPredicate((Widget widget) {
    if (widget is! DecoratedBox) {
      return false;
    }
    final decoration = widget.decoration;
    return decoration is BoxDecoration && decoration.border != null;
  }),
);

/// The `Semantics` node that reports the carousel's leading item.
Semantics _carouselSemantics(WidgetTester tester, String label) {
  final node = find
      .ancestor(
        of: find.byKey(ValueKey<String>('containment-carousel-$label')),
        matching: find.byType(Semantics),
      )
      .first;
  return tester.widget<Semantics>(node);
}

void main() {
  // -------------------------------------------------------------------------
  // Rest state and structure
  // -------------------------------------------------------------------------

  testWidgets('containment renders all groups and rests without tickers', (
    tester,
  ) async {
    await _pumpContainment(tester);

    // The section filter shows only Containment: every other `_Section` hits
    // the early `SizedBox.shrink` return (main.dart:1092-1095).
    expect(find.text('Containment'), findsOneWidget);
    for (final group in <String>[
      'Cards',
      'Dialogs',
      'Bottom sheets',
      'Side sheets',
      'Lists',
      'Carousel',
      'Dividers',
      'Expansion tiles',
      'Data table',
      'Stepper',
    ]) {
      expect(find.text(group), findsOneWidget, reason: 'group "$group"');
    }
    expect(find.text('Actions'), findsNothing);

    // Real framework components, not reconstructions.
    expect(find.byType(Dialog), findsNWidgets(3));
    expect(find.byType(BottomSheet), findsNWidgets(2));
    expect(find.byType(Drawer), findsNWidgets(2));
    // Six list rows plus the four expansion-tile headers.
    expect(find.byType(ListTile), findsNWidgets(10));
    expect(find.byType(ExpansionTile), findsNWidgets(4));
    expect(find.byType(DataTable), findsOneWidget);
    expect(find.byType(Stepper), findsNWidgets(2));
    expect(find.byType(CarouselView), findsNWidgets(4));

    // M3: containment surfaces only animate while they transition; a resting
    // carousel/sheet must not run a loop. The gallery's endless pulse lives in
    // the primitives catalog (`_MotionCard`, main.dart:906-913), which the
    // section filter removes (main.dart:517-520).
    expect(tester.binding.transientCallbackCount, 0);
    expect(tester.binding.hasScheduledFrame, isFalse);
  });

  // -------------------------------------------------------------------------
  // Interactive card: hover
  // -------------------------------------------------------------------------

  testWidgets('interactive card: hover sets hovered and fades in 50 ms', (
    tester,
  ) async {
    await _pumpContainment(tester);
    await _reveal(tester, find.text('Interactive card'));

    final inkWell = _interactiveCardInkWell;
    expect(inkWell, findsOneWidget);
    expect(_states(tester, inkWell), isNot(contains(WidgetState.hovered)));

    final gesture = await _hover(tester, inkWell);

    // Hover enters through `handleMouseEnter` -> `handleHoverChange`
    // (ink_well.dart:1379-1395) and sets `WidgetState.hovered` on the state
    // controller (ink_well.dart:1054-1057). M3 card states include hovered.
    expect(_states(tester, inkWell), contains(WidgetState.hovered));
    expect(_states(tester, inkWell), isNot(contains(WidgetState.pressed)));

    // The hover highlight is an `InkHighlight` on the card's `Material`
    // (ink_well.dart:1086-1094), created with the 50 ms hover fade
    // (ink_well.dart:1033-1041).
    final highlights = _highlights(tester, inkWell);
    expect(highlights, hasLength(1));
    expect(highlights.single.active, isTrue);
    expect(tester.binding.transientCallbackCount, greaterThan(0));

    await tester.pump(const Duration(milliseconds: 25));
    expect(
      tester.binding.transientCallbackCount,
      greaterThan(0),
      reason: '50 ms fade must still be running after 25 ms',
    );
    await tester.pump(const Duration(milliseconds: 20));
    expect(
      tester.binding.transientCallbackCount,
      greaterThan(0),
      reason: 'the fade cannot be over before its 50 ms duration',
    );
    // The ticker is started from a mouse event outside the frame, so its clock
    // begins with the first tick; 65 ms of pumped time therefore guarantees the
    // 50 ms fade (ink_well.dart:1033-1041) has completed.
    await tester.pump(const Duration(milliseconds: 20));
    expect(
      tester.binding.transientCallbackCount,
      0,
      reason: 'the hover fade ends after 50 ms (ink_well.dart:1038-1041)',
    );

    // Leaving the well deactivates the highlight (ink_well.dart:1386-1395):
    // the state flag drops immediately, the highlight fades out and is
    // disposed once the 50 ms reverse animation is dismissed
    // (ink_highlight.dart:86-104).
    await gesture.moveTo(Offset.zero);
    await tester.pump();
    expect(_states(tester, inkWell), isNot(contains(WidgetState.hovered)));
    final fading = _highlights(tester, inkWell);
    expect(fading, hasLength(1));
    expect(fading.single.active, isFalse);
    await tester.pump(const Duration(milliseconds: 20));
    expect(
      _highlights(tester, inkWell),
      hasLength(1),
      reason: 'the hover fade-out must not snap to its end state',
    );
    await tester.pump(const Duration(milliseconds: 50));
    expect(_highlights(tester, inkWell), isEmpty);
    expect(tester.binding.transientCallbackCount, 0);
  });

  // -------------------------------------------------------------------------
  // Interactive card: press, drag out, tap
  // -------------------------------------------------------------------------

  testWidgets('interactive card: press sets pressed and a drag-out cancels it', (
    tester,
  ) async {
    await _pumpContainment(tester);
    await _reveal(tester, find.text('Interactive card'));

    final inkWell = _interactiveCardInkWell;
    final center = tester.getCenter(inkWell);
    final gesture = await tester.startGesture(center);
    // The tap recognizer reports tap-down only once the press deadline elapsed
    // (`gestures/constants.dart:14`, `gestures/tap.dart:343-376`).
    await tester.pump(kPressTimeout);

    // Tap-down sets `WidgetState.pressed` and creates a highlight plus a
    // splash (`ink_well.dart:1249-1269`).
    expect(_states(tester, inkWell), contains(WidgetState.pressed));
    expect(
      _highlights(tester, inkWell).where((highlight) => highlight.active),
      hasLength(1),
    );
    expect(_inkFeatures(tester, inkWell), hasLength(2));

    // Moving beyond the tap slop cancels the tap: `handleTapCancel` removes the
    // pressed flag and cancels the splash (ink_well.dart:1285-1290).
    await gesture.moveBy(const Offset(40, 0));
    await tester.pump();
    await gesture.up();
    await tester.pump();
    expect(_states(tester, inkWell), isNot(contains(WidgetState.pressed)));
    expect(_states(tester, inkWell), isNot(contains(WidgetState.hovered)));

    // The cancelled ink animations are finite; nothing loops afterwards.
    await _settle(tester);
    expect(tester.binding.transientCallbackCount, 0);
  });

  testWidgets('interactive card: tap toggles an observable selected state', (
    tester,
  ) async {
    await _pumpContainment(tester);
    await _reveal(tester, find.text('Interactive card'));

    final card = find
        .ancestor(
          of: find.text('Interactive card'),
          matching: find.byType(Card),
        )
        .first;
    final scheme = Theme.of(tester.element(card)).colorScheme;
    expect(tester.widget<Card>(card).color, isNull);

    await tester.tap(find.text('Interactive card'));
    await tester.pump();
    expect(
      tester.widget<Card>(card).color?.toARGB32(),
      Color.alphaBlend(
        scheme.primary.withValues(alpha: 0.08),
        scheme.surfaceContainerLow,
      ).toARGB32(),
      reason: 'the tap emits an M3 primary state layer over the card',
    );

    await tester.tap(find.text('Interactive card'));
    await tester.pump();
    expect(tester.widget<Card>(card).color, isNull);

    await _settle(tester);
    expect(tester.binding.transientCallbackCount, 0);
  });

  // -------------------------------------------------------------------------
  // Disabled card: real M3 disabled state
  // -------------------------------------------------------------------------

  testWidgets('disabled card: disabled ink state, tone and no activation', (
    tester,
  ) async {
    await _pumpContainment(tester);
    await _reveal(tester, find.text('Disabled card'));

    final card = find
        .ancestor(of: find.text('Disabled card'), matching: find.byType(Card))
        .first;
    final inkWell = find.descendant(of: card, matching: find.byType(InkWell));
    expect(inkWell, findsOneWidget);
    expect(tester.widget<InkWell>(inkWell).onTap, isNull);

    // The null `onTap` publishes the framework's disabled state
    // (`ink_well.dart:960-965`) and excludes the card from focus/hover.
    expect(_states(tester, inkWell), contains(WidgetState.disabled));
    final cardWidget = tester.widget<Card>(card);
    expect(cardWidget.elevation, 0);
    // The M3 12 % `onSurface` container composites in linear light in Bevy
    // (`foundations/state_layer.rs`); the opaque sRGB equivalent over the
    // section surface (`surfaceContainerLow`) is (228, 232, 222). Flutter's
    // sRGB blend of the raw 0.12 alpha would render (215, 219, 210) and read
    // ~13/255 darker than the Rust capture — see `_linearBlend`.
    expect(_channels(cardWidget.color!), <int>[228, 232, 222]);

    // Disabled labels keep their semantic role and take the crate's 38 %
    // content opacity (`StateLayerTokens::DISABLED_CONTENT`), again composited
    // in linear light over the disabled container.
    final title = tester.widget<Text>(
      find.descendant(of: card, matching: find.text('Disabled card')),
    );
    final supporting = tester.widget<Text>(
      find.descendant(of: card, matching: find.text('Unavailable state.')),
    );
    expect(
      _channels(title.style!.color!),
      <int>[185, 188, 180],
      reason: 'disabled headline: onSurface at 38 % over the linear container',
    );
    expect(
      _channels(supporting.style!.color!),
      <int>[185, 188, 180],
      reason: 'disabled supporting: onSurface at 38 % (crate dims both lines)',
    );

    // Hovering and tapping must not create an ink feature; a disabled card has
    // no state overlays.
    final hover = await _hover(tester, card);
    expect(_states(tester, inkWell), isNot(contains(WidgetState.hovered)));
    expect(_inkFeatures(tester, find.text('Disabled card')), isEmpty);
    await hover.moveTo(Offset.zero);
    await tester.pump(const Duration(milliseconds: 60));
    await tester.tap(find.text('Disabled card'));
    await tester.pump(const Duration(milliseconds: 250));
    expect(_inkFeatures(tester, find.text('Disabled card')), isEmpty);
    expect(tester.binding.transientCallbackCount, 0);
  });

  // -------------------------------------------------------------------------
  // Dialogs: real Dialog widgets, scrim dismiss and action buttons
  // -------------------------------------------------------------------------

  testWidgets(
    'dialogs: real Dialog surfaces, scrim dismiss, reopen and actions',
    (tester) async {
      await _pumpContainment(tester);
      await _reveal(tester, find.text('Basic dialog'));

      final stage = _dialogStage('Basic dialog');
      final dialog = find.descendant(of: stage, matching: find.byType(Dialog));
      final barrier = find.descendant(
        of: stage,
        matching: find.byType(ModalBarrier),
      );
      expect(dialog, findsOneWidget);
      expect(barrier, findsOneWidget);

      // Scrim colour matches the Rust gallery's rendered stage pixels.
      final barrierWidget = tester.widget<ModalBarrier>(barrier);
      expect(
        barrierWidget.color!.a,
        moreOrLessEquals(0.158, epsilon: 0.001),
        reason: 'gallery scrim alpha, containment.dart:205-211',
      );
      expect(barrierWidget.dismissible, isTrue);

      // 92 % of the 1208 dp stage clamps to the crate's 560 dp dialog width.
      // The 180 dp height is the crate's auto layout: 24 dp padding, the
      // 32 dp headline line box (`headlineSmall` 24/32), the 20 dp supporting
      // line (`bodyMedium` 14/20), 48 dp actions and two 16 dp row gaps.
      final dialogSize = tester.getSize(dialog);
      expect(dialogSize.width, moreOrLessEquals(560, epsilon: 0.01));
      expect(dialogSize.height, moreOrLessEquals(180, epsilon: 0.01));

      // A tap on the barrier outside the surface dismisses the preview.
      final stageRect = tester.getRect(stage);
      await tester.tapAt(stageRect.topLeft + const Offset(8, 8));
      await tester.pump();
      expect(dialog, findsNothing);
      expect(find.text('Open Basic dialog'), findsOneWidget);

      // The closed preview can be reopened.
      await tester.tap(find.text('Open Basic dialog'));
      await tester.pump();
      expect(dialog, findsOneWidget);

      // The primary action is a real FilledButton and closes the preview.
      await tester.tap(
        find.descendant(
          of: stage,
          matching: find.widgetWithText(FilledButton, 'Confirm'),
        ),
      );
      await tester.pump();
      expect(dialog, findsNothing);
      await tester.pump(const Duration(milliseconds: 250));

      // The icon dialog keeps the crate's 252 dp height (the 240 dp stage
      // clips 6 dp at the top and bottom): the 180 dp body plus the 56 dp
      // medium icon target and one 16 dp gap.
      await _reveal(tester, find.text('Dialog with icon'));
      final iconStage = _dialogStage('Dialog with icon');
      final iconDialog = find.descendant(
        of: iconStage,
        matching: find.byType(Dialog),
      );
      expect(
        tester.getSize(iconDialog).height,
        moreOrLessEquals(252, epsilon: 0.01),
      );

      // The full-screen dialog fills the stage edge to edge.
      await _reveal(tester, find.text('Full-screen dialog'));
      final fullStage = _dialogStage('Full-screen dialog');
      final fullDialog = find.descendant(
        of: fullStage,
        matching: find.byType(Dialog),
      );
      expect(tester.getSize(fullDialog), tester.getSize(fullStage));
      expect(tester.binding.transientCallbackCount, 0);
    },
  );

  testWidgets('dialog actions: hover and press states, no disabled button', (
    tester,
  ) async {
    await _pumpContainment(tester);
    await _reveal(tester, find.text('Basic dialog'));

    final stage = _dialogStage('Basic dialog');
    final cancel = find.descendant(
      of: stage,
      matching: find.widgetWithText(TextButton, 'Cancel'),
    );
    final confirm = find.descendant(
      of: stage,
      matching: find.widgetWithText(FilledButton, 'Confirm'),
    );
    expect(cancel, findsOneWidget);
    expect(confirm, findsOneWidget);

    // M3 dialog actions are labelled buttons; the gallery's basic dialog uses
    // "Cancel"/"Confirm". A disabled action must not activate — every
    // containment action is enabled, so the disabled branch
    // (`button_style_button.dart:358-359`, `ink_well.dart:1002-1005`) is not
    // reachable here.
    expect(tester.widget<TextButton>(cancel).enabled, isTrue);
    expect(tester.widget<FilledButton>(confirm).enabled, isTrue);

    // Hovering the text button feeds `WidgetState.hovered` into the button's
    // controller, which is shared with its InkWell
    // (button_style_button.dart:351-353, 597; ink_well.dart:1054-1057).
    final cancelInkWell = _inkWellInside(cancel);
    expect(cancelInkWell, findsOneWidget);
    final hover = await _hover(tester, cancel);
    expect(_states(tester, cancelInkWell), contains(WidgetState.hovered));
    expect(
      _states(tester, cancelInkWell),
      isNot(contains(WidgetState.disabled)),
    );
    await hover.moveTo(Offset.zero);
    await tester.pump(const Duration(milliseconds: 60));
    expect(
      _states(tester, cancelInkWell),
      isNot(contains(WidgetState.hovered)),
    );

    // Pressing "Confirm" sets the pressed state for the duration of the press;
    // releasing it activates the dialog action and closes the preview.
    final confirmInkWell = _inkWellInside(confirm);
    final press = await tester.startGesture(tester.getCenter(confirm));
    await tester.pump(kPressTimeout);
    expect(_states(tester, confirmInkWell), contains(WidgetState.pressed));
    expect(
      _states(tester, confirmInkWell),
      isNot(contains(WidgetState.disabled)),
    );
    await press.up();
    await tester.pump();
    expect(
      find.descendant(of: stage, matching: find.byType(Dialog)),
      findsNothing,
      reason: 'the confirmed action dismisses the preview',
    );

    await tester.pump(const Duration(milliseconds: 250));
    expect(tester.binding.transientCallbackCount, 0);
  });

  // -------------------------------------------------------------------------
  // Full-screen dialog: focus trap and state-driven focus ring
  // -------------------------------------------------------------------------

  testWidgets('full-screen dialog traps focus and reflects it with the ring', (
    tester,
  ) async {
    await _pumpContainment(tester);
    await _reveal(tester, find.text('Full-screen dialog'));

    final stage = _dialogStage('Full-screen dialog');
    final close = find.descendant(
      of: stage,
      matching: find.widgetWithText(TextButton, 'Close'),
    );
    final save = find.descendant(
      of: stage,
      matching: find.widgetWithText(FilledButton, 'Save'),
    );
    expect(close, findsOneWidget);
    expect(save, findsOneWidget);

    final closeNode = tester.widget<TextButton>(close).focusNode!;
    final saveNode = tester.widget<FilledButton>(save).focusNode!;

    // The Rust preview shows the primary action focused: the real FilledButton
    // autofocuses and the ring follows `WidgetState.focused`.
    expect(saveNode.hasFocus, isTrue);
    expect(_focusRing(stage), findsOneWidget);
    final ringBorder =
        ((tester.widget<DecoratedBox>(_focusRing(stage)).decoration
                        as BoxDecoration)
                    .border!
                as Border)
            .top;
    expect(ringBorder.width, 3);
    expect(
      ringBorder.color.toARGB32(),
      Theme.of(tester.element(save)).colorScheme.secondary.toARGB32(),
    );

    // Tab moves to "Close" (the ring disappears while focus is elsewhere).
    await tester.sendKeyEvent(LogicalKeyboardKey.tab);
    await tester.pump();
    expect(closeNode.hasFocus, isTrue);
    expect(saveNode.hasFocus, isFalse);
    expect(_focusRing(stage), findsNothing);

    // The nested FocusScope uses TraversalEdgeBehavior.closedLoop, so the next
    // Tab wraps inside the dialog instead of leaving it.
    for (var press = 0; press < 3; press++) {
      await tester.sendKeyEvent(LogicalKeyboardKey.tab);
      await tester.pump();
      expect(
        closeNode.hasFocus || saveNode.hasFocus,
        isTrue,
        reason: 'Tab must stay inside the dialog (focus trap)',
      );
    }
    expect(saveNode.hasFocus, isTrue);
    expect(_focusRing(stage), findsOneWidget);
    // Let the button's 200 ms focus-state fade finish.
    await tester.pump(const Duration(milliseconds: 250));
    expect(tester.binding.transientCallbackCount, 0);
  });

  // -------------------------------------------------------------------------
  // Bottom sheets: real BottomSheet, drag and dismiss
  // -------------------------------------------------------------------------

  testWidgets('bottom sheet: drag translates and dismisses with an animation', (
    tester,
  ) async {
    await _pumpContainment(tester);
    await _reveal(tester, find.text('Standard bottom sheet'));

    final stage = _bottomSheetStage('Standard bottom sheet');
    final sheet = find.descendant(
      of: stage,
      matching: find.byType(BottomSheet),
    );
    expect(sheet, findsOneWidget);

    // The crate's sheet is 640 dp wide (clamped to the stage) and 100 dp high.
    final size = tester.getSize(sheet);
    expect(size.width, moreOrLessEquals(640, epsilon: 0.01));
    expect(size.height, moreOrLessEquals(100, epsilon: 0.01));
    // Docked to the leading stage edge.
    expect(
      tester.getTopLeft(sheet).dx,
      moreOrLessEquals(tester.getTopLeft(stage).dx, epsilon: 0.01),
    );

    // The handle is the crate's 32x4 dp pill, centred, with 4 dp above and
    // 12 dp below; the title therefore starts 32 dp below the sheet edge
    // (12 dp padding + 20 dp handle slot).
    final handle = _dragHandle('Standard bottom sheet');
    expect(handle, findsOneWidget);
    expect(tester.getSize(handle), const Size(32, 4));
    expect(
      tester.getCenter(handle).dx,
      moreOrLessEquals(tester.getCenter(sheet).dx, epsilon: 0.01),
    );
    final title = find.descendant(
      of: sheet,
      matching: find.text('Standard bottom sheet'),
    );
    expect(
      tester.getTopLeft(title).dy - tester.getTopLeft(sheet).dy,
      moreOrLessEquals(32, epsilon: 0.01),
    );

    // Dragging downwards moves the real sheet (the controller drives the
    // SlideTransition) instead of only painting a new offset. The first move
    // is consumed by the drag recognizer's touch slop.
    final drag = await tester.startGesture(tester.getCenter(sheet));
    await drag.moveBy(const Offset(0, 20));
    await tester.pump();
    final topBefore = tester.getTopLeft(sheet).dy;
    await drag.moveBy(const Offset(0, 50));
    await tester.pump();
    expect(tester.getTopLeft(sheet).dy, greaterThan(topBefore));

    // Releasing past the framework's close threshold dismisses the sheet; the
    // exit animation (200 ms) removes it from the tree at its end.
    await drag.moveBy(const Offset(0, 40));
    await tester.pump();
    await drag.up();
    await tester.pump();
    expect(sheet, findsOneWidget, reason: 'the sheet must animate out');
    await tester.pump(const Duration(milliseconds: 150));
    expect(sheet, findsOneWidget, reason: '200 ms exit animation still runs');
    await tester.pump(const Duration(milliseconds: 100));
    expect(sheet, findsNothing);
    expect(find.text('Open Standard bottom sheet'), findsOneWidget);

    // Reopen and verify the standard sheet has no scrim.
    await tester.tap(find.text('Open Standard bottom sheet'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    expect(sheet, findsOneWidget);
    expect(
      find.descendant(of: stage, matching: find.byType(ModalBarrier)),
      findsNothing,
    );
    expect(tester.binding.transientCallbackCount, 0);
  });

  testWidgets('modal bottom sheet: scrim dismisses and the barrier is real', (
    tester,
  ) async {
    await _pumpContainment(tester);
    await _reveal(tester, find.text('Modal bottom sheet'));

    final stage = _bottomSheetStage('Modal bottom sheet');
    final sheet = find.descendant(
      of: stage,
      matching: find.byType(BottomSheet),
    );
    final barrier = find.descendant(
      of: stage,
      matching: find.byType(ModalBarrier),
    );
    expect(sheet, findsOneWidget);
    expect(barrier, findsOneWidget);
    expect(
      tester.widget<ModalBarrier>(barrier).color!.a,
      moreOrLessEquals(0.158, epsilon: 0.001),
    );

    await tester.tapAt(tester.getRect(stage).topLeft + const Offset(8, 8));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    expect(sheet, findsNothing);
    expect(barrier, findsNothing);
    expect(find.text('Open Modal bottom sheet'), findsOneWidget);
    expect(tester.binding.transientCallbackCount, 0);
  });

  // -------------------------------------------------------------------------
  // Side sheets: real Drawer surface, drag and dismiss
  // -------------------------------------------------------------------------

  testWidgets('side sheets: real Drawer surface, drag-out and scrim dismiss', (
    tester,
  ) async {
    await _pumpContainment(tester);
    await _reveal(tester, find.text('Standard side sheet'));

    final standardStage = _sideSheetStage('Standard side sheet');
    final standard = find.descendant(
      of: standardStage,
      matching: find.byType(Drawer),
    );
    expect(standard, findsOneWidget);
    // Flutter's side surface is 150 dp wide and fills the 200 dp stage.
    expect(tester.getSize(standard), const Size(150, 200));
    expect(
      tester.getTopLeft(standard).dx,
      moreOrLessEquals(tester.getTopLeft(standardStage).dx, epsilon: 0.01),
    );

    // Side handle: vertical 4x32 dp pill, docked to the interior (right)
    // edge with the crate's 8 dp margin inside the 16 dp sheet padding.
    final standardHandle = _dragHandle('Standard side sheet');
    expect(standardHandle, findsOneWidget);
    expect(tester.getSize(standardHandle), const Size(4, 32));
    expect(
      tester.getTopRight(standardHandle).dx,
      moreOrLessEquals(tester.getTopRight(standard).dx - 24, epsilon: 0.01),
    );
    // 16 dp padding + the 32 dp handle slot put the title on y = 48 dp.
    final standardTitle = find.descendant(
      of: standard,
      matching: find.text('Standard side sheet'),
    );
    expect(
      tester.getTopLeft(standardTitle).dy - tester.getTopLeft(standard).dy,
      moreOrLessEquals(48, epsilon: 0.01),
    );

    // The horizontal drag translates the sheet; past the crate's 64 dp detent
    // distance the sheet closes. The first move is consumed by the drag
    // recognizer's touch slop.
    final drag = await tester.startGesture(tester.getCenter(standard));
    await drag.moveBy(const Offset(-20, 0));
    await tester.pump();
    final before = tester.getTopLeft(standard).dx;
    await drag.moveBy(const Offset(-60, 0));
    await tester.pump();
    expect(tester.getTopLeft(standard).dx, lessThan(before));

    await drag.moveBy(const Offset(-80, 0));
    await tester.pump();
    await drag.up();
    await tester.pump();
    expect(standard, findsOneWidget, reason: 'the exit animation must run');
    await tester.pump(const Duration(milliseconds: 250));
    expect(standard, findsNothing);
    expect(find.text('Open Standard side sheet'), findsOneWidget);

    // The modal variant docks trailing, paints a real barrier and dismisses on
    // a scrim tap.
    await _reveal(tester, find.text('Modal side sheet'));
    final modalStage = _sideSheetStage('Modal side sheet');
    final modal = find.descendant(
      of: modalStage,
      matching: find.byType(Drawer),
    );
    final barrier = find.descendant(
      of: modalStage,
      matching: find.byType(ModalBarrier),
    );
    expect(modal, findsOneWidget);
    expect(barrier, findsOneWidget);
    expect(
      tester.getTopRight(modal).dx,
      moreOrLessEquals(tester.getTopRight(modalStage).dx, epsilon: 0.01),
    );
    // The trailing sheet mirrors the handle to its interior (left) edge.
    final modalHandle = _dragHandle('Modal side sheet');
    expect(modalHandle, findsOneWidget);
    expect(tester.getSize(modalHandle), const Size(4, 32));
    expect(
      tester.getTopLeft(modalHandle).dx,
      moreOrLessEquals(tester.getTopLeft(modal).dx + 24, epsilon: 0.01),
    );
    final modalTitle = find.descendant(
      of: modal,
      matching: find.text('Modal side sheet'),
    );
    expect(
      tester.getTopLeft(modalTitle).dy - tester.getTopLeft(modal).dy,
      moreOrLessEquals(48, epsilon: 0.01),
    );
    expect(
      tester.widget<ModalBarrier>(barrier).color!.a,
      moreOrLessEquals(0.158, epsilon: 0.001),
    );

    await tester.tapAt(tester.getRect(modalStage).topLeft + const Offset(8, 8));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 250));
    expect(modal, findsNothing);
    expect(find.text('Open Modal side sheet'), findsOneWidget);
    expect(tester.binding.transientCallbackCount, 0);
  });

  // -------------------------------------------------------------------------
  // Escape dismissal (modal keyboard parity)
  // -------------------------------------------------------------------------

  testWidgets('escape dismisses an open dialog, bottom sheet and side sheet', (
    tester,
  ) async {
    await _pumpContainment(tester);

    // Basic dialog: focus an action inside the dialog, then press Escape.
    await _reveal(tester, find.text('Basic dialog'));
    final Finder dialogStage = _dialogStage('Basic dialog');
    final Finder dialog = find.descendant(
      of: dialogStage,
      matching: find.byType(Dialog),
    );
    expect(dialog, findsOneWidget);
    final Finder confirm = find.descendant(
      of: dialogStage,
      matching: find.widgetWithText(FilledButton, 'Confirm'),
    );
    tester.widget<FilledButton>(confirm).focusNode!.requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();
    expect(dialog, findsNothing);
    expect(find.text('Open Basic dialog'), findsOneWidget);

    // Standard bottom sheet: the stage itself owns the shortcut focus node.
    await _reveal(tester, find.text('Standard bottom sheet'));
    final Finder sheetStage = _bottomSheetStage('Standard bottom sheet');
    final Finder sheet = find.descendant(
      of: sheetStage,
      matching: find.byType(BottomSheet),
    );
    expect(sheet, findsOneWidget);
    Focus.of(
      tester.element(
        find.descendant(
          of: sheet,
          matching: find.text('Standard bottom sheet'),
        ),
      ),
    ).requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    expect(sheet, findsNothing);
    expect(find.text('Open Standard bottom sheet'), findsOneWidget);

    // Modal side sheet: same keyboard dismissal through the trailing drawer.
    await _reveal(tester, find.text('Modal side sheet'));
    final Finder sideStage = _sideSheetStage('Modal side sheet');
    final Finder drawer = find.descendant(
      of: sideStage,
      matching: find.byType(Drawer),
    );
    expect(drawer, findsOneWidget);
    Focus.of(
      tester.element(
        find.descendant(of: drawer, matching: find.text('Modal side sheet')),
      ),
    ).requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    expect(drawer, findsNothing);
    expect(find.text('Open Modal side sheet'), findsOneWidget);
  });

  // -------------------------------------------------------------------------
  // Lists: real ListTile rows, hover, press, keyboard focus and selection
  // -------------------------------------------------------------------------

  testWidgets('lists: ListTile hover, hold and keyboard activation', (
    tester,
  ) async {
    await _pumpContainment(tester);
    await _reveal(tester, find.text('One-line item'));

    final tile = _listTile('One-line item');
    final inkWell = _inkWellInside(tile);
    expect(inkWell, findsOneWidget);
    expect(tester.widget<ListTile>(tile).selected, isFalse);

    // Hover feeds the ListTile's InkWell like any other ink response.
    final hover = await _hover(tester, tile);
    expect(_states(tester, inkWell), contains(WidgetState.hovered));
    await hover.moveTo(Offset.zero);
    await tester.pump(const Duration(milliseconds: 60));
    expect(_states(tester, inkWell), isNot(contains(WidgetState.hovered)));

    // Keyboard focus lands on the row's InkWell. Enter activates the row and
    // moves the single selection (the initial selection is "Selected item").
    final focus = Focus.of(tester.element(find.text('One-line item')));
    focus.requestFocus();
    await tester.pump();
    expect(focus.hasFocus, isTrue);
    expect(_states(tester, inkWell), contains(WidgetState.focused));
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pump();
    expect(tester.widget<ListTile>(tile).selected, isTrue);
    expect(
      tester
          .widget<Text>(
            find.descendant(of: tile, matching: find.text('One-line item')),
          )
          .style!
          .color,
      Theme.of(tester.element(tile)).colorScheme.primary,
    );

    // Holding the three-line row reports the pressed state and activates it on
    // release, which moves the selection again.
    final threeLine = _listTile('Three-line item');
    final threeLineInkWell = _inkWellInside(threeLine);
    final press = await tester.startGesture(tester.getCenter(threeLine));
    await tester.pump(kPressTimeout);
    expect(_states(tester, threeLineInkWell), contains(WidgetState.pressed));
    await press.up();
    await tester.pump();
    expect(
      _states(tester, threeLineInkWell),
      isNot(contains(WidgetState.pressed)),
    );
    expect(tester.widget<ListTile>(threeLine).selected, isTrue);
    expect(tester.widget<ListTile>(tile).selected, isFalse);

    await _settle(tester);
    expect(tester.binding.transientCallbackCount, 0);
  });

  testWidgets('lists: selection moves across rows, disabled row stays inert', (
    tester,
  ) async {
    await _pumpContainment(tester);
    await _reveal(tester, find.text('Selected item'));

    final selected = _listTile('Selected item');
    final twoLine = _listTile('Two-line item');
    final disabled = _listTile('Disabled item');
    expect(tester.widget<ListTile>(selected).selected, isTrue);
    expect(tester.widget<ListTile>(twoLine).selected, isFalse);

    // Activating a sibling moves the single selection, like the crate's
    // `Md3List` observer.
    await tester.tap(find.text('Two-line item'));
    await tester.pump();
    expect(tester.widget<ListTile>(twoLine).selected, isTrue);
    expect(tester.widget<ListTile>(selected).selected, isFalse);

    // The disabled row is a real disabled ListTile: no tap target, no focus
    // and the disabled InkWell state.
    expect(tester.widget<ListTile>(disabled).enabled, isFalse);
    expect(tester.widget<ListTile>(disabled).onTap, isNull);
    final disabledInkWell = _inkWellInside(disabled);
    expect(_states(tester, disabledInkWell), contains(WidgetState.disabled));
    // The crate keeps a disabled tile transparent, so the row shows the
    // section surface instead of an opaque `surface` plate.
    final disabledMaterial = find
        .ancestor(
          of: find.text('Disabled item'),
          matching: find.byType(Material),
        )
        .first;
    expect(tester.widget<Material>(disabledMaterial).color, Colors.transparent);
    // Disabled content dims to the M3 38 % `onSurface` token instead of
    // staying fully opaque (`StateLayerTokens::DISABLED_CONTENT`); the opaque
    // sRGB tone is Bevy's linear-light composite over the section surface.
    expect(
      _channels(
        tester
            .widget<Text>(
              find.descendant(
                of: disabled,
                matching: find.text('Disabled item'),
              ),
            )
            .style!
            .color!,
      ),
      <int>[196, 199, 191],
    );
    await tester.tap(find.text('Disabled item'), warnIfMissed: false);
    await tester.pump(const Duration(milliseconds: 250));
    expect(tester.widget<ListTile>(twoLine).selected, isTrue);
    expect(tester.widget<ListTile>(disabled).selected, isFalse);
    await _settle(tester);
    expect(tester.binding.transientCallbackCount, 0);
  });

  testWidgets('lists: rows keep the crate geometry and segmented shape', (
    tester,
  ) async {
    await _pumpContainment(tester);
    await _reveal(tester, find.text('Three-line item'));

    final heights = <String, double>{
      'One-line item': 56,
      'Two-line item': 72,
      'Three-line item': 88,
      'Selected item': 72,
      'Disabled item': 56,
      'Segmented item': 72,
    };
    for (final entry in heights.entries) {
      expect(
        tester.getSize(_listTile(entry.key)).height,
        moreOrLessEquals(entry.value, epsilon: 0.01),
        reason: 'height of "${entry.key}"',
      );
    }

    // The segmented row is a rounded Material surface (12 dp), the others are
    // plain surface rows.
    final segmented = find
        .ancestor(
          of: find.text('Segmented item'),
          matching: find.byType(Material),
        )
        .first;
    final shape =
        tester.widget<Material>(segmented).shape! as RoundedRectangleBorder;
    expect(
      (shape.borderRadius as BorderRadius).topLeft.x,
      moreOrLessEquals(12, epsilon: 0.01),
    );
    final standard = find
        .ancestor(
          of: find.text('One-line item'),
          matching: find.byType(Material),
        )
        .first;
    expect(tester.widget<Material>(standard).shape, isNull);

    // Dividers centre the 1 dp hairline in the 16 dp box (the crate's
    // `justify_content: Center` divider node) and expose the 16 dp inset.
    final List<Divider> dividers = tester
        .widgetList<Divider>(find.byType(Divider))
        .toList();
    expect(dividers, isNotEmpty);
    expect(dividers.every((Divider divider) => divider.height == 16), isTrue);
    expect(dividers.every((Divider divider) => divider.thickness == 1), isTrue);
    expect(
      dividers.where((Divider divider) => divider.indent == 16).length,
      2,
      reason: 'the list and the Divider previews each show one inset line',
    );
  });

  // -------------------------------------------------------------------------
  // CarouselView: drag, snap and hover
  // -------------------------------------------------------------------------

  testWidgets('carousel: dragging snaps to whole items and clamps at 0', (
    tester,
  ) async {
    await _pumpContainment(tester);
    final carouselFinder = find.byType(CarouselView).first;
    await _reveal(tester, carouselFinder);

    final carousel = tester.widget<CarouselView>(carouselFinder);
    final itemExtent = carousel.itemExtent;
    expect(itemExtent, isNotNull);
    // The gallery enables snapping for every stage (containment.dart).
    expect(carousel.itemSnapping, isTrue);

    final position = _carouselPosition(tester, carouselFinder);
    expect(position.pixels, 0.0);

    // A drag shorter than half an item snaps back to the current item
    // (`_getTargetPixels` rounds, carousel.dart:1529-1555).
    await tester.drag(carouselFinder, Offset(-itemExtent! * 0.3, 0));
    await tester.pump();
    await _settle(tester);
    expect(position.pixels, moreOrLessEquals(0.0, epsilon: 0.01));
    expect(tester.binding.transientCallbackCount, 0);

    // Dragging 1.2 items advances by exactly one item extent.
    await tester.drag(carouselFinder, Offset(-itemExtent * 1.2, 0));
    await tester.pump();
    await _settle(tester);
    expect(position.pixels, moreOrLessEquals(itemExtent, epsilon: 0.5));
    expect(tester.binding.transientCallbackCount, 0);

    // The leading edge is the hard minimum: dragging back past it clamps at 0
    // (carousel.dart:1565-1569, `minScrollExtent`).
    await tester.drag(carouselFinder, Offset(itemExtent * 2, 0));
    await tester.pump();
    await _settle(tester);
    expect(position.pixels, 0.0);
    expect(tester.binding.transientCallbackCount, 0);
  });

  testWidgets('carousel: an item shows the M3 hover overlay', (tester) async {
    await _pumpContainment(tester);
    final carouselFinder = find.byType(CarouselView).first;
    await _reveal(tester, carouselFinder);

    // `CarouselView.enableSplash` defaults to true and wraps every item in a
    // `Material` + `InkWell` (carousel.dart:660-675).
    final itemInkWells = find.descendant(
      of: carouselFinder,
      matching: find.byType(InkWell),
    );
    expect(itemInkWells, findsWidgets);

    final center = tester.getCenter(carouselFinder);
    Finder? hoveredItem;
    for (var index = 0; index < itemInkWells.evaluate().length; index++) {
      final candidate = itemInkWells.at(index);
      if (tester.getRect(candidate).contains(center)) {
        hoveredItem = candidate;
        break;
      }
    }
    expect(
      hoveredItem,
      isNotNull,
      reason: 'an item covers the carousel centre',
    );

    final hover = await _hover(tester, hoveredItem!);
    expect(_states(tester, hoveredItem), contains(WidgetState.hovered));

    // M3 carousel item states: hovered -> onSurface at 8 % opacity
    // (carousel.dart:645-651).
    final overlay = tester.widget<InkWell>(hoveredItem).overlayColor;
    final scheme = Theme.of(tester.element(hoveredItem)).colorScheme;
    expect(overlay, isNotNull);
    expect(
      overlay!.resolve(<WidgetState>{WidgetState.hovered})!.toARGB32(),
      scheme.onSurface.withValues(alpha: 0.08).toARGB32(),
    );

    await hover.moveTo(Offset.zero);
    await tester.pump();
    expect(_states(tester, hoveredItem), isNot(contains(WidgetState.hovered)));
    await tester.pump(const Duration(milliseconds: 60));
    expect(tester.binding.transientCallbackCount, 0);
  });

  testWidgets('carousel: tapping an item animates the controller and index', (
    tester,
  ) async {
    await _pumpContainment(tester);
    final carouselFinder = find.byType(CarouselView).first;
    await _reveal(tester, carouselFinder);

    final carousel = tester.widget<CarouselView>(carouselFinder);
    expect(carousel.controller, isNotNull);
    expect(carousel.onTap, isNotNull);
    expect(carousel.onIndexChanged, isNotNull);
    expect(
      _carouselSemantics(tester, 'Multi-browse').properties.value,
      'Item 1 of 5',
    );

    final itemExtent = carousel.itemExtent!;
    final position = _carouselPosition(tester, carouselFinder);
    expect(position.pixels, 0.0);

    // Tap the second item: `CarouselView` forwards the item index to the
    // gallery's `onTap`, which animates the shared controller to that item.
    final rect = tester.getRect(carouselFinder);
    await tester.tapAt(
      rect.topLeft + Offset(itemExtent * 1.5, rect.height / 2),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));

    expect(position.pixels, moreOrLessEquals(itemExtent, epsilon: 0.5));
    expect(
      _carouselSemantics(tester, 'Multi-browse').properties.value,
      'Item 2 of 5',
    );
    await _settle(tester);
    expect(tester.binding.transientCallbackCount, 0);
  });

  // -------------------------------------------------------------------------
  // Expansion tiles
  // -------------------------------------------------------------------------

  testWidgets('expansion tiles: four variants with 56 dp headers', (
    tester,
  ) async {
    await _pumpContainment(tester);

    final collapsed = _expansionTile('Collapsed tile');
    final expanded = _expansionTile('Initially expanded');
    final leading = _expansionTile('Leading icon');
    final disabled = _expansionTile('Disabled tile');
    for (final tile in <Finder>[collapsed, expanded, leading, disabled]) {
      expect(tile, findsOneWidget);
    }

    // Header 56 dp plus the crate's always-present 1 dp top/bottom border
    // (transparent while collapsed).
    expect(
      tester.getSize(collapsed).height,
      moreOrLessEquals(58, epsilon: 0.01),
    );
    expect(tester.getSize(leading).height, moreOrLessEquals(58, epsilon: 0.01));
    // `initiallyExpanded` renders two 20 dp rows plus the 8 dp row gap.
    expect(
      tester.getSize(expanded).height,
      moreOrLessEquals(106, epsilon: 0.01),
    );

    // A collapsed tile removes its body from the tree (`maintainState` is
    // false), the initially expanded one keeps it.
    expect(find.text('Collapsed row one'), findsNothing);
    expect(find.text('Expanded row one'), findsOneWidget);

    expect(tester.widget<ExpansionTile>(collapsed).enabled, isTrue);
    expect(tester.widget<ExpansionTile>(disabled).enabled, isFalse);
    expect(tester.widget<ExpansionTile>(leading).leading, isNotNull);

    // Typography of the header block and the body rows.
    final scheme = Theme.of(tester.element(collapsed)).colorScheme;
    final title = tester.widget<Text>(
      find.descendant(of: collapsed, matching: find.text('Collapsed tile')),
    );
    expect(title.style!.fontSize, 16);
    expect(title.style!.height, moreOrLessEquals(24 / 16, epsilon: 0.001));
    expect(title.style!.color, scheme.onSurface);
    final subtitle = tester.widget<Text>(
      find.descendant(of: leading, matching: find.text('Supporting text')),
    );
    expect(subtitle.style!.fontSize, 14);
    expect(subtitle.style!.height, moreOrLessEquals(20 / 14, epsilon: 0.001));
    expect(subtitle.style!.color, scheme.onSurfaceVariant);
    final row = tester.widget<Text>(
      find.descendant(of: expanded, matching: find.text('Expanded row one')),
    );
    expect(row.style!.fontSize, 14);
    expect(row.style!.color, scheme.onSurface);
    expect(tester.binding.transientCallbackCount, 0);
  });

  testWidgets('expansion tiles: tap expands over 200 ms, chevron turns 0.5', (
    tester,
  ) async {
    await _pumpContainment(tester);
    final tile = _expansionTile('Collapsed tile');
    await _reveal(tester, tile);

    final body = find.text('Collapsed row one');
    expect(body, findsNothing);
    final chevron = find
        .descendant(of: tile, matching: find.byType(RotationTransition))
        .first;
    expect(tester.widget<RotationTransition>(chevron).turns.value, 0);

    await tester.tap(tile);
    await tester.pump();
    expect(body, findsOneWidget);

    // The crate and Flutter both run the 200 ms `Curves.easeIn` half-turn.
    await tester.pump(const Duration(milliseconds: 100));
    final halfTurn = tester.widget<RotationTransition>(chevron).turns.value;
    expect(halfTurn, greaterThan(0));
    expect(halfTurn, lessThan(0.5));

    await tester.pump(const Duration(milliseconds: 120));
    expect(
      tester.widget<RotationTransition>(chevron).turns.value,
      moreOrLessEquals(0.5, epsilon: 0.01),
    );
    expect(tester.getSize(tile).height, moreOrLessEquals(106, epsilon: 0.01));
    // The tap ink ripple runs longer than the 200 ms expansion animation.
    await _settle(tester);
    expect(tester.binding.transientCallbackCount, 0);

    // Tapping again collapses the body back out of the tree.
    await tester.tap(tile);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 240));
    expect(body, findsNothing);
    expect(
      tester.widget<RotationTransition>(chevron).turns.value,
      lessThan(0.01),
    );
    await _settle(tester);
    expect(tester.binding.transientCallbackCount, 0);
  });

  testWidgets('expansion tiles: the disabled tile never toggles', (
    tester,
  ) async {
    await _pumpContainment(tester);
    final tile = _expansionTile('Disabled tile');
    await _reveal(tester, tile);

    expect(tester.widget<ExpansionTile>(tile).enabled, isFalse);
    await tester.tap(tile, warnIfMissed: false);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 250));
    expect(find.text('Disabled row'), findsNothing);
    expect(tester.getSize(tile).height, moreOrLessEquals(58, epsilon: 0.01));
    await _settle(tester);
    expect(tester.binding.transientCallbackCount, 0);
  });

  // -------------------------------------------------------------------------
  // Data table
  // -------------------------------------------------------------------------

  testWidgets('data table: crate metrics, numeric alignment and selected row', (
    tester,
  ) async {
    await _pumpContainment(tester);
    final tableFinder = find.byType(DataTable);
    await _reveal(tester, find.text('Calories'));

    final table = tester.widget<DataTable>(tableFinder);
    expect(table.headingRowHeight, 56);
    expect(table.dataRowMinHeight, 48);
    expect(table.dataRowMaxHeight, 48);
    expect(table.horizontalMargin, 24);
    expect(table.columnSpacing, 56);
    expect(table.dividerThickness, 1);
    expect(table.showBottomBorder, isTrue);
    expect(table.sortColumnIndex, 0);
    expect(table.sortAscending, isTrue);
    expect(table.columns, hasLength(3));
    expect(table.columns[1].numeric, isTrue);
    expect(table.columns[2].numeric, isTrue);
    // Equal-width columns mirror the crate's `flex_grow: 1.0` cells.
    expect(
      table.columns.every((column) => column.columnWidth is FlexColumnWidth),
      isTrue,
    );
    expect(table.rows, hasLength(4));
    expect(table.rows.where((row) => row.selected), hasLength(1));

    // 56 dp heading + four 48 dp rows; the dividers are painted inside the row
    // boxes, and the gallery padding restores the crate's five 1 dp nodes.
    expect(
      tester.getSize(tableFinder).height,
      moreOrLessEquals(248, epsilon: 0.01),
    );

    final tableRect = tester.getRect(tableFinder);
    // The first column starts on the 24 dp margin, the last numeric column
    // ends on it.
    expect(
      tester.getTopLeft(find.text('Cupcake')).dx,
      moreOrLessEquals(tableRect.left + 24, epsilon: 0.5),
    );
    expect(
      tester
          .getTopRight(
            find.descendant(of: tableFinder, matching: find.text('5')),
          )
          .dx,
      moreOrLessEquals(tableRect.right - 24, epsilon: 0.5),
    );

    // Selected row: 8 % `primary` layer plus `primary` text.
    final scheme = Theme.of(tester.element(tableFinder)).colorScheme;
    final selected = table.rows.firstWhere((row) => row.selected);
    expect(
      selected.color!.resolve(<WidgetState>{WidgetState.selected})!.toARGB32(),
      Color.alphaBlend(
        scheme.primary.withValues(alpha: 0.08),
        scheme.surfaceContainerLow,
      ).toARGB32(),
    );
    expect(
      tester.widget<Text>(find.text('Yoghurt')).style!.color,
      scheme.primary,
    );

    // The sorted heading lifts to `onSurface` and carries the `▲` suffix.
    expect(
      tester.widget<Text>(find.text('Dish')).style!.color,
      scheme.onSurface,
    );
    expect(
      tester.widget<Text>(find.text('Calories')).style!.color,
      scheme.onSurfaceVariant,
    );
    expect(find.text('▲'), findsOneWidget);
    expect(tester.binding.transientCallbackCount, 0);
  });

  testWidgets('data table: sorting moves the indicator and reorders the rows', (
    tester,
  ) async {
    await _pumpContainment(tester);
    final tableFinder = find.byType(DataTable);
    await _reveal(tester, find.text('Calories'));

    String firstDessert() {
      final DataTable table = tester.widget<DataTable>(tableFinder);
      final Text text = table.rows.first.cells.first.child as Text;
      return text.data!;
    }

    expect(firstDessert(), 'Cupcake');
    expect(find.text('▲'), findsOneWidget);

    // Tapping the "Calories" heading sorts ascending (159 first).
    await tester.tap(find.text('Calories'));
    await tester.pump();
    var table = tester.widget<DataTable>(tableFinder);
    expect(table.sortColumnIndex, 1);
    expect(table.sortAscending, isTrue);
    expect(firstDessert(), 'Yoghurt');
    expect(find.text('▲'), findsOneWidget);

    // A second tap reverses the order (305 first) and flips the suffix.
    await tester.tap(find.text('Calories'));
    await tester.pump();
    table = tester.widget<DataTable>(tableFinder);
    expect(table.sortAscending, isFalse);
    expect(firstDessert(), 'Cupcake');
    expect(find.text('▼'), findsOneWidget);

    // A different column starts ascending again (alphabetical by dessert).
    await tester.tap(find.text('Dish'));
    await tester.pump();
    table = tester.widget<DataTable>(tableFinder);
    expect(table.sortColumnIndex, 0);
    expect(table.sortAscending, isTrue);
    expect(firstDessert(), 'Cupcake');
    // Sorting headings build real ink ripples; let them finish before
    // asserting the table is at rest.
    await _settle(tester);
    expect(tester.binding.transientCallbackCount, 0);
  });

  // -------------------------------------------------------------------------
  // Stepper
  // -------------------------------------------------------------------------

  testWidgets('stepper: vertical states, 24 dp markers and step navigation', (
    tester,
  ) async {
    await _pumpContainment(tester);
    final finder = _stepper('vertical');
    await _reveal(tester, find.text('Vertical stepper'));

    final stepper = tester.widget<Stepper>(_stepperWidget('vertical'));
    expect(stepper.type, StepperType.vertical);
    expect(stepper.currentStep, 1);
    expect(stepper.elevation, isNull);
    expect(stepper.steps, hasLength(5));
    expect(stepper.steps.map((Step step) => step.state).toList(), <StepState>[
      StepState.indexed,
      StepState.editing,
      StepState.complete,
      StepState.error,
      StepState.disabled,
    ]);
    expect(stepper.steps[1].isActive, isTrue);
    expect(stepper.steps[0].isActive, isFalse);

    // The vertical layout zeroes `stepIconMargin`, so the marker column is the
    // crate's 16 + 24 + 16 dp and each circle exactly 24 dp (the error step
    // paints the framework's triangle instead).
    final markers = find.descendant(
      of: finder,
      matching: find.byType(AnimatedContainer),
    );
    expect(markers, findsNWidgets(4));
    for (var index = 0; index < 4; index++) {
      expect(tester.getSize(markers.at(index)), const Size(24, 24));
    }

    // Marker and title roles per state.
    final scheme = Theme.of(tester.element(finder)).colorScheme;
    Color titleColor(String label) => tester
        .widget<Text>(find.descendant(of: finder, matching: find.text(label)))
        .style!
        .color!;
    expect(titleColor('Editing'), scheme.primary);
    expect(titleColor('Complete'), scheme.onSurface);
    expect(titleColor('Error'), scheme.error);
    // Disabled content dims to `onSurface` at 38 %, composited in linear light
    // over the section surface (the crate's `spawn_text_tinted` path).
    expect(_channels(titleColor('Disabled')), <int>[196, 199, 191]);
    expect(
      tester
          .widget<Text>(
            find.descendant(of: finder, matching: find.text('Active step')),
          )
          .style!
          .fontSize,
      12,
    );

    // Tapping an enabled header moves the current step.
    await tester.tap(
      find.descendant(of: finder, matching: find.text('Step number only')),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 250));
    expect(tester.widget<Stepper>(_stepperWidget('vertical')).currentStep, 0);

    // The disabled header is inert.
    await _reveal(
      tester,
      find.descendant(of: finder, matching: find.text('Disabled')),
    );
    await tester.tap(
      find.descendant(of: finder, matching: find.text('Disabled')),
      warnIfMissed: false,
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 250));
    expect(tester.widget<Stepper>(_stepperWidget('vertical')).currentStep, 0);
    await _settle(tester);
    expect(tester.binding.transientCallbackCount, 0);
  });

  testWidgets('stepper: horizontal layout keeps the 188 dp stage', (
    tester,
  ) async {
    await _pumpContainment(tester);
    final finder = _stepper('horizontal');
    await _reveal(tester, find.text('Horizontal stepper'));

    expect(tester.getSize(finder).height, moreOrLessEquals(188, epsilon: 0.01));
    final stepper = tester.widget<Stepper>(_stepperWidget('horizontal'));
    expect(stepper.type, StepperType.horizontal);
    expect(stepper.currentStep, 1);
    // The Rust stepper is flat; the framework's default elevation 2 is pinned
    // to 0 in the gallery.
    expect(stepper.elevation, 0);
    expect(stepper.steps, hasLength(3));
    expect(stepper.steps.map((Step step) => step.state).toList(), <StepState>[
      StepState.indexed,
      StepState.editing,
      StepState.complete,
    ]);

    // The horizontal row keeps the framework's default icon margin (24 dp
    // circles), because Flutter hard-codes a 72 dp icon row there.
    final markers = find.descendant(
      of: finder,
      matching: find.byType(AnimatedContainer),
    );
    expect(markers, findsNWidgets(3));
    expect(tester.getSize(markers.first), const Size(24, 24));

    // Tapping a horizontal header moves `currentStep`.
    await _reveal(
      tester,
      find.descendant(of: finder, matching: find.text('Complete')),
    );
    await tester.tap(
      find.descendant(of: finder, matching: find.text('Complete')),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 250));
    expect(tester.widget<Stepper>(_stepperWidget('horizontal')).currentStep, 2);
    await _settle(tester);
    expect(tester.binding.transientCallbackCount, 0);
  });

  // -------------------------------------------------------------------------
  // Reduced motion
  // -------------------------------------------------------------------------

  testWidgets('gallery reduced-motion flag reaches MediaQuery but does not '
      'shorten AnimationController ink fades', (tester) async {
    await _pumpContainment(tester, reducedMotion: true);
    await _reveal(tester, find.text('Interactive card'));

    // `initialReducedMotion` is now forwarded as
    // `MediaQuery.disableAnimations` (main.dart) so every section can read it.
    expect(
      MediaQuery.of(tester.element(find.text('Interactive card')))
          .disableAnimations,
      isTrue,
    );
    // Framework animations (InkWell hover fades) are driven by
    // `SemanticsBinding.disableAnimations`, which a MediaQuery override cannot
    // change (media_query.dart `disableAnimations` docs), so the 50 ms fade
    // still runs at full length.
    final inkWell = _interactiveCardInkWell;
    final gesture = await _hover(tester, inkWell);
    expect(_states(tester, inkWell), contains(WidgetState.hovered));
    await tester.pump(const Duration(milliseconds: 25));
    expect(
      tester.binding.transientCallbackCount,
      greaterThan(0),
      reason: '50 ms hover fade still runs with the gallery flag enabled',
    );
    await tester.pump(const Duration(milliseconds: 20));
    expect(
      tester.binding.transientCallbackCount,
      greaterThan(0),
      reason: 'the gallery flag does not collapse the fade either',
    );
    await tester.pump(const Duration(milliseconds: 20));
    expect(tester.binding.transientCallbackCount, 0);
    await gesture.moveTo(Offset.zero);
    await tester.pump(const Duration(milliseconds: 60));
  });

  testWidgets('system disable-animations collapses the hover fade', (
    tester,
  ) async {
    // Contrast case for the finding above: if the *platform* asks for reduced
    // motion, `AnimationController` runs the fade at 5 % of its duration
    // (animation_controller.dart:648-651, `AnimationBehavior.normal`).
    tester.binding.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(
      tester.binding.platformDispatcher.clearAccessibilityFeaturesTestValue,
    );

    await _pumpContainment(tester);
    await _reveal(tester, find.text('Interactive card'));

    final inkWell = _interactiveCardInkWell;
    final gesture = await _hover(tester, inkWell);
    expect(_states(tester, inkWell), contains(WidgetState.hovered));
    // 5 % of 50 ms is 2.5 ms; two 2 ms pumps move the ticker past it.
    await tester.pump(const Duration(milliseconds: 2));
    expect(tester.binding.transientCallbackCount, greaterThan(0));
    await tester.pump(const Duration(milliseconds: 2));
    expect(
      tester.binding.transientCallbackCount,
      0,
      reason: '5 % of the 50 ms hover fade is 2.5 ms',
    );
    await gesture.moveTo(Offset.zero);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 2));
    await tester.pump(const Duration(milliseconds: 10));
    expect(tester.binding.transientCallbackCount, 0);
  });
}
