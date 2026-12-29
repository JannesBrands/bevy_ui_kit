import 'package:cupertino_ui/cupertino_ui.dart';
import 'package:widget_parity/faults.dart';

/// Every deliberate Cupertino mistake, by file name.
///
/// Same contract as `faults.dart`: the comparison must report each one
/// against the reference shot of its case.
final Map<String, Fault> cupertinoFaults = <String, Fault>{
  // The large button's corner radius is 12; a 40 radius pill is a
  // different silhouette.
  'cupertino_button_radius_40': Fault(
    'cupertino_button_filled',
    (_) => const CupertinoButton.filled(
      onPressed: _noop,
      borderRadius: BorderRadius.all(Radius.circular(40)),
      child: Text('Save'),
    ),
    system: 'cupertino',
  ),
  // The switch of the case starts off; showing it on changes the track
  // colour and the thumb position.
  'cupertino_switch_on': Fault(
    'cupertino_switch',
    (_) => const CupertinoSwitch(value: true, onChanged: _noopBool),
    system: 'cupertino',
  ),
  // The checkbox of the case starts unchecked; showing it checked
  // changes the fill and adds the check glyph.
  'cupertino_checkbox_checked': Fault(
    'cupertino_checkbox',
    (_) => const CupertinoCheckbox(value: true, onChanged: _noopNullableBool),
    system: 'cupertino',
  ),
  // The tab bar of the case starts on its first tab; starting on the
  // third tab swaps every active tint and the filled glyphs.
  'cupertino_tab_bar_third_selected': Fault(
    'cupertino_tab_bar',
    (_) => CupertinoTabBar(
      currentIndex: 2,
      onTap: _noopInt,
      items: const <BottomNavigationBarItem>[
        BottomNavigationBarItem(
          icon: Icon(CupertinoIcons.home),
          activeIcon: Icon(CupertinoIcons.house_fill),
          label: 'Home',
        ),
        BottomNavigationBarItem(
          icon: Icon(CupertinoIcons.map),
          activeIcon: Icon(CupertinoIcons.map_fill),
          label: 'Map',
        ),
        BottomNavigationBarItem(
          icon: Icon(CupertinoIcons.bell),
          activeIcon: Icon(CupertinoIcons.bell_fill),
          label: 'Alerts',
        ),
      ],
    ),
    system: 'cupertino',
  ),
  // The slider of the case sits at 0.5; showing 0.9 moves the thumb
  // and lengthens the active track.
  'cupertino_slider_at_max': Fault(
    'cupertino_slider',
    (_) => const CupertinoSlider(value: 0.9, onChanged: _noopDouble),
    system: 'cupertino',
  ),
  // The classic segmented control of the case selects the first
  // segment; selecting the second moves the filled segment and swaps
  // the label colours.
  'cupertino_segmented_second': Fault(
    'cupertino_segmented',
    (_) => CupertinoSegmentedControl<int>(
      children: const <int, Widget>{
        0: Text('One'),
        1: Text('Two'),
        2: Text('Three'),
      },
      groupValue: 1,
      onValueChanged: (_) {},
    ),
    system: 'cupertino',
  ),
  // The sliding segmented control of the case selects the first
  // segment; selecting the third moves the thumb to the last segment.
  'cupertino_sliding_segmented_third': Fault(
    'cupertino_sliding_segmented',
    (_) => CupertinoSlidingSegmentedControl<int>(
      children: const <int, Widget>{
        0: Text('One'),
        1: Text('Two'),
        2: Text('Three'),
      },
      groupValue: 2,
      onValueChanged: (_) {},
    ),
    system: 'cupertino',
  ),
};

void _noopInt(int value) {}

void _noop() {}

void _noopBool(bool value) {}

void _noopNullableBool(bool? value) {}

void _noopDouble(double value) {}
