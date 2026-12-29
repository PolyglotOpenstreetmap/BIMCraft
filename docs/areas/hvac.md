# HVAC: air conditioning

The HVAC tab models an air-conditioning system at the level a building project coordinates it: equipment, ducts with their
fittings, air terminals, refrigerant and condensate pipes, and hangers. It is the first slice of issue #444, which the
[roadmap](../../ROADMAP.md) lists. It routes nothing and sizes nothing: there is no
load calculation, no duct sizing and no flow analysis, and the capacities, airflows and sizes of the starter families are
examples to edit.

## Design note

**In the core, not a plugin.** A plugin runs commands and adds buttons; it can't add a family category, a parameter kind, an IFC
class, a schedule field or a check on the model, and this needs each. What is new is data on what exists, as
[the discipline tabs](../disciplines.md) ask:

| Thing | What it is |
|---|---|
| Duct, refrigerant and condensate pipe | a run (`Element::Duct`, `Element::Pipe`), its `system` a name |
| Equipment, air terminal, duct fitting | a component of a family of category `mechanicalequipment`, `diffuser`, `ductfitting` |
| Hanger | a component of category `hanger` that remembers what it holds (`Component::hangs`) |
| Cooling capacity, airflow | family parameters of two new kinds, `power` (W) and `airflow` (m³/h) |
| Where a duct meets a family | a connector of the new kind `duct` |

`airterminal` was taken: it is lightning protection's captor, and files hold it. So the terminals air leaves and returns by are
`diffuser`, shown as Air Diffusers.

**Fittings are components, not joints of a run.** A run is a straight line between two points, and everything that draws, cuts
and exports one relies on it. A component has a place, solids, connectors, a schedule row and an IFC class already.

**The file.** `format` stays 22. A project made before opens as it was and saves the same; one that uses any of this is refused
by a release that reads up to 21, and an earlier build of 22 leaves the new parts out and says so. Commands gained parameters
(`slope`, `category` of `network`) and lost none.

## Units

A `power` is kept in watts and an `airflow` in m³/h, whatever the project shows. A metric project shows kW and m³/h, an imperial one
Btu/h and cfm (`Units::power`, `Units::airflow`). Typed, `kW`, `W`, `Btu/h`, `TR` and `FRT` are read for the one, and `m³/h`, `l/s` and
`cfm` for the other. A schedule cell always says its unit.

## Equipment and air terminals

`fixtures.rs` (`air_conditioning`) draws a wall split's indoor unit, a cassette, an outdoor unit, a ducted fan coil, a supply diffuser, a
return grille and a wall register. Capacity is a type parameter, `Airflow` a type's on equipment and an instance's on a terminal, and
`System` an instance's on both. `default_elevation` is the height each stands at when it is given none: by the `component` command
for those that stand on a level, by the tab's tools for those made for a ceiling too. Their refrigerant (liquid and
gas), condensate, duct and power connectors are where the lines leave them.

What goes in a ceiling is work plane-based, its face at z = 0 on the ceiling's underside. The tab's tools put it on the ceiling over the
point clicked, in a plan or a reflected ceiling plan (`Model::face_in_plan`), where it follows the ceiling; with no ceiling there it stands at
its default height. Rooms and ceilings needed no new link for that.

## In the drawings

A floor plan draws what is over its cut plane, up to the view range's top, dashed: units, fittings, terminals and hangers as the ducts
and pipes they go with (`view_range::dashed_over_cut`). A reflected ceiling plan looks up at the terminals, units, fittings and ducts that no
ceiling hides, a ceiling's opening included. Sections and the 3D view draw their solids. Each category is a row of Visibility/Graphics.

## Ducts and fittings

`duct_fitting {ids}` joins two or three ducts by how they meet, and trims them to the fitting's connectors, in one undo step:

- **An elbow** where two of one size turn a corner, at any angle up to 170°. Its radius is the duct's width unless `radius` says.
- **A tee** where one ends on another's centre line, square to it. The other is parted there, and what hung from its far piece hangs
  from it still. Three ducts that meet, two of them in line, make one too.
- **A transition** between two that run on and differ in size or shape, or stand aside of each other by up to their own size.

The centre lines must meet to the millimetre. Rectangular ducts lie level; round ones run any way, so a riser takes an elbow. A
fitting takes the ducts' system and refuses ducts of two. A cross, an oblique branch and a tee whose run changes size have no fitting yet, and
the command says which it met.

Fittings don't follow ducts moved later, as pipe fittings don't: `network {category: duct}` says which ends came open, and warns of a duct
that meets another size with no transition (`sizes_differ`).

## Pipes that fall

`slope` on `pipe` and `duct` is the percent a chain falls along its points from the first, in place of `end_offset`. A run's JSON and its
schedule give its start and end heights over its level and its slope. The refrigerant types are copper by outside diameter; insulation
isn't modelled.

## Hangers

`hanger {ids}` places them on ducts, pipes, conduits, trays, cables (at points, a count or a widest spacing) and units (a rod at each corner). The rule,
in `hangers.rs`:

1. Go straight up from the hanger's point.
2. A **floor** or a **roof** whose underside is over that point supports it, unless an opening or a shaft is there; so does a **beam** whose
   footprint holds the point. A ceiling, a wall, a column or another service never does.
3. Of those whose underside is at or over the top of what hangs, the lowest is the support.
4. The rod runs up to it from the underside of what a trapeze carries, or from the top of what a clevis or a rod holds.

`Rod Length`, `Supported`, `Width` and `Height` of the hanger are set from that after each command that changes the hanger, its host or what is over
it. With no support the hanger stays, `Supported` is no, `Rod Length` is taken away, and the reply and the project's warnings name it. A
hanger is deleted with its host. Phases and design options are not weighed: a slab of another option supports. No spacing or load is
assumed, since both are a standard's.

## IFC

| Element | Class | Property sets, besides `BIMCraft_FamilyParameters` |
|---|---|---|
| Indoor, outdoor unit | `IfcUnitaryEquipment` `SPLITSYSTEM`, `AIRCONDITIONINGUNIT` | `Pset_UnitaryEquipmentTypeCommon` |
| Fan coil | `IfcUnitaryEquipment` `AIRHANDLER` | the same |
| Diffuser, grille, register | `IfcAirTerminal` | `Pset_AirTerminalTypeCommon`, `Pset_AirTerminalOccurrence` (`AirflowType`, `AirFlowRate`) |
| Duct | `IfcDuctSegment` | `Pset_DuctSegmentTypeCommon` (shape and size) |
| Elbow, tee, transition | `IfcDuctFitting` `BEND`, `JUNCTION`, `TRANSITION` | `Pset_DuctFittingTypeCommon` |
| Sloped pipe | `IfcPipeSegment` | `Pset_PipeSegmentOccurrence` (`Gradient`) |
| Hanger | `IfcDiscreteAccessory` `USERDEFINED`, object type `Hanger` | none |

IFC4 stays the version written. Cooling capacity has no standard property that fits (IFC4 asks for the sensible and the latent
apart), so it is an `IfcPowerMeasure` in the family's own set. A file that holds either declares the watt and m³/s. Everything with a `System`
is assigned to that `IfcSystem` with its ducts and pipes.

Read back, each product is of its category with its shape and its box, and its capacity, airflow, load and system are parameters of the
family that comes in. Its sizes are in its shape and drive nothing. What it does not get back is what IFC has no place for: its family's formulas and connectors, and what a hanger holds.

## Tests

`hvac_tests.rs` drives all of it through commands. In tests, every command also holds the hangers it reached to what working all of them out makes.
[samples/hvac.txt](../../samples/hvac.txt) builds a small office with a fan coil, ducts, terminals, a split and hangers; after touching this
area run it, validate its IFC (`ci/validate_ifc.py`), and look at its plan, ceiling plan, section and 3D view.
