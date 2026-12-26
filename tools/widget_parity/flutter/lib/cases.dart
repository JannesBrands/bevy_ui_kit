import 'package:material_ui/material_ui.dart';

/// The widget of every case in `cases.json`.
///
/// Only stock widgets with their defaults belong here. A widget that is
/// styled until it looks like the kit hides the difference that this test
/// has to find.
final Map<String, WidgetBuilder> widgetCases = <String, WidgetBuilder>{
  'control_box': (_) => Container(
    width: 80,
    height: 40,
    decoration: BoxDecoration(
      color: const Color(0xFF6750A4),
      borderRadius: BorderRadius.circular(12),
      border: Border.all(color: const Color(0xFF1D1B20), width: 2),
    ),
  ),
  'control_text': (BuildContext context) =>
      Text('Hamburgefonstiv 123', style: Theme.of(context).textTheme.bodyLarge),
  'control_shadow': (_) => Container(
    width: 80,
    height: 40,
    decoration: const BoxDecoration(
      color: Color(0xFFFFFFFF),
      boxShadow: <BoxShadow>[
        BoxShadow(
          color: Color(0x33000000),
          offset: Offset(0, 4),
          blurRadius: 8,
        ),
      ],
    ),
  ),
  'button_filled': (_) =>
      FilledButton(onPressed: () {}, child: const Text('Save')),
  'button_filled_focus': (_) =>
      FilledButton(onPressed: () {}, child: const Text('Save')),
  'button_elevated': (_) =>
      ElevatedButton(onPressed: () {}, child: const Text('Save')),
  'card_elevation_6': (_) =>
      const Card(elevation: 6, child: SizedBox(width: 80, height: 40)),
  'card_elevation_12': (_) =>
      const Card(elevation: 12, child: SizedBox(width: 80, height: 40)),
  'button_tonal': (_) =>
      FilledButton.tonal(onPressed: () {}, child: const Text('Save')),
  'button_outlined': (_) =>
      OutlinedButton(onPressed: () {}, child: const Text('Save')),
  'button_text': (_) => TextButton(onPressed: () {}, child: const Text('Save')),
  'tabs_primary': (_) => const DefaultTabController(
    length: 3,
    child: TabBar(
      tabs: <Widget>[
        Tab(text: 'One'),
        Tab(text: 'Two'),
        Tab(text: 'Three'),
      ],
    ),
  ),
};
