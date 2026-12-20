part of '../main.dart';

/// Full turn in radians, used by the static dial preview.
const double _selectionTau = 6.283185307179586;

/// Rust reserves a fixed-width slot per selection entry: the control width plus
/// an 8 dp label gap plus an estimated label advance (`chars * 14 * 0.65`). The
/// following entry starts after that slot, so mirroring the slot keeps label
/// positions and inter-entry gaps identical to the Bevy gallery.
double _selectionSlot(String label, {double control = 48}) =>
    control + 8 + label.length * 14 * 0.65;

/// One control with its label, reserving the same slot as the Rust crate.
///
/// Disabled rows dim the label to the M3 38 % `onSurface` content token, like
/// the crate's disabled text/icon tint (`navigation_bar_defaults_m3.g.dart`).
Widget _selectionLabelled({
  required BuildContext context,
  required Widget control,
  required String label,
  double controlWidth = 48,
  bool gapAfterControl = true,
  bool disabled = false,
}) {
  final Color? labelColor = disabled
      ? Theme.of(context).colorScheme.onSurface.withValues(alpha: 0.38)
      : null;
  return SizedBox(
    width: _selectionSlot(label, control: controlWidth),
    child: Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        control,
        if (gapAfterControl) const SizedBox(width: 8),
        Text(
          label,
          style: labelColor == null ? null : TextStyle(color: labelColor),
        ),
      ],
    ),
  );
}

/// Bevy's 20 px section title sits in a 24 dp line box, Flutter's Inter title
/// in a 30 dp one, so every section body starts 6 dp too low. Lifting the body
/// by that amount puts the content back on the Rust rows.
const double _selectionBodyLift = 6;

/// Outer width of a date picker card, in logical pixels.
///
/// The Rust gallery renders the calendar surface 368 dp wide, which leaves a
/// 342 dp `CalendarDatePicker` and, with Flutter's 8 dp landscape grid padding,
/// seven 46.57 dp columns capped to 42 dp circles by the row height.
const double _selectionDatePickerWidth = 368;

/// Height of one menu row, in logical pixels (`MENU_ITEM_HEIGHT_DP`).
const double _selectionMenuItemHeight = 48;

/// Panel padding of a menu (`Node.padding` in `Md3Menu::spawn`).
const double _selectionMenuPadding = 8;

/// Vertical lift that compensates for Inter's taller 20 sp section title.
///
/// Bevy rounds the title into a 24 dp line box while Flutter's Inter title
/// occupies 29 dp, so the menu bodies start 5 dp too low; the Rust gallery
/// paints them on the lifted row (`_liftedBody` in the other sections).
const double _selectionMenuLift = 5;

/// Caption with the Bevy column gap: an 11 px caption in a 14 dp line box with
/// 10 dp above and below, which is exactly the Rust `row_gap` of the body
/// column. Matching it keeps every subgroup pitch identical to Bevy's 82 px.
class _SelectionCaption extends StatelessWidget {
  const _SelectionCaption(this.text, {this.first = false, this.bottom = 10});

  final String text;
  final bool first;

  /// Gap below the caption text. The Rust body column uses its 10 dp `row_gap`,
  /// but the time picker groups sit in a wrapping row whose `row_gap` is 8 dp,
  /// so that section needs the smaller gap to keep the card pitch at 425 px.
  final double bottom;

  @override
  Widget build(BuildContext context) {
    final caption = Text(
      text,
      style: TextStyle(
        fontSize: 11,
        // Bevy rounds 11 px * 1.2 up to a 14 px line box; the inherited
        // Material line height would inflate it by ~2 px.
        height: 14 / 11,
        color: Theme.of(context).colorScheme.onSurfaceVariant,
      ),
    );
    if (first) {
      // Trim the extra ~6 dp of the taller Flutter title line box from the
      // first caption; the 5 dp below keep the first element on Bevy's row.
      return Transform.translate(
        offset: const Offset(0, -_selectionBodyLift),
        child: Padding(
          padding: const EdgeInsets.only(bottom: 5),
          child: caption,
        ),
      );
    }
    return Padding(
      padding: EdgeInsets.only(top: 10, bottom: bottom),
      child: caption,
    );
  }
}

/// Paints a caption-less section body on the Rust rows.
///
/// A translate does not change the layout height, which is what the Rust body
/// column does with its `row_gap`; the sections without captions are all at
/// their 260 dp minimum height, so nothing below them moves. `extra` covers
/// controls whose Flutter box is taller than the Rust node (the 48 dp switch
/// box centres a 32 dp track).
Widget _liftedBody(Widget child, {double extra = 0}) => Transform.translate(
  offset: Offset(0, -_selectionBodyLift - extra),
  child: child,
);

/// Gives list tiles their own transparent [Material].
///
/// The gallery's `_Section` paints a decorated surface behind every section.
/// Without an intervening Material, `ListTile` reports that its background and
/// ink splashes are hidden by that `DecoratedBox` (list_tile.dart
/// `_debugCheckBackgroundIsHidden`). A transparency Material keeps the ink on
/// the tile's own layer while leaving the section fill untouched.
Widget _tileSurface(Widget child) =>
    Material(type: MaterialType.transparency, child: child);

/// Slider track whose active segment is no thicker than the inactive one.
///
/// Flutter paints the active segment 2 dp taller by default; the Rust slider
/// uses the same 6 dp height for both segments.
class _SelectionSliderTrackShape extends RoundedRectSliderTrackShape {
  const _SelectionSliderTrackShape();

  @override
  void paint(
    PaintingContext context,
    Offset offset, {
    required RenderBox parentBox,
    required SliderThemeData sliderTheme,
    required Animation<double> enableAnimation,
    required TextDirection textDirection,
    required Offset thumbCenter,
    Offset? secondaryOffset,
    bool isDiscrete = false,
    bool isEnabled = false,
    double additionalActiveTrackHeight = 0,
  }) {
    super.paint(
      context,
      offset,
      parentBox: parentBox,
      sliderTheme: sliderTheme,
      enableAnimation: enableAnimation,
      textDirection: textDirection,
      thumbCenter: thumbCenter,
      secondaryOffset: secondaryOffset,
      isDiscrete: isDiscrete,
      isEnabled: isEnabled,
      additionalActiveTrackHeight: 0,
    );
  }
}

/// Range variant of [_SelectionSliderTrackShape].
class _SelectionRangeSliderTrackShape extends RoundedRectRangeSliderTrackShape {
  const _SelectionRangeSliderTrackShape();

  @override
  void paint(
    PaintingContext context,
    Offset offset, {
    required RenderBox parentBox,
    required SliderThemeData sliderTheme,
    required Animation<double> enableAnimation,
    required Offset startThumbCenter,
    required Offset endThumbCenter,
    bool isEnabled = false,
    bool isDiscrete = false,
    required TextDirection textDirection,
    double additionalActiveTrackHeight = 0,
  }) {
    super.paint(
      context,
      offset,
      parentBox: parentBox,
      sliderTheme: sliderTheme,
      enableAnimation: enableAnimation,
      startThumbCenter: startThumbCenter,
      endThumbCenter: endThumbCenter,
      isEnabled: isEnabled,
      isDiscrete: isDiscrete,
      textDirection: textDirection,
      additionalActiveTrackHeight: 0,
    );
  }
}

class _SelectionSection extends StatefulWidget {
  const _SelectionSection();

  @override
  State<_SelectionSection> createState() => _SelectionSectionState();
}

class _SelectionSectionState extends State<_SelectionSection> {
  bool _rememberMe = true;
  bool _notifications = true;
  int _option = 0;

  final List<bool?> _checkboxValues = <bool?>[true, false, null, true, false];
  int _radioOption = 0;

  final List<bool> _switchValues = <bool>[
    true,
    false,
    true,
    false,
    true,
    true,
    false,
  ];
  bool _filterUnselected = false;
  bool _filterSelected = true;

  bool _checkboxTileLeading = true;
  bool _checkboxTileTrailing = false;
  bool? _checkboxTileTristate;
  final bool _checkboxTileDisabled = true;
  bool _switchTileLeading = true;
  bool _switchTileTrailing = false;
  int _radioTileOption = 0;
  bool _removableInputVisible = true;

  double _continuous = 40;
  double _discrete = 40;
  RangeValues _range = const RangeValues(20, 80);
  RangeValues _discreteRange = const RangeValues(20, 80);
  double _centered = 0.35;
  double _iconSlider = 60;
  double _labelSlider = 64;
  double _verticalSlider = 65;
  double _indicatorSlider = 72;

  Set<int> _singleSegment = <int>{0};
  Set<int> _multiSegments = <int>{0, 2};

  @override
  Widget build(BuildContext context) {
    return _SectionFlow(
      children: <Widget>[
        _buildOverview(),
        const SizedBox(height: 16),
        _buildCheckboxes(),
        const SizedBox(height: 16),
        _buildRadios(),
        const SizedBox(height: 16),
        _buildSwitches(),
        const SizedBox(height: 16),
        _buildChips(),
        const SizedBox(height: 16),
        _buildSliders(),
        const SizedBox(height: 16),
        _buildMenus(),
        const SizedBox(height: 16),
        _buildDatePickers(),
        const SizedBox(height: 16),
        _buildTimePickers(),
        const SizedBox(height: 16),
        _buildSegmentedButtons(),
      ],
    );
  }

  /// Shared switch styling.
  ///
  /// Activated switches keep the Rust inset: the crate paints a transparent
  /// 2 dp border around the 48x28 fill inside the 52x32 track, so the border is
  /// painted with the section background instead. Disabled switches fall back
  /// to the M3 disabled tokens (`switch_defaults_m3.g.dart:18-57`), and the
  /// error variants resolve through [WidgetState.error] so a themed switch can
  /// style them.
  Widget _buildSwitch({
    required bool value,
    required ValueChanged<bool>? onChanged,
    bool error = false,
    bool icons = false,
  }) {
    final scheme = Theme.of(context).colorScheme;

    Color? thumbColor(Set<WidgetState> states) {
      final bool selected = states.contains(WidgetState.selected);
      if (states.contains(WidgetState.disabled)) {
        return selected
            ? scheme.surface
            : scheme.onSurface.withValues(alpha: 0.38);
      }
      if (error || states.contains(WidgetState.error)) {
        return scheme.onError;
      }
      // Rust paints `onPrimary` for the on thumb and `outline` for the off
      // thumb (`toggles.rs:1487-1493`).
      return selected ? scheme.onPrimary : scheme.outline;
    }

    Color? trackColor(Set<WidgetState> states) {
      final bool selected = states.contains(WidgetState.selected);
      if (states.contains(WidgetState.disabled)) {
        return selected
            ? scheme.onSurface.withValues(alpha: 0.12)
            : scheme.surfaceContainerHighest.withValues(alpha: 0.12);
      }
      if (error || states.contains(WidgetState.error)) {
        return scheme.error;
      }
      return selected ? scheme.primary : scheme.surfaceContainerHighest;
    }

    Color? outlineColor(Set<WidgetState> states) {
      final bool selected = states.contains(WidgetState.selected);
      if (selected) {
        // The Rust inset paints the on-state border in the section background;
        // M3 itself leaves a disabled selected track border transparent.
        return states.contains(WidgetState.disabled)
            ? Colors.transparent
            : scheme.surfaceContainerLow;
      }
      if (states.contains(WidgetState.disabled)) {
        return scheme.onSurface.withValues(alpha: 0.12);
      }
      if (error || states.contains(WidgetState.error)) {
        return scheme.error;
      }
      return scheme.outline;
    }

    return Switch(
      value: value,
      thumbColor: WidgetStateProperty.resolveWith<Color?>(thumbColor),
      trackColor: WidgetStateProperty.resolveWith<Color?>(trackColor),
      trackOutlineColor: WidgetStateProperty.resolveWith<Color?>(outlineColor),
      // The Rust `with_icons()` previews promise a check/close glyph in the
      // thumb; `Switch.thumbIcon` is the real M3 variant.
      thumbIcon: icons
          ? WidgetStateProperty.resolveWith<Icon?>(
              (Set<WidgetState> states) => Icon(
                states.contains(WidgetState.selected)
                    ? Icons.check
                    : Icons.close,
              ),
            )
          : null,
      onChanged: onChanged,
    );
  }

  Widget _buildOverview() {
    return _Section(
      title: 'Selection',
      children: <Widget>[
        _liftedBody(
          Wrap(
            spacing: 12,
            runSpacing: 4,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: <Widget>[
              _selectionLabelled(
                context: context,
                label: 'Remember me',
                control: Checkbox(
                  value: _rememberMe,
                  onChanged: (value) {
                    setState(() => _rememberMe = value ?? false);
                  },
                ),
              ),
              _selectionLabelled(
                context: context,
                label: 'Notifications',
                controlWidth: 52,
                gapAfterControl: false,
                control: Transform.translate(
                  offset: const Offset(-4, 0),
                  child: _buildSwitch(
                    value: _notifications,
                    icons: true,
                    onChanged: (value) {
                      setState(() => _notifications = value);
                    },
                  ),
                ),
              ),
              RadioGroup<int>(
                groupValue: _option,
                onChanged: (value) {
                  if (value != null) {
                    setState(() => _option = value);
                  }
                },
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: <Widget>[
                    _selectionLabelled(
                      context: context,
                      label: 'Option A',
                      control: const Radio<int>(value: 0),
                    ),
                    _selectionLabelled(
                      context: context,
                      label: 'Option B',
                      control: const Radio<int>(value: 1),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _buildCheckboxes() {
    Widget entry(
      int index,
      String label, {
      bool error = false,
      bool disabled = false,
      bool? fixedValue,
    }) {
      final value = fixedValue ?? _checkboxValues[index];
      return _selectionLabelled(
        context: context,
        label: label,
        disabled: disabled,
        control: Checkbox(
          value: value,
          // The Indeterminate preview keeps `tristate` so the control cycles
          // `null -> false -> true -> null` like the Rust crate
          // (`toggles.rs:337-342`, `toggleable.dart:242-256`).
          tristate: index == 2,
          // M3 resolves the error fill, border and check colour from
          // `Checkbox.isError` / `WidgetState.error`
          // (checkbox.dart:571-580, 639; checkbox_defaults_m3.g.dart:20-54).
          isError: error,
          onChanged: disabled
              ? null
              : (next) {
                  setState(() => _checkboxValues[index] = next);
                },
        ),
      );
    }

    return _Section(
      title: 'Checkboxes',
      children: <Widget>[
        _liftedBody(
          Wrap(
            key: const ValueKey<String>('selection-checkbox-row'),
            spacing: 12,
            runSpacing: 4,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: <Widget>[
              entry(0, 'Checked'),
              entry(1, 'Unchecked'),
              entry(2, 'Indeterminate'),
              entry(3, 'Error', error: true),
              entry(4, 'Error empty', error: true),
              entry(0, 'Disabled checked', disabled: true, fixedValue: true),
              entry(1, 'Disabled unchecked', disabled: true, fixedValue: false),
            ],
          ),
        ),
        _liftedBody(
          Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              const _SelectionCaption('Checkbox list tiles'),
              _tileSurface(
                Column(
                  key: const ValueKey<String>('selection-checkbox-tiles'),
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    CheckboxListTile(
                      value: _checkboxTileLeading,
                      title: const Text('Leading checkbox'),
                      subtitle: const Text('ControlAffinity.leading'),
                      controlAffinity: ListTileControlAffinity.leading,
                      onChanged: (bool? value) {
                        setState(() => _checkboxTileLeading = value ?? false);
                      },
                    ),
                    const SizedBox(height: 10),
                    CheckboxListTile(
                      value: _checkboxTileTrailing,
                      title: const Text('Trailing checkbox'),
                      subtitle: const Text('ControlAffinity.trailing'),
                      controlAffinity: ListTileControlAffinity.trailing,
                      onChanged: (bool? value) {
                        setState(() => _checkboxTileTrailing = value ?? false);
                      },
                    ),
                    const SizedBox(height: 10),
                    CheckboxListTile(
                      value: _checkboxTileTristate,
                      title: const Text('Tristate'),
                      subtitle: const Text('Cycles null, false, true'),
                      tristate: true,
                      onChanged: (bool? value) {
                        setState(() => _checkboxTileTristate = value);
                      },
                    ),
                    const SizedBox(height: 10),
                    CheckboxListTile(
                      value: _checkboxTileDisabled,
                      title: const Text('Disabled checkbox'),
                      subtitle: const Text('Row ignores taps'),
                      onChanged: null,
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _buildRadios() {
    Widget disabledRow() {
      return RadioGroup<int>(
        key: const ValueKey<String>('selection-radio-disabled-group'),
        groupValue: 0,
        onChanged: (_) {},
        child: Wrap(
          key: const ValueKey<String>('selection-radio-disabled'),
          spacing: 12,
          runSpacing: 4,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: <Widget>[
            _selectionLabelled(
              context: context,
              label: 'Disabled selected',
              disabled: true,
              control: const Radio<int>(value: 0, enabled: false),
            ),
            _selectionLabelled(
              context: context,
              label: 'Disabled',
              disabled: true,
              control: const Radio<int>(value: 1, enabled: false),
            ),
          ],
        ),
      );
    }

    return _Section(
      title: 'Radio buttons',
      children: <Widget>[
        const _SelectionCaption('Enabled', first: true),
        RadioGroup<int>(
          key: const ValueKey<String>('selection-radio-enabled-group'),
          groupValue: _radioOption,
          onChanged: (value) {
            if (value != null) {
              setState(() => _radioOption = value);
            }
          },
          child: Wrap(
            key: const ValueKey<String>('selection-radio-enabled'),
            spacing: 12,
            runSpacing: 4,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: <Widget>[
              _selectionLabelled(
                context: context,
                label: 'Option A',
                control: Radio<int>(value: 0),
              ),
              _selectionLabelled(
                context: context,
                label: 'Option B',
                control: Radio<int>(value: 1),
              ),
              _selectionLabelled(
                context: context,
                label: 'Option C',
                control: Radio<int>(value: 2),
              ),
            ],
          ),
        ),
        const _SelectionCaption('Disabled'),
        disabledRow(),
        const _SelectionCaption('Radio list tiles'),
        RadioGroup<int>(
          key: const ValueKey<String>('selection-radio-tile-group'),
          groupValue: _radioTileOption,
          onChanged: (int? value) {
            if (value != null) {
              setState(() => _radioTileOption = value);
            }
          },
          child: _tileSurface(
            Column(
              key: const ValueKey<String>('selection-radio-tiles'),
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: <Widget>[
                const RadioListTile<int>(
                  value: 0,
                  title: Text('Leading radio'),
                  subtitle: Text('ControlAffinity.leading'),
                  controlAffinity: ListTileControlAffinity.leading,
                  selected: true,
                ),
                const SizedBox(height: 10),
                const RadioListTile<int>(
                  value: 1,
                  title: Text('Trailing radio'),
                  subtitle: Text('ControlAffinity.trailing'),
                  controlAffinity: ListTileControlAffinity.trailing,
                ),
                const SizedBox(height: 10),
                const RadioListTile<int>(
                  value: 2,
                  title: Text('Option C'),
                  subtitle: Text('RadioGroup member'),
                ),
                const SizedBox(height: 10),
                const RadioListTile<int>(
                  value: 3,
                  title: Text('Disabled radio'),
                  subtitle: Text('Row ignores taps'),
                  enabled: false,
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }

  Widget _buildSwitches() {
    Widget entry(
      int index,
      String label, {
      bool error = false,
      bool disabled = false,
    }) {
      return _selectionLabelled(
        context: context,
        label: label,
        disabled: disabled,
        controlWidth: 52,
        gapAfterControl: false,
        control: Transform.translate(
          // The Flutter switch paints its 52 dp track centred in a 60 dp box;
          // shifting it left aligns the track with the Rust switch root.
          offset: const Offset(-4, 0),
          child: _buildSwitch(
            value: _switchValues[index],
            error: error,
            icons: index == 2 || index == 3,
            onChanged: disabled
                ? null
                : (next) => setState(() => _switchValues[index] = next),
          ),
        ),
      );
    }

    return _Section(
      title: 'Switches',
      children: <Widget>[
        // The Rust switch node is exactly 32 dp tall; Flutter centres the 32 dp
        // track in a 48 dp box, so the row needs another 8 dp of lift to put
        // the tracks on the Rust row.
        _liftedBody(
          Wrap(
            key: const ValueKey<String>('selection-switch-row'),
            spacing: 12,
            runSpacing: 4,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: <Widget>[
              entry(0, 'Wi-Fi'),
              entry(1, 'Bluetooth'),
              entry(2, 'Icons on'),
              entry(3, 'Icons off'),
              entry(4, 'Error', error: true),
              entry(5, 'Disabled on', disabled: true),
              entry(6, 'Disabled off', disabled: true),
            ],
          ),
          extra: 8,
        ),
        _liftedBody(
          Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              const _SelectionCaption('Switch list tiles'),
              _tileSurface(
                Column(
                  key: const ValueKey<String>('selection-switch-tiles'),
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    SwitchListTile(
                      value: _switchTileLeading,
                      title: const Text('Leading switch'),
                      subtitle: const Text('ControlAffinity.leading'),
                      controlAffinity: ListTileControlAffinity.leading,
                      onChanged: (bool value) {
                        setState(() => _switchTileLeading = value);
                      },
                    ),
                    const SizedBox(height: 10),
                    SwitchListTile(
                      value: _switchTileTrailing,
                      title: const Text('Trailing switch'),
                      subtitle: const Text('ControlAffinity.trailing'),
                      controlAffinity: ListTileControlAffinity.trailing,
                      onChanged: (bool value) {
                        setState(() => _switchTileTrailing = value);
                      },
                    ),
                    const SizedBox(height: 10),
                    const SwitchListTile(
                      value: true,
                      title: Text('Disabled switch on'),
                      subtitle: Text('Row ignores taps'),
                      onChanged: null,
                    ),
                    const SizedBox(height: 10),
                    const SwitchListTile(
                      value: false,
                      title: Text('Disabled switch off'),
                      subtitle: Text('Row ignores taps'),
                      onChanged: null,
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _buildChips() {
    final scheme = Theme.of(context).colorScheme;
    // Rust paints every chip with a 32 dp minimum height, 12 dp horizontal
    // padding, an 8 dp corner radius, a 1 dp outlineVariant border and a 14 sp
    // regular label (`toggles.rs:1917-2035`). `material_ui` 1.12 names the
    // assist/suggestion variants `ActionChip` (`.elevated` for the elevated
    // tier); there is no separate `AssistChip`/`SuggestionChip` anymore.
    const TextStyle labelStyle = TextStyle(
      fontSize: 14,
      fontWeight: FontWeight.w400,
      letterSpacing: 0,
    );
    // The chip adds 8 dp label padding on each side, so 3 dp component padding
    // lands on the Rust 12 dp content inset (12 dp padding, border included)
    // and yields chip widths within 2 dp of the Rust surfaces. The 4 dp
    // vertical padding shrinks `_ChipRenderWidget`'s 32 dp content box to
    // 24 dp without changing the 32 dp chip: the checkmark slot (which uses the
    // content box width) stays within the crate's 16 dp glyph + 6 dp gap
    // tolerance, and the same box is the avatar slot, which now matches the
    // crate's 24 dp avatar instead of shrinking it to 22 dp.
    const EdgeInsets padding = EdgeInsets.symmetric(horizontal: 3, vertical: 4);
    const VisualDensity density = VisualDensity(vertical: -1);

    BorderSide borderFor(bool selected) => BorderSide(
      color: selected ? scheme.secondaryContainer : scheme.outlineVariant,
    );

    // M3 disabled tokens: content 38 % `onSurface`, container and border
    // 12 % `onSurface` (matching the Rust crate's disabled chip tokens).
    final Color disabledContent = scheme.onSurface.withValues(alpha: 0.38);
    final Color disabledContainer = scheme.onSurface.withValues(alpha: 0.12);

    TextStyle chipLabel(Color content) => labelStyle.copyWith(
      color: WidgetStateColor.resolveWith(
        (Set<WidgetState> states) =>
            states.contains(WidgetState.disabled) ? disabledContent : content,
      ),
    );

    Widget actionChip(
      String label, {
      required Color background,
      VoidCallback? onPressed,
      bool elevated = false,
      bool disabled = false,
      Widget? avatar,
    }) {
      final TextStyle style = chipLabel(scheme.onSurface);
      final BorderSide side = disabled
          ? BorderSide(color: disabledContainer)
          : borderFor(false);
      const MaterialTapTargetSize tapTarget = MaterialTapTargetSize.shrinkWrap;
      if (elevated) {
        return ActionChip.elevated(
          label: Text(label),
          avatar: avatar,
          onPressed: onPressed,
          backgroundColor: background,
          disabledColor: background,
          side: side,
          labelStyle: style,
          padding: padding,
          visualDensity: density,
          materialTapTargetSize: tapTarget,
        );
      }
      return ActionChip(
        label: Text(label),
        avatar: avatar,
        onPressed: onPressed,
        backgroundColor: background,
        disabledColor: disabled ? disabledContainer : background,
        side: side,
        labelStyle: style,
        padding: padding,
        visualDensity: density,
        materialTapTargetSize: tapTarget,
      );
    }

    Widget filterChip(
      String label,
      bool selected,
      ValueChanged<bool> onSelected,
    ) {
      final Color content = selected
          ? scheme.onSecondaryContainer
          : scheme.onSurface;
      return FilterChip(
        label: Text(label),
        selected: selected,
        onSelected: onSelected,
        backgroundColor: scheme.surface,
        selectedColor: scheme.secondaryContainer,
        disabledColor: scheme.surface,
        checkmarkColor: content,
        side: borderFor(selected),
        labelStyle: chipLabel(content),
        padding: padding,
        visualDensity: density,
        materialTapTargetSize: MaterialTapTargetSize.shrinkWrap,
      );
    }

    Widget circleAvatar() {
      return CircleAvatar(
        radius: 12,
        backgroundColor: scheme.surfaceContainerHighest,
        child: Icon(Icons.person, size: 16, color: scheme.onSurfaceVariant),
      );
    }

    Widget leadingIcon(IconData icon) =>
        Icon(icon, size: 18, color: scheme.primary);

    Widget inputChip(
      String label, {
      bool avatar = false,
      IconData? icon,
      VoidCallback? onDeleted,
    }) {
      return InputChip(
        label: Text(label),
        avatar: avatar
            ? circleAvatar()
            : (icon == null ? null : leadingIcon(icon)),
        onPressed: () {},
        onDeleted: onDeleted,
        deleteIcon: onDeleted == null
            ? null
            : const Icon(Icons.close, size: 18),
        deleteIconColor: scheme.onSurfaceVariant,
        backgroundColor: scheme.surfaceContainerHigh,
        disabledColor: scheme.surfaceContainerHigh,
        side: borderFor(false),
        labelStyle: chipLabel(scheme.onSurface),
        padding: padding,
        visualDensity: density,
        materialTapTargetSize: MaterialTapTargetSize.shrinkWrap,
      );
    }

    return _Section(
      title: 'Chips',
      children: <Widget>[
        _liftedBody(
          Wrap(
            spacing: 12,
            runSpacing: 8,
            children: <Widget>[
              actionChip(
                'Assist',
                background: scheme.surface,
                onPressed: () {},
                avatar: leadingIcon(Icons.add),
              ),
              filterChip('Filter', _filterUnselected, (bool value) {
                setState(() => _filterUnselected = value);
              }),
              filterChip('Filter selected', _filterSelected, (bool value) {
                setState(() => _filterSelected = value);
              }),
              inputChip('Input', avatar: true),
              inputChip('Input icon', icon: Icons.person),
              if (_removableInputVisible)
                inputChip(
                  'Input removable',
                  avatar: true,
                  onDeleted: () {
                    setState(() => _removableInputVisible = false);
                  },
                ),
              actionChip(
                'Suggestion',
                background: scheme.surface,
                onPressed: () {},
              ),
              actionChip(
                'Elevated',
                background: scheme.surfaceContainerLow,
                elevated: true,
                onPressed: () {},
              ),
              // The Rust crate applies the M3 disabled tokens: content 38 %
              // and container/border 12 % `onSurface`
              // (`toggles.rs:1961`, disabled chip tokens).
              actionChip(
                'Disabled',
                background: scheme.surface,
                disabled: true,
              ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _buildSliders() {
    // The Rust reference uses `SLIDER_DEFAULT_LENGTH_DP` (240 dp) and lets the
    // track span the full node width, so each preview is a fixed 240 dp wide
    // slider instead of a full-section-width one. The 48 dp box is the Rust
    // slider node height; with the caption's 14 + 10 + 10 dp it yields the same
    // 82 px group pitch.
    Widget slider(Widget child) {
      return Align(
        alignment: Alignment.centerLeft,
        child: SizedBox(width: 240, height: 48, child: child),
      );
    }

    SliderThemeData sliderTheme() {
      return SliderTheme.of(context).copyWith(
        // Rust paints both track segments 6 dp high and a 20 dp thumb without
        // a drop shadow.
        trackHeight: 6,
        trackShape: const _SelectionSliderTrackShape(),
        rangeTrackShape: const _SelectionRangeSliderTrackShape(),
        thumbShape: const RoundSliderThumbShape(
          enabledThumbRadius: 10,
          disabledThumbRadius: 10,
          elevation: 0,
        ),
        rangeThumbShape: const RoundRangeSliderThumbShape(
          enabledThumbRadius: 10,
          disabledThumbRadius: 10,
          elevation: 0,
        ),
        tickMarkShape: const RoundSliderTickMarkShape(tickMarkRadius: 2),
        rangeTickMarkShape: const RoundRangeSliderTickMarkShape(
          tickMarkRadius: 2,
        ),
      );
    }

    Widget cappedSlider({
      required double value,
      required double min,
      required double max,
      int? divisions,
      String? label,
      ShowValueIndicator? showValueIndicator,
      bool enabled = true,
      ValueChanged<double>? onChanged,
    }) {
      return slider(
        SliderTheme(
          data: sliderTheme(),
          child: Slider(
            value: value,
            min: min,
            max: max,
            divisions: divisions,
            label: label,
            showValueIndicator: showValueIndicator,
            padding: EdgeInsets.zero,
            // Drag start/end are real callbacks now: the end handler commits
            // the final (already discretised) value, mirroring the Rust
            // `Md3SliderChanged { committed: true }` event.
            onChangeStart: enabled ? (double value) {} : null,
            onChangeEnd: enabled
                ? (double value) => onChanged?.call(value)
                : null,
            onChanged: enabled ? onChanged : null,
          ),
        ),
      );
    }

    return _Section(
      title: 'Sliders',
      children: <Widget>[
        const _SelectionCaption('Continuous', first: true),
        cappedSlider(
          value: _continuous,
          min: 0,
          max: 100,
          onChanged: (value) => setState(() => _continuous = value),
        ),
        const _SelectionCaption('Discrete'),
        cappedSlider(
          value: _discrete,
          min: 0,
          max: 100,
          divisions: 5,
          label: _discrete.round().toString(),
          onChanged: (value) => setState(() => _discrete = value),
        ),
        const _SelectionCaption('Range'),
        Align(
          alignment: Alignment.centerLeft,
          child: SizedBox(
            width: 240,
            height: 48,
            child: SliderTheme(
              data: sliderTheme(),
              child: RangeSlider(
                values: _range,
                min: 0,
                max: 100,
                padding: EdgeInsets.zero,
                labels: RangeLabels(
                  _range.start.round().toString(),
                  _range.end.round().toString(),
                ),
                onChangeStart: (RangeValues values) {},
                onChangeEnd: (RangeValues values) =>
                    setState(() => _range = values),
                onChanged: (values) => setState(() => _range = values),
              ),
            ),
          ),
        ),
        const _SelectionCaption('Range discrete'),
        Align(
          alignment: Alignment.centerLeft,
          child: SizedBox(
            width: 240,
            height: 48,
            child: SliderTheme(
              data: sliderTheme(),
              child: RangeSlider(
                values: _discreteRange,
                min: 0,
                max: 100,
                divisions: 5,
                padding: EdgeInsets.zero,
                labels: RangeLabels(
                  _discreteRange.start.round().toString(),
                  _discreteRange.end.round().toString(),
                ),
                onChangeStart: (RangeValues values) {},
                onChangeEnd: (RangeValues values) =>
                    setState(() => _discreteRange = values),
                onChanged: (values) => setState(() => _discreteRange = values),
              ),
            ),
          ),
        ),
        const _SelectionCaption('Centered'),
        cappedSlider(
          value: _centered,
          min: -1,
          max: 1,
          onChanged: (value) => setState(() => _centered = value),
        ),
        const _SelectionCaption('With icon'),
        // `inset_icon()` only stores a flag in Rust and draws no icon, so the
        // Flutter preview omits the volume icon as well.
        cappedSlider(
          value: _iconSlider,
          min: 0,
          max: 100,
          onChanged: (value) => setState(() => _iconSlider = value),
        ),
        const _SelectionCaption('Value indicator (discrete)'),
        cappedSlider(
          value: _labelSlider,
          min: 0,
          max: 100,
          divisions: 10,
          label: _labelSlider.round().toString(),
          onChanged: (value) => setState(() => _labelSlider = value),
        ),
        const _SelectionCaption('Disabled'),
        cappedSlider(value: 30, min: 0, max: 100, enabled: false),
        const _SelectionCaption('Vertical'),
        Align(
          alignment: Alignment.centerLeft,
          child: SizedBox(
            width: 48,
            height: 240,
            child: RotatedBox(
              quarterTurns: 3,
              child: SizedBox(
                width: 240,
                height: 48,
                child: SliderTheme(
                  data: sliderTheme(),
                  child: Slider(
                    value: _verticalSlider,
                    min: 0,
                    max: 100,
                    padding: EdgeInsets.zero,
                    onChangeStart: (double value) {},
                    onChangeEnd: (double value) =>
                        setState(() => _verticalSlider = value),
                    onChanged: (value) =>
                        setState(() => _verticalSlider = value),
                  ),
                ),
              ),
            ),
          ),
        ),
        const _SelectionCaption('Value indicator (continuous)'),
        cappedSlider(
          value: _indicatorSlider,
          min: 0,
          max: 100,
          label: _indicatorSlider.round().toString(),
          showValueIndicator: ShowValueIndicator.onDrag,
          onChanged: (value) => setState(() => _indicatorSlider = value),
        ),
      ],
    );
  }

  Widget _buildMenus() {
    final scheme = Theme.of(context).colorScheme;

    Widget groupCaption(String text, {Color? color}) => Text(
      text,
      style: TextStyle(
        fontSize: 11,
        height: 14 / 11,
        color: color ?? scheme.onSurfaceVariant,
      ),
    );

    Widget dropdown({
      required String id,
      required String caption,
      required String initialSelection,
      required List<DropdownMenuEntry<String>> entries,
      bool enabled = true,
      Widget? leadingIcon,
      String? helperText,
      String? errorText,
    }) {
      const BorderRadius radius = BorderRadius.all(Radius.circular(4));
      OutlineInputBorder border(Color color) => OutlineInputBorder(
        borderRadius: radius,
        borderSide: BorderSide(color: color),
      );
      return Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          groupCaption(caption),
          const SizedBox(height: 10),
          DropdownMenu<String>(
            key: ValueKey<String>('selection-dropdown-$id'),
            width: 280,
            enabled: enabled,
            leadingIcon: leadingIcon,
            initialSelection: initialSelection,
            helperText: helperText,
            errorText: errorText,
            // The trigger is a real text field in Flutter; keep it read-only
            // via the select-only mode so a tap opens the menu without
            // summoning the on-screen keyboard in the reference capture.
            requestFocusOnTap: false,
            textStyle: const TextStyle(fontSize: 16),
            inputDecorationTheme: InputDecorationThemeData(
              filled: true,
              fillColor: scheme.surfaceContainerHighest,
              helperStyle: const TextStyle(fontSize: 11, height: 14 / 11),
              errorStyle: const TextStyle(fontSize: 11, height: 14 / 11),
              contentPadding: const EdgeInsets.symmetric(
                horizontal: 16,
                vertical: 16,
              ),
              border: border(scheme.outline),
              enabledBorder: border(scheme.outline),
              disabledBorder: border(scheme.onSurface.withValues(alpha: 0.12)),
              focusedBorder: border(scheme.primary),
              errorBorder: border(scheme.error),
              focusedErrorBorder: border(scheme.error),
              supportingTextPadding: const EdgeInsets.only(top: 10),
            ),
            dropdownMenuEntries: entries,
          ),
        ],
      );
    }

    return _Section(
      title: 'Menus',
      children: <Widget>[
        // Rust spawns the dropdown variants and the three menu columns inside
        // `spawn_row`; every column carries `width: 100%`, so the wrapping row
        // stacks them vertically. Each panel is rendered in the flow (never in
        // an overlay) so it stays visible while the gallery scrolls, exactly
        // like the Bevy nodes.
        //
        // Bevy rounds the 20 sp title into a 24 dp line box, Flutter's Inter
        // title occupies 29 dp, so the body starts 5 dp too low; the translate
        // lifts the complete body (dropdowns and panels) back onto the Rust
        // rows without changing the section height.
        Transform.translate(
          offset: const Offset(0, -_selectionMenuLift),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              groupCaption('Dropdown menus'),
              const SizedBox(height: 10),
              Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 8,
                children: <Widget>[
                  dropdown(
                    id: 'enabled',
                    caption: 'Enabled',
                    initialSelection: 'Alpha',
                    entries: const <DropdownMenuEntry<String>>[
                      DropdownMenuEntry<String>(value: 'Alpha', label: 'Alpha'),
                      DropdownMenuEntry<String>(value: 'Beta', label: 'Beta'),
                      DropdownMenuEntry<String>(value: 'Gamma', label: 'Gamma'),
                    ],
                  ),
                  dropdown(
                    id: 'leading',
                    caption: 'Leading icon',
                    initialSelection: 'Account',
                    leadingIcon: Icon(
                      Icons.person,
                      size: 24,
                      color: scheme.onSurfaceVariant,
                    ),
                    entries: <DropdownMenuEntry<String>>[
                      DropdownMenuEntry<String>(
                        value: 'Account',
                        label: 'Account',
                        leadingIcon: Icon(
                          Icons.person,
                          size: 24,
                          color: scheme.onSurfaceVariant,
                        ),
                      ),
                      DropdownMenuEntry<String>(
                        value: 'Preferences',
                        label: 'Preferences',
                        leadingIcon: Icon(
                          Icons.settings,
                          size: 24,
                          color: scheme.onSurfaceVariant,
                        ),
                      ),
                      DropdownMenuEntry<String>(
                        value: 'Sign out',
                        label: 'Sign out',
                        leadingIcon: Icon(
                          Icons.logout,
                          size: 24,
                          color: scheme.onSurfaceVariant,
                        ),
                      ),
                    ],
                  ),
                  dropdown(
                    id: 'helper',
                    caption: 'Helper',
                    initialSelection: 'Choice A',
                    helperText: 'Helper text',
                    entries: const <DropdownMenuEntry<String>>[
                      DropdownMenuEntry<String>(
                        value: 'Choice A',
                        label: 'Choice A',
                      ),
                      DropdownMenuEntry<String>(
                        value: 'Choice B',
                        label: 'Choice B',
                      ),
                    ],
                  ),
                  dropdown(
                    id: 'error',
                    caption: 'Error',
                    initialSelection: 'Invalid A',
                    errorText: 'Error text',
                    entries: const <DropdownMenuEntry<String>>[
                      DropdownMenuEntry<String>(
                        value: 'Invalid A',
                        label: 'Invalid A',
                      ),
                      DropdownMenuEntry<String>(
                        value: 'Invalid B',
                        label: 'Invalid B',
                      ),
                    ],
                  ),
                  dropdown(
                    id: 'disabled',
                    caption: 'Disabled',
                    initialSelection: 'Unavailable',
                    enabled: false,
                    entries: const <DropdownMenuEntry<String>>[
                      DropdownMenuEntry<String>(
                        value: 'Unavailable',
                        label: 'Unavailable',
                      ),
                      DropdownMenuEntry<String>(
                        value: 'Blocked',
                        label: 'Blocked',
                      ),
                    ],
                  ),
                ],
              ),
              const SizedBox(height: 10),
              _SelectionMenu(
                name: 'Dropdown menu',
                background: scheme.surfaceContainer,
                borderColor: scheme.outlineVariant,
                radius: 4,
                entries: const <_SelectionMenuEntry>[
                  _SelectionMenuEntry('New window', selected: true),
                  _SelectionMenuEntry('Open'),
                  _SelectionMenuEntry('Save', dividerAfter: true),
                  _SelectionMenuEntry('Delete', enabled: false),
                ],
              ),
              // The Rust wrapping row separates the columns by its 8 dp row gap.
              const SizedBox(height: 8),
              _SelectionMenu(
                name: 'Vibrant menu',
                background: scheme.secondaryContainer,
                borderColor: scheme.outline,
                radius: 4,
                entries: const <_SelectionMenuEntry>[
                  _SelectionMenuEntry('Cut'),
                  _SelectionMenuEntry('Copy'),
                  _SelectionMenuEntry('Paste'),
                ],
              ),
              const SizedBox(height: 8),
              _SelectionMenu(
                name: 'Expressive menu',
                background: scheme.surfaceContainer,
                borderColor: scheme.outlineVariant,
                radius: 12,
                entryGap: 8,
                entries: const <_SelectionMenuEntry>[
                  _SelectionMenuEntry('Home'),
                  _SelectionMenuEntry('Profile'),
                  _SelectionMenuEntry('Settings'),
                ],
              ),
              const SizedBox(height: 1),
            ],
          ),
        ),
      ],
    );
  }

  Widget _buildDatePickers() {
    return _Section(
      title: 'Date pickers',
      children: <Widget>[
        const _SelectionCaption('Docked', first: true),
        _SelectionDatePickerCard(
          key: const ValueKey<String>('selection-date-docked'),
          modal: false,
          initialDate: DateTime(2026, 6, 15),
        ),
        const _SelectionCaption('Modal'),
        _SelectionDatePickerCard(
          key: const ValueKey<String>('selection-date-modal'),
          modal: true,
          initialDate: DateTime(2026, 6, 15),
        ),
        const _SelectionCaption('Range'),
        _SelectionDateRangeCard(
          key: const ValueKey<String>('selection-date-range'),
          initialRange: DateTimeRange(
            start: DateTime(2026, 6, 10),
            end: DateTime(2026, 6, 18),
          ),
        ),
      ],
    );
  }

  Widget _buildTimePickers() {
    return _Section(
      title: 'Time pickers',
      children: <Widget>[
        const _SelectionCaption('Dial', first: true),
        _SelectionTimePickerCard(
          key: const ValueKey<String>('selection-time-dial'),
          initialHour: 10,
          initialMinute: 30,
          use24h: false,
          mode: TimePickerEntryMode.dialOnly,
          dial: true,
        ),
        const _SelectionCaption('24-hour dial', bottom: 8),
        _SelectionTimePickerCard(
          key: const ValueKey<String>('selection-time-dial-24h'),
          initialHour: 14,
          initialMinute: 45,
          use24h: true,
          mode: TimePickerEntryMode.dialOnly,
          dial: true,
        ),
        const _SelectionCaption('Input', bottom: 8),
        _SelectionTimePickerCard(
          key: const ValueKey<String>('selection-time-input'),
          initialHour: 9,
          initialMinute: 15,
          use24h: false,
          mode: TimePickerEntryMode.inputOnly,
        ),
        const _SelectionCaption('Disabled', bottom: 8),
        _SelectionTimePickerCard(
          key: const ValueKey<String>('selection-time-disabled'),
          initialHour: 7,
          initialMinute: 0,
          use24h: true,
          mode: TimePickerEntryMode.inputOnly,
          enabled: false,
        ),
      ],
    );
  }

  Widget _buildSegmentedButtons() {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    Widget segmented({
      required List<_SelectionSegment> segments,
      required Set<int> selected,
      required bool multi,
      required ValueChanged<Set<int>> onSelectionChanged,
    }) {
      return Align(
        alignment: Alignment.centerLeft,
        // The unfiltered gallery grid is narrower than a segment row; scaling
        // down keeps every label intact instead of ellipsising or overflowing.
        child: FittedBox(
          fit: BoxFit.scaleDown,
          alignment: Alignment.centerLeft,
          child: SegmentedButton<int>(
            segments: <ButtonSegment<int>>[
              for (var index = 0; index < segments.length; index++)
                ButtonSegment<int>(
                  value: index,
                  label: _segmentLabel(
                    segments[index],
                    selected.contains(index),
                  ),
                ),
            ],
            selected: selected,
            multiSelectionEnabled: multi,
            // Rust's multi-select group may end up empty; the single-select
            // group keeps exactly one segment.
            emptySelectionAllowed: multi,
            // The checkmark is part of the label row so it reserves its 18 dp
            // slot like Rust's `Visibility::Hidden` node; the built-in selected
            // icon would replace the leading icon of a segment instead.
            showSelectedIcon: false,
            style: ButtonStyle(
              // Rust draws one connected bar with a 1 dp outline around the
              // group and dividers between the 40 dp surfaces. Flutter resolves
              // the same token through `side`; disabled groups dim it to 12 %
              // `onSurface` (M3 disabled token).
              side: WidgetStateProperty.resolveWith<BorderSide>(
                (Set<WidgetState> states) =>
                    states.contains(WidgetState.disabled)
                    ? BorderSide(
                        color: scheme.onSurface.withValues(alpha: 0.12),
                      )
                    : BorderSide(color: scheme.outline),
              ),
              padding: const WidgetStatePropertyAll<EdgeInsetsGeometry>(
                EdgeInsets.symmetric(horizontal: 12, vertical: 4),
              ),
              shape: const WidgetStatePropertyAll<OutlinedBorder>(
                RoundedRectangleBorder(
                  borderRadius: BorderRadius.all(Radius.circular(20)),
                ),
              ),
            ),
            onSelectionChanged: onSelectionChanged,
          ),
        ),
      );
    }

    return _Section(
      title: 'Segmented buttons',
      children: <Widget>[
        const _SelectionCaption('Single select', first: true),
        segmented(
          segments: const <_SelectionSegment>[
            _SelectionSegment('Favourite', icon: Icons.favorite_border),
            _SelectionSegment('Share', icon: Icons.share),
            _SelectionSegment('More'),
          ],
          selected: _singleSegment,
          multi: false,
          onSelectionChanged: (Set<int> next) {
            setState(() => _singleSegment = next);
          },
        ),
        const _SelectionCaption('Multi select'),
        segmented(
          segments: const <_SelectionSegment>[
            _SelectionSegment('Bold'),
            _SelectionSegment('Italic'),
            _SelectionSegment('Underline'),
          ],
          selected: _multiSegments,
          multi: true,
          onSelectionChanged: (Set<int> next) {
            setState(() => _multiSegments = next);
          },
        ),
      ],
    );
  }

  /// One segment label in Rust's icon/label/check order.
  ///
  /// The checkmark lives inside the label (not in `selectedIcon`) so every
  /// segment keeps its 18 dp trailing slot even while unselected, exactly like
  /// the hidden check node in `groups.rs:846-876`.
  Widget _segmentLabel(_SelectionSegment segment, bool isSelected) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        if (segment.icon != null) ...<Widget>[
          Icon(segment.icon, size: 18),
          const SizedBox(width: 8),
        ],
        Text(
          segment.label,
          // The colour is inherited from the button's foreground resolver so
          // it follows selected/hover/pressed/disabled states.
          style: const TextStyle(fontSize: 14, fontWeight: FontWeight.w500),
        ),
        const SizedBox(width: 8),
        Visibility(
          visible: isSelected,
          maintainSize: true,
          maintainAnimation: true,
          maintainState: true,
          child: const Icon(Icons.check, size: 18),
        ),
      ],
    );
  }
}

/// One label/icon pair of a segmented button.
class _SelectionSegment {
  const _SelectionSegment(this.label, {this.icon});

  final String label;
  final IconData? icon;
}

/// Sunday-first weekday labels used by the Rust calendar grid.
const List<String> _selectionWeekdays = <String>[
  'Su',
  'Mo',
  'Tu',
  'We',
  'Th',
  'Fr',
  'Sa',
];

/// Formats the calendar headline exactly like the Rust `yyyy-mm` header.
class _SelectionCalendarDelegate extends GregorianCalendarDelegate {
  const _SelectionCalendarDelegate();

  @override
  String formatMonthYear(DateTime date, MaterialLocalizations localizations) {
    return '${date.year.toString().padLeft(4, '0')}-'
        '${date.month.toString().padLeft(2, '0')}';
  }
}

/// Docked/modal date picker card hosting a real [CalendarDatePicker].
///
/// The card frame keeps the Rust 368 dp surface, but the calendar itself is the
/// Material widget: the day grid, month arrows and year toggle are interactive,
/// and the footer drives the same pending/committed state machine as
/// `Md3DatePickerState` (`OK` commits, `Cancel` restores).
class _SelectionDatePickerCard extends StatefulWidget {
  const _SelectionDatePickerCard({
    super.key,
    required this.modal,
    required this.initialDate,
  });

  final bool modal;
  final DateTime initialDate;

  @override
  State<_SelectionDatePickerCard> createState() =>
      _SelectionDatePickerCardState();
}

class _SelectionDatePickerCardState extends State<_SelectionDatePickerCard> {
  // Keep the month navigation deterministic and away from the June grid so the
  // "today" ring never appears in the preview.
  static final DateTime _firstDate = DateTime(2025, 1, 1);
  static final DateTime _lastDate = DateTime(2027, 12, 31);
  static final DateTime _currentDate = DateTime(2026, 1, 1);

  late DateTime _selected = widget.initialDate;
  late DateTime _committed = widget.initialDate;
  int _epoch = 0;

  void _cancel() {
    setState(() {
      _selected = _committed;
      // CalendarDatePicker only reads `initialDate` in initState.
      _epoch++;
    });
  }

  void _confirm() {
    setState(() => _committed = _selected);
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final radius = widget.modal ? 28.0 : 12.0;

    return Align(
      alignment: Alignment.centerLeft,
      child: Material(
        color: scheme.surfaceContainerHigh,
        surfaceTintColor: Colors.transparent,
        // M3: the inline docked picker is a level-0 surface; the modal picker
        // keeps the gallery's level-3 elevation.
        elevation: widget.modal ? 3 : 0,
        borderRadius: BorderRadius.circular(radius),
        clipBehavior: Clip.antiAlias,
        child: Container(
          width: _selectionDatePickerWidth,
          padding: const EdgeInsets.all(12),
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(radius),
            border: Border.all(color: scheme.outlineVariant),
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              DatePickerTheme(
                data: DatePickerThemeData(
                  // Rust paints 14 sp day and 12 sp weekday labels; the M3
                  // defaults are 16 sp bodyLarge.
                  dayStyle: const TextStyle(fontSize: 14),
                  weekdayStyle: TextStyle(
                    fontSize: 12,
                    color: scheme.onSurfaceVariant,
                  ),
                  toggleButtonTextStyle: TextStyle(
                    fontSize: 16,
                    height: 24 / 16,
                    fontWeight: FontWeight.w500,
                    color: scheme.onSurface,
                  ),
                ),
                child: CalendarDatePicker(
                  key: ValueKey<int>(_epoch),
                  initialDate: _selected,
                  firstDate: _firstDate,
                  lastDate: _lastDate,
                  currentDate: _currentDate,
                  calendarDelegate: const _SelectionCalendarDelegate(),
                  onDateChanged: (DateTime date) {
                    setState(() => _selected = date);
                  },
                  weekdayBuilder:
                      (
                        BuildContext context,
                        CalendarDatePickerWeekdayDetails details,
                      ) => Center(
                        child: Text(
                          _selectionWeekdays[details.weekday % 7],
                          style: TextStyle(
                            fontSize: 12,
                            color: scheme.onSurfaceVariant,
                          ),
                        ),
                      ),
                ),
              ),
              const SizedBox(height: 12),
              Row(
                mainAxisAlignment: MainAxisAlignment.end,
                children: <Widget>[
                  _action('Cancel', _cancel),
                  const SizedBox(width: 8),
                  _action('OK', _confirm),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _action(String label, VoidCallback onPressed) {
    return TextButton(
      onPressed: onPressed,
      style: TextButton.styleFrom(
        minimumSize: const Size(64, 40),
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
        padding: const EdgeInsets.symmetric(horizontal: 12),
        shape: const RoundedRectangleBorder(
          borderRadius: BorderRadius.all(Radius.circular(20)),
        ),
      ),
      child: Text(label),
    );
  }
}

/// Inline interactive range calendar in Rust geometry.
///
/// Flutter keeps its range calendar private (`_CalendarDateRangePicker`) and
/// its only public entry point is a full-screen dialog, so this card keeps the
/// real [CalendarDatePicker] (month paging, day InkResponses, focus and
/// semantics) and adds the Rust range state machine through the public
/// `dayBuilder`: the first tap sets the start, the second the end, a pick
/// before the start swaps both, and a third tap begins a new range. Only the
/// two endpoints are filled, exactly like `Md3DatePickerState::select`.
class _SelectionDateRangeCard extends StatefulWidget {
  const _SelectionDateRangeCard({super.key, required this.initialRange});

  final DateTimeRange initialRange;

  @override
  State<_SelectionDateRangeCard> createState() =>
      _SelectionDateRangeCardState();
}

class _SelectionDateRangeCardState extends State<_SelectionDateRangeCard> {
  // Keep the month navigation deterministic and away from the June grid so the
  // "today" ring never appears in the preview.
  static final DateTime _firstDate = DateTime(2025, 1, 1);
  static final DateTime _lastDate = DateTime(2027, 12, 31);
  static final DateTime _currentDate = DateTime(2026, 1, 1);

  late DateTime _start;
  DateTime? _end;
  late DateTime _committedStart;
  DateTime? _committedEnd;
  int _epoch = 0;

  @override
  void initState() {
    super.initState();
    _start = widget.initialRange.start;
    _end = widget.initialRange.end;
    _committedStart = _start;
    _committedEnd = _end;
  }

  static bool _sameDay(DateTime a, DateTime b) =>
      a.year == b.year && a.month == b.month && a.day == b.day;

  void _select(DateTime date) {
    setState(() {
      if (_end == null) {
        if (date.isBefore(_start)) {
          _end = _start;
          _start = date;
        } else {
          _end = date;
        }
      } else {
        _start = date;
        _end = null;
      }
    });
  }

  void _cancel() {
    setState(() {
      _start = _committedStart;
      _end = _committedEnd;
      // CalendarDatePicker only reads `initialDate` in initState.
      _epoch++;
    });
  }

  void _confirm() {
    setState(() {
      _committedStart = _start;
      _committedEnd = _end;
    });
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;

    return Align(
      alignment: Alignment.centerLeft,
      child: Material(
        color: scheme.surfaceContainerHigh,
        surfaceTintColor: Colors.transparent,
        elevation: 3,
        borderRadius: BorderRadius.circular(28),
        clipBehavior: Clip.antiAlias,
        child: Container(
          width: _selectionDatePickerWidth,
          padding: const EdgeInsets.all(12),
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(28),
            border: Border.all(color: scheme.outlineVariant),
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              DatePickerTheme(
                data: DatePickerThemeData(
                  dayStyle: const TextStyle(fontSize: 14),
                  weekdayStyle: TextStyle(
                    fontSize: 12,
                    color: scheme.onSurfaceVariant,
                  ),
                  toggleButtonTextStyle: TextStyle(
                    fontSize: 16,
                    height: 24 / 16,
                    fontWeight: FontWeight.w500,
                    color: scheme.onSurface,
                  ),
                ),
                child: CalendarDatePicker(
                  key: ValueKey<int>(_epoch),
                  initialDate: _start,
                  firstDate: _firstDate,
                  lastDate: _lastDate,
                  currentDate: _currentDate,
                  calendarDelegate: const _SelectionCalendarDelegate(),
                  onDateChanged: _select,
                  weekdayBuilder:
                      (
                        BuildContext context,
                        CalendarDatePickerWeekdayDetails details,
                      ) => Center(
                        child: Text(
                          _selectionWeekdays[details.weekday % 7],
                          style: TextStyle(
                            fontSize: 12,
                            color: scheme.onSurfaceVariant,
                          ),
                        ),
                      ),
                  dayBuilder:
                      (
                        BuildContext context,
                        CalendarDatePickerDayDetails details,
                      ) {
                        final bool isStart = _sameDay(details.day, _start);
                        final bool isEnd =
                            _end != null && _sameDay(details.day, _end!);
                        final bool selected = isStart || isEnd;
                        return Container(
                          alignment: Alignment.center,
                          decoration: selected
                              ? BoxDecoration(
                                  color: scheme.primary,
                                  shape: BoxShape.circle,
                                )
                              : null,
                          child: Text(
                            '${details.day.day}',
                            style: TextStyle(
                              fontSize: 14,
                              color: selected
                                  ? scheme.onPrimary
                                  : scheme.onSurface,
                            ),
                          ),
                        );
                      },
                ),
              ),
              const SizedBox(height: 12),
              Row(
                mainAxisAlignment: MainAxisAlignment.end,
                children: <Widget>[
                  _action('Cancel', _cancel, scheme),
                  const SizedBox(width: 8),
                  _action('OK', _confirm, scheme),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _action(String label, VoidCallback onPressed, ColorScheme scheme) {
    return TextButton(
      onPressed: onPressed,
      style: TextButton.styleFrom(
        foregroundColor: scheme.primary,
        minimumSize: const Size(64, 40),
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
        padding: const EdgeInsets.symmetric(horizontal: 12),
        shape: const RoundedRectangleBorder(
          borderRadius: BorderRadius.all(Radius.circular(20)),
        ),
      ),
      child: Text(label),
    );
  }
}

/// Time picker card hosting a real [showTimePicker] dialog.
///
/// Flutter keeps the inline dial/input state private (`_TimePicker`), so the
/// reference card stays as the visual preview and every tap opens the public
/// `TimePickerDialog` (dial-only or input-only) for the same time. The preview
/// mirrors the edit immediately and the footer applies the Rust confirm/cancel
/// semantics: `OK` commits the pending time, `Cancel` restores the last
/// committed one.
class _SelectionTimePickerCard extends StatefulWidget {
  const _SelectionTimePickerCard({
    super.key,
    required this.initialHour,
    required this.initialMinute,
    required this.use24h,
    required this.mode,
    this.dial = false,
    this.enabled = true,
  });

  final int initialHour;
  final int initialMinute;
  final bool use24h;
  final TimePickerEntryMode mode;
  final bool dial;
  final bool enabled;

  @override
  State<_SelectionTimePickerCard> createState() =>
      _SelectionTimePickerCardState();
}

class _SelectionTimePickerCardState extends State<_SelectionTimePickerCard> {
  // `late` fields initialise lazily, so `_committed = _time` would capture the
  // *previewed* value at first read; seed both from the widget instead.
  late TimeOfDay _time;
  late TimeOfDay _committed;

  @override
  void initState() {
    super.initState();
    _time = TimeOfDay(hour: widget.initialHour, minute: widget.initialMinute);
    _committed = _time;
  }

  Future<void> _openPicker() async {
    if (!widget.enabled) {
      return;
    }
    final TimeOfDay? picked = await showTimePicker(
      context: context,
      initialTime: _time,
      initialEntryMode: widget.mode,
      builder: (BuildContext context, Widget? child) {
        return MediaQuery(
          data: MediaQuery.of(context)
              .copyWith(alwaysUse24HourFormat: widget.use24h),
          child: child ?? const SizedBox.shrink(),
        );
      },
    );
    if (!mounted || picked == null) {
      return;
    }
    setState(() => _time = picked);
  }

  void _cancel() {
    setState(() => _time = _committed);
  }

  void _confirm() {
    setState(() => _committed = _time);
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final int selectedHour = widget.use24h
        ? _time.hour
        : (_time.hour % 12 == 0 ? 12 : _time.hour % 12);
    final Widget preview = widget.dial
        ? _SelectionTimeDialPreview(
            hour: _time.hour,
            minute: _time.minute,
            use24h: widget.use24h,
            selectedHour: selectedHour,
          )
        // Rust's input body carries a 12 dp top margin inside the centred
        // card content, which moves the fields 6 px further down than the
        // dial previews.
        : Padding(
            padding: const EdgeInsets.only(top: 12),
            child: _SelectionTimeInput(
              hour: _time.hour,
              minute: _time.minute,
              use24h: widget.use24h,
              enabled: widget.enabled,
            ),
          );

    // The Rust time picker is a 328 dp dialog with a 360 dp minimum height and
    // vertically centred content. A disabled picker dims its digits, field
    // boxes and actions to the M3 38 % `onSurface` content token.
    final ButtonStyle actionStyle = TextButton.styleFrom(
      foregroundColor: scheme.primary,
      disabledForegroundColor: scheme.onSurface.withValues(alpha: 0.38),
      minimumSize: const Size(64, 40),
      tapTargetSize: MaterialTapTargetSize.shrinkWrap,
      padding: const EdgeInsets.symmetric(horizontal: 12),
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.all(Radius.circular(20)),
      ),
    );
    return Align(
      alignment: Alignment.centerLeft,
      child: Material(
        color: scheme.surfaceContainerHigh,
        surfaceTintColor: Colors.transparent,
        // M3 level 3, matching the Rust picker's `ThemeElevation::Level3`.
        elevation: 3,
        borderRadius: BorderRadius.circular(28),
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: widget.enabled ? _openPicker : null,
          borderRadius: BorderRadius.circular(28),
          child: Container(
            width: 328,
            constraints: const BoxConstraints(minHeight: 360),
            padding: const EdgeInsets.all(16),
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(28),
              border: Border.all(color: scheme.outlineVariant),
            ),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              mainAxisAlignment: MainAxisAlignment.center,
              children: <Widget>[
                preview,
                const SizedBox(height: 12),
                Row(
                  mainAxisAlignment: MainAxisAlignment.end,
                  children: <Widget>[
                    TextButton(
                      onPressed: widget.enabled ? _cancel : null,
                      style: actionStyle,
                      child: const Text('Cancel'),
                    ),
                    const SizedBox(width: 8),
                    TextButton(
                      onPressed: widget.enabled ? _confirm : null,
                      style: actionStyle,
                      child: const Text('OK'),
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// Dial preview with the large time headline and period badge of the Rust
/// dial picker.
class _SelectionTimeDialPreview extends StatelessWidget {
  const _SelectionTimeDialPreview({
    required this.hour,
    required this.minute,
    required this.use24h,
    required this.selectedHour,
  });

  final int hour;
  final int minute;
  final bool use24h;
  final int selectedHour;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final displayHour = use24h ? hour : (hour % 12 == 0 ? 12 : hour % 12);
    final time =
        '${displayHour.toString().padLeft(2, '0')} : '
        '${minute.toString().padLeft(2, '0')}';

    return Column(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        Row(
          mainAxisAlignment: MainAxisAlignment.center,
          children: <Widget>[
            Text(
              time,
              style: TextStyle(
                fontSize: 32,
                // Bevy rounds 32 px * 1.2 up to a 39 px line box; a 40 dp box
                // made the dial cards 1 px taller than the Rust reference.
                height: 39 / 32,
                color: scheme.onSurface,
              ),
            ),
            if (!use24h) ...<Widget>[
              const SizedBox(width: 8),
              Container(
                padding: const EdgeInsets.symmetric(
                  horizontal: 10,
                  vertical: 6,
                ),
                decoration: BoxDecoration(
                  color: scheme.primary,
                  borderRadius: BorderRadius.circular(8),
                ),
                child: Text(
                  hour >= 12 ? 'PM' : 'AM',
                  style: TextStyle(
                    fontSize: 14,
                    height: 20 / 14,
                    color: scheme.onPrimary,
                  ),
                ),
              ),
            ],
          ],
        ),
        const SizedBox(height: 12),
        _SelectionTimeDial(selectedHour: selectedHour, use24h: use24h),
      ],
    );
  }
}

/// Static dial preview with the same ring geometry as `spawn_time_dial`.
class _SelectionTimeDial extends StatelessWidget {
  const _SelectionTimeDial({required this.selectedHour, required this.use24h});

  final int selectedHour;
  final bool use24h;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final hours = use24h
        ? <int>[for (var hour = 0; hour < 24; hour++) hour]
        : <int>[for (var hour = 1; hour <= 12; hour++) hour];

    return SizedBox(
      width: 256,
      height: 256,
      child: Stack(
        children: <Widget>[
          Positioned.fill(
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: scheme.surfaceContainerHighest,
                shape: BoxShape.circle,
              ),
            ),
          ),
          for (final hour in hours)
            _dialDigit(
              scheme,
              hour,
              use24h && hour >= 12,
              hour == selectedHour,
            ),
          Positioned(
            left: 124,
            top: 124,
            child: Container(
              width: 8,
              height: 8,
              decoration: BoxDecoration(
                color: scheme.primary,
                shape: BoxShape.circle,
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _dialDigit(ColorScheme scheme, int hour, bool innerRing, bool active) {
    final angle = (hour % 12) / 12 * _selectionTau;
    return Positioned.fill(
      child: Transform.rotate(
        angle: angle,
        child: Align(
          alignment: Alignment.topCenter,
          child: Padding(
            padding: EdgeInsets.only(top: innerRing ? 46 : 12),
            child: Transform.rotate(
              angle: -angle,
              child: Container(
                width: 32,
                height: 32,
                alignment: Alignment.center,
                decoration: active
                    ? BoxDecoration(
                        color: scheme.primary,
                        shape: BoxShape.circle,
                      )
                    : null,
                child: Text(
                  '$hour',
                  style: TextStyle(
                    fontSize: 14,
                    color: active ? scheme.onPrimary : scheme.onSurface,
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Static HH : MM input preview with an optional AM/PM badge.
class _SelectionTimeInput extends StatelessWidget {
  const _SelectionTimeInput({
    required this.hour,
    required this.minute,
    required this.use24h,
    this.enabled = true,
  });

  final int hour;
  final int minute;
  final bool use24h;
  final bool enabled;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final int displayHour = use24h ? hour : (hour % 12 == 0 ? 12 : hour % 12);
    // M3 disabled tokens: content 38 % `onSurface`, container 12 % `onSurface`
    // (`pickers.rs:1536-1620`, `spawn_time_field` / `spawn_period_badge`).
    final Color digitColor = enabled
        ? scheme.onSurface
        : scheme.onSurface.withValues(alpha: 0.38);
    final Color separatorColor = enabled
        ? scheme.onSurfaceVariant
        : scheme.onSurface.withValues(alpha: 0.38);
    final Color fieldFill = enabled
        ? scheme.surfaceContainerHighest
        : scheme.onSurface.withValues(alpha: 0.12);
    final Color badgeFill = enabled
        ? scheme.primary
        : scheme.onSurface.withValues(alpha: 0.12);
    final Color badgeText = enabled
        ? scheme.onPrimary
        : scheme.onSurface.withValues(alpha: 0.38);

    Widget field(int value) {
      return Container(
        width: 96,
        height: 72,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          color: fieldFill,
          borderRadius: BorderRadius.circular(8),
        ),
        child: Text(
          value.toString().padLeft(2, '0'),
          style: TextStyle(fontSize: 36, height: 44 / 36, color: digitColor),
        ),
      );
    }

    return Row(
      mainAxisAlignment: MainAxisAlignment.center,
      children: <Widget>[
        field(displayHour),
        const SizedBox(width: 8),
        Text(':', style: TextStyle(fontSize: 32, color: separatorColor)),
        const SizedBox(width: 8),
        field(minute),
        if (!use24h) ...<Widget>[
          const SizedBox(width: 8),
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
            decoration: BoxDecoration(
              color: badgeFill,
              borderRadius: BorderRadius.circular(8),
            ),
            child: Text(
              hour >= 12 ? 'PM' : 'AM',
              style: TextStyle(fontSize: 14, height: 20 / 14, color: badgeText),
            ),
          ),
        ],
      ],
    );
  }
}

/// One label row of a menu surface.
class _SelectionMenuEntry {
  const _SelectionMenuEntry(
    this.label, {
    this.enabled = true,
    this.dividerAfter = false,
    this.selected = false,
  });

  final String label;
  final bool enabled;
  final bool dividerAfter;

  /// Whether the entry starts out as the menu's selected row.
  ///
  /// Rust marks the first dropdown entry with `Md3MenuItem::selected()`, which
  /// only feeds the accessibility meta and paints no fill.
  final bool selected;
}

/// Interactive menu panel rendered **in the flow**, not in an overlay.
///
/// The Rust gallery spawns its menus `.opened()`, so the rest state shows the
/// panels with all entries. A real [MenuAnchor] popup lives in the [Overlay]
/// and disappears as soon as an ancestor scrolls, which made the section 22 px
/// shorter than the Bevy reference. This preview therefore renders the panel
/// as a normal child: 280 dp wide, an 8 dp panel padding, 264 x 48 dp rows, a
/// 1 dp divider, and a 4/12 dp radius. The rows are still real
/// [MenuItemButton]s, so hover, press, focus, `selected` semantics and the
/// disabled row keep their Material behaviour.
///
/// The caption row is the open/close control. It shows a chevron while the
/// panel is collapsed and is otherwise indistinguishable from the Rust caption,
/// so the open rest state stays pixel-compatible.
class _SelectionMenu extends StatefulWidget {
  const _SelectionMenu({
    required this.name,
    required this.background,
    required this.borderColor,
    required this.radius,
    required this.entries,
    this.entryGap = 0,
  });

  /// Caption above the panel and accessible name of the toggle.
  final String name;
  final Color background;
  final Color borderColor;
  final double radius;
  final double entryGap;
  final List<_SelectionMenuEntry> entries;

  @override
  State<_SelectionMenu> createState() => _SelectionMenuState();
}

class _SelectionMenuState extends State<_SelectionMenu> {
  /// Index of the entry exposed through `selected` semantics.
  late int? _selected = () {
    for (var index = 0; index < widget.entries.length; index++) {
      if (widget.entries[index].selected) {
        return index;
      }
    }
    return null;
  }();

  /// The Rust previews are spawned open.
  bool _open = true;

  void _toggle() => setState(() => _open = !_open);

  /// M3 menus close on activation while the chosen row stays selected.
  void _select(int index) {
    setState(() {
      _selected = index;
      _open = false;
    });
  }

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;

    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Material(
          type: MaterialType.transparency,
          child: Semantics(
            expanded: _open,
            child: InkWell(
              key: ValueKey<String>('selection-menu-toggle-${widget.name}'),
              onTap: _toggle,
              borderRadius: BorderRadius.circular(4),
              child: SizedBox(
                height: 14,
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: <Widget>[
                    Text(
                      widget.name,
                      style: TextStyle(
                        fontSize: 11,
                        // Bevy rounds 11 px * 1.2 up to a 14 px line box.
                        height: 14 / 11,
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                    if (!_open) ...<Widget>[
                      const SizedBox(width: 4),
                      Icon(
                        Icons.expand_more,
                        size: 14,
                        color: scheme.onSurfaceVariant,
                      ),
                    ],
                  ],
                ),
              ),
            ),
          ),
        ),
        if (_open) ...<Widget>[
          const SizedBox(height: 10),
          _buildPanel(context),
        ],
      ],
    );
  }

  Widget _buildPanel(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    // 8 dp of panel padding leaves 264 dp for a full-width row. The 1 dp side
    // border is painted inside the Material shape, so it never widens the
    // surface or shifts the rows.
    const double rowWidth = 264;

    return SizedBox(
      key: ValueKey<String>('selection-menu-panel-${widget.name}'),
      width: 280,
      child: Material(
        color: widget.background,
        surfaceTintColor: Colors.transparent,
        shadowColor: scheme.shadow,
        elevation: 3,
        clipBehavior: Clip.antiAlias,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(widget.radius),
          side: BorderSide(color: widget.borderColor),
        ),
        child: Padding(
          padding: const EdgeInsets.all(_selectionMenuPadding),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              for (
                var index = 0;
                index < widget.entries.length;
                index++
              ) ...<Widget>[
                if (index > 0 && widget.entryGap > 0)
                  SizedBox(height: widget.entryGap),
                _buildRow(index, rowWidth),
                if (widget.entries[index].dividerAfter)
                  SizedBox(
                    width: rowWidth,
                    child: Divider(
                      height: 1,
                      thickness: 1,
                      color: scheme.outlineVariant,
                    ),
                  ),
              ],
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildRow(int index, double rowWidth) {
    final _SelectionMenuEntry entry = widget.entries[index];
    final bool selected = _selected == index;

    return MergeSemantics(
      child: Semantics(
        selected: selected,
        child: SizedBox(
          width: rowWidth,
          height: _selectionMenuItemHeight,
          child: MenuItemButton(
            onPressed: entry.enabled ? () => _select(index) : null,
            style: MenuItemButton.styleFrom(
              padding: const EdgeInsets.symmetric(horizontal: 12),
              minimumSize: Size(rowWidth, _selectionMenuItemHeight),
              tapTargetSize: MaterialTapTargetSize.shrinkWrap,
            ),
            child: Align(
              alignment: Alignment.centerLeft,
              child: Text(
                entry.label,
                style: const TextStyle(
                  fontSize: 14,
                  fontWeight: FontWeight.w400,
                  letterSpacing: 0,
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
