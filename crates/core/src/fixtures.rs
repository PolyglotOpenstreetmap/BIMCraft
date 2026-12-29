//! The fixtures and devices a new project starts with, BIMCraft's own drawings: what the discipline tabs place as components
//! (Plumbing's basins, sinks, showers, drains, fittings and valves, and the other tabs' as they come). Each stands with its
//! back on its x axis and its front toward -y, as the furniture does; a pipe fitting or a valve is centred on its pipe, so
//! placing it at a pipe's height lines them up.

use bimcraft_i18n::msg;

use serde_json::{Value, json};

use crate::language::Language;

/// The starter fixtures, as family definitions by name, in `language`.
pub fn library(language: Language) -> Vec<(String, Value)> {
    let mut out = plumbing(language);
    out.extend(pipework(language));
    out.extend(electrical(language));
    out.extend(lightning(language));
    out.extend(telecom(language));
    out.extend(air_conditioning(language));
    out.extend(ductwork(language));
    out.extend(hangers(language));
    out
}

/// A box from `[x0, y0, x1, y1]` up from `z0` to `z1`, each a number or a formula, of material `m`.
fn block([x0, y0, x1, y1]: [Value; 4], z0: Value, z1: Value, m: &str) -> Value {
    json!({"profile": [[x0, y0], [x1.clone(), y0], [x1, y1.clone()], [x0, y1]], "from": z0, "to": z1, "material": m})
}

/// What a form cuts out of the solids listed before it: the same shape, no material.
fn void(mut form: Value) -> Value {
    if let Some(o) = form.as_object_mut() {
        o.remove("material");
        o.insert("void".into(), json!(true));
    }
    form
}

/// A cylinder standing up from `z0` to `z1`, round (`x`, `y`).
fn post(x: Value, y: Value, r: Value, z0: Value, z1: Value, m: &str) -> Value {
    json!({"circle": {"centre": [x, y], "radius": r}, "from": z0, "to": z1, "material": m})
}

fn size(name: &str, value: f64) -> Value {
    json!({"name": name, "value": value})
}

fn material(name: &str, value: &str) -> Value {
    json!({"name": name, "kind": "material", "value": value})
}

fn f(e: impl Into<String>) -> Value {
    Value::String(e.into())
}

/// A load parameter, in volt-amperes: a number, which each type may set.
fn load(name: &str, value: f64) -> Value {
    json!({"name": name, "kind": "number", "value": value})
}

/// How far into the room, out from the wall's face, a wall device's room calculation point stands, mm.
pub const ROOM_POINT_OUT: f64 = 150.0;

/// A wall device's room calculation point, as Revit's wall-mounted families have one: [`ROOM_POINT_OUT`] in front of the
/// wall's face (its front is toward -y) at `z`, so a device on the face is in the room on its side.
fn room_point(z: Value) -> Value {
    json!([0, -ROOM_POINT_OUT, z])
}

/// A one-pole power connector of 127 V that draws the load `load_va` names (a parameter, or a number), as `classification`.
fn power(load_va: Value, power_factor: f64, classification: &str) -> Value {
    json!({
        "kind": "power", "system": "power-balanced", "poles": 1, "voltage": 127, "load_va": load_va, "power_factor": power_factor,
        "classification": classification
    })
}

/// A pipe connector of `domain` (`cold`, `hot`, `waste`…) and `flow`, at `at` in the family's axes, facing `direction` (the way
/// its pipe leaves it), of nominal diameter `dn` mm.
pub(crate) fn pipe(domain: &str, flow: &str, at: [Value; 3], direction: [f64; 3], dn: f64) -> Value {
    json!({"kind": "pipe", "domain": domain, "flow": flow, "at": at, "direction": direction, "size": dn})
}

/// Sanitary fixtures: a kitchen sink, a shower, a floor drain (the WC, the washbasin and the bathtub are in the furniture's
/// library).
fn plumbing(language: Language) -> Vec<(String, Value)> {
    let w = |s: &str| language.word(s).to_string();
    let (width, depth, height) = (w("Width"), w("Depth"), w("Height"));
    let (metal, porcelain, mat) = (w("Metal"), w("Porcelain"), w("Material"));
    let n = |x: f64| json!(x);
    let (half_w, minus_half_w) = (format!("{width} / 2"), format!("-{width} / 2"));
    let mut out = Vec::new();

    // A kitchen sink on four legs: its steel top, a bowl cut into it with a drainer beside, and a tap at the back.
    let bowl = |inset: f64| {
        block(
            [
                f(format!("-({width}) / 2 + {}", 60.0 + inset)),
                f(format!("-({depth}) + {}", 60.0 + inset)),
                f(format!("{width} / 2 - 300 - {inset}")),
                n(-60.0 - inset),
            ],
            f(format!("{height} - {}", 200.0 - inset)),
            f(height.clone()),
            &metal,
        )
    };
    let leg = |east: bool, north: bool| {
        let x = if east {
            [f(format!("{width} / 2 - 50")), f(format!("{width} / 2 - 10"))]
        } else {
            [f(format!("-({width}) / 2 + 10")), f(format!("-({width}) / 2 + 50"))]
        };
        let y = if north { [n(-50.0), n(-10.0)] } else { [f(format!("-({depth}) + 10")), f(format!("-({depth}) + 50"))] };
        let [x0, x1] = x;
        let [y0, y1] = y;
        block([x0, y0, x1, y1], n(0.0), f(format!("{height} - 40")), &metal)
    };
    // The bowl's middle, whatever the sink's width: its drainer is 300 and its walls 70 wide.
    let tap_x = -120.0;
    let mut forms = vec![
        block(
            [f(minus_half_w.clone()), f(format!("-{depth}")), f(half_w.clone()), n(0.0)],
            f(format!("{height} - 40")),
            f(height.clone()),
            &metal,
        ),
        // The bowl: its walls and floor, then the cut that opens it.
        block(
            [f(format!("-({width}) / 2 + 50")), f(format!("-({depth}) + 50")), f(format!("{width} / 2 - 290")), n(-50.0)],
            f(format!("{height} - 210")),
            f(format!("{height} - 40")),
            &metal,
        ),
    ];
    forms.push(void(bowl(10.0)));
    forms.extend([(true, true), (true, false), (false, true), (false, false)].map(|(e, nn)| leg(e, nn)));
    forms.push(post(n(tap_x), n(-40.0), n(15.0), f(height.clone()), f(format!("{height} + 250")), &metal));
    forms.push(block(
        [n(tap_x - 15.0), n(-220.0), n(tap_x + 15.0), n(-25.0)],
        f(format!("{height} + 220")),
        f(format!("{height} + 250")),
        &metal,
    ));
    out.push((
        w(msg!("Kitchen Sink")),
        json!({
            "category": "plumbing",
            "kind": "sink",
            "parameters": [size(&width, 1200.0), size(&depth, 550.0), size(&height, 900.0), material(&mat, &metal)],
            "types": {"1200 x 550": {}, "800 x 500": {&width: 800, &depth: 500}},
            "forms": forms,
            // Its waste under the bowl and its cold water beside it, both in the wall behind.
            "connectors": [
                pipe("waste", "out", [n(tap_x), n(0.0), f(format!("{height} - 400"))], [0.0, 1.0, 0.0], 50.0),
                pipe("cold", "in", [n(tap_x - 150.0), n(0.0), f(format!("{height} - 300"))], [0.0, 1.0, 0.0], 20.0)
            ]
        }),
    ));

    // A shower: its tray, and the head on an arm from a riser at the wall.
    let hollow = void(block(
        [f(format!("-({width}) / 2 + 60")), f(format!("-({depth}) + 60")), f(format!("{width} / 2 - 60")), n(-60.0)],
        n(25.0),
        n(50.0),
        "",
    ));
    out.push((
        w(msg!("Shower")),
        json!({
            "category": "plumbing",
            "kind": "shower",
            "parameters": [size(&width, 900.0), size(&depth, 900.0)],
            "types": {"900 x 900": {}, "800 x 800": {&width: 800, &depth: 800}},
            "forms": [
                block([f(minus_half_w), f(format!("-{depth}")), f(half_w), n(0.0)], n(0.0), n(50.0), &porcelain),
                hollow,
                post(n(0.0), n(-60.0), n(12.0), n(50.0), n(2100.0), &metal),
                block([n(-12.0), n(-300.0), n(12.0), n(-48.0)], n(2070.0), n(2100.0), &metal),
                post(n(0.0), n(-300.0), n(90.0), n(2040.0), n(2070.0), &metal)
            ],
            // Its waste in the middle of the tray, and the mixer's cold and hot water in the wall.
            "connectors": [
                pipe("waste", "out", [n(0.0), f(format!("-({depth}) / 2")), n(0.0)], [0.0, 0.0, -1.0], 40.0),
                pipe("cold", "in", [n(-100.0), n(0.0), n(1100.0)], [0.0, 1.0, 0.0], 20.0),
                pipe("hot", "in", [n(100.0), n(0.0), n(1100.0)], [0.0, 1.0, 0.0], 20.0)
            ]
        }),
    ));

    // A floor drain: its frame flush with the floor, a round opening, and the slats of its grate.
    let side = &width;
    let opening = void(post(n(0.0), n(0.0), f(format!("({side}) / 2 - 20")), n(-30.0), n(0.0), ""));
    let slat = |at: f64| {
        block([f(format!("-({side}) / 2 + 20")), n(at - 4.0), f(format!("{side} / 2 - 20")), n(at + 4.0)], n(-10.0), n(0.0), &metal)
    };
    out.push((
        w(msg!("Floor Drain")),
        json!({
            "category": "drain",
            "kind": "floor_drain",
            "parameters": [size(&width, 150.0)],
            "types": {"150 x 150": {}, "100 x 100": {&width: 100}},
            "forms": [
                block([f(format!("-({side}) / 2")), f(format!("-({side}) / 2")), f(format!("{side} / 2")), f(format!("{side} / 2"))], n(-50.0), n(0.0), &metal),
                opening,
                slat(-20.0), slat(0.0), slat(20.0)
            ],
            "connectors": [pipe("waste", "out", [n(0.0), n(0.0), n(-50.0)], [0.0, 0.0, -1.0], 40.0)]
        }),
    ));
    out
}

/// Pipe fittings and a valve, centred on the pipe they join (its centre line at their z = 0, along x, and a branch toward +y),
/// with a connector at each end, of their diameter and the domain of the pipe they join.
pub fn pipework(language: Language) -> Vec<(String, Value)> {
    let w = |s: &str| language.word(s).to_string();
    let (diameter, mat) = (w(msg!("Diameter")), w("Material"));
    let (pvc, metal) = (w(msg!("PVC")), w("Metal"));
    let r = format!("{diameter} / 2");
    // A hub's length past the pipe's axis: a pipe's diameter and a half, and 30 mm.
    let hub = format!("{diameter} * 1.5 + 30");
    // A pipe along x from `a` to `b`, and one along y; round, in the sketch planes that sweep along them.
    let along_x =
        |a: &str, b: &str, m: &str| json!({"plane": "yz", "circle": {"centre": [0, 0], "radius": r}, "from": a, "to": b, "material": m});
    let along_y =
        |a: &str, b: &str, m: &str| json!({"plane": "xz", "circle": {"centre": [0, 0], "radius": r}, "from": a, "to": b, "material": m});
    let sizes = |names: &[&str]| -> Value {
        names
            .iter()
            .map(|n| (n.to_string(), json!({&diameter: n.parse::<f64>().unwrap_or(50.0)})))
            .collect::<serde_json::Map<String, Value>>()
            .into()
    };
    let neg = |e: &str| format!("-({e})");
    // An end of it: where its pipe goes in, the way it leaves, its diameter, any domain.
    let end = |at: [Value; 3], direction: [f64; 3]| json!({"kind": "pipe", "at": at, "direction": direction, "size": diameter});
    let zero = || json!(0);
    vec![
        (
            w(msg!("Elbow 90")),
            json!({
                "category": "pipefitting",
                "kind": "bend",
                "parameters": [size(&diameter, 50.0), material(&mat, &pvc)],
                "types": sizes(&["25", "50", "110"]),
                "forms": [along_x(&neg(&hub), &r, &mat), along_y(&neg(&r), &hub, &mat)],
                "connectors": [end([f(neg(&hub)), zero(), zero()], [-1.0, 0.0, 0.0]), end([zero(), f(hub.clone()), zero()], [0.0, 1.0, 0.0])]
            }),
        ),
        (
            w(msg!("Tee")),
            json!({
                "category": "pipefitting",
                "kind": "tee",
                "parameters": [size(&diameter, 50.0), material(&mat, &pvc)],
                "types": sizes(&["25", "50", "110"]),
                "forms": [along_x(&neg(&hub), &hub, &mat), along_y("0", &hub, &mat)],
                "connectors": [
                    end([f(neg(&hub)), zero(), zero()], [-1.0, 0.0, 0.0]),
                    end([f(hub.clone()), zero(), zero()], [1.0, 0.0, 0.0]),
                    end([zero(), f(hub.clone()), zero()], [0.0, 1.0, 0.0])
                ]
            }),
        ),
        (
            w(msg!("Gate Valve")),
            json!({
                "category": "pipeaccessory",
                "parameters": [size(&diameter, 50.0), material(&mat, &metal)],
                "types": sizes(&["25", "50"]),
                "forms": [
                    along_x(&neg(&hub), &hub, &mat),
                    post(json!(0), json!(0), f(format!("{diameter} * 0.7")), f(neg(&r)), f(format!("{diameter} * 0.7")), &mat),
                    post(json!(0), json!(0), f(format!("{diameter} * 0.25")), f(format!("{diameter} * 0.7")), f(format!("{diameter} * 1.6")), &mat),
                    post(json!(0), json!(0), f(format!("{diameter} * 0.8")), f(format!("{diameter} * 1.6")), f(format!("{diameter} * 1.7")), &mat)
                ],
                "connectors": [end([f(neg(&hub)), zero(), zero()], [-1.0, 0.0, 0.0]), end([f(hub.clone()), zero(), zero()], [1.0, 0.0, 0.0])]
            }),
        ),
    ]
}

/// Electrical equipment, luminaires and devices: a distribution board, a ceiling and a recessed luminaire, an outlet and a switch.
/// A wall device stands with its back on its x axis, its front toward -y, at the height its type says (`Mounting Height`: a board's
/// bottom, a device's centre); a luminaire hangs from the height it is given, the underside of the slab by default.
fn electrical(language: Language) -> Vec<(String, Value)> {
    let w = |s: &str| language.word(s).to_string();
    let (width, depth, height, mounting) = (w("Width"), w("Depth"), w("Height"), w(msg!("Mounting Height")));
    let (diameter, mat, metal, plaster, glass) = (w("Diameter"), w("Material"), w("Metal"), w(msg!("Plaster")), w("Glass"));
    let load_name = w(msg!("Load"));
    let n = |x: f64| json!(x);
    let (half_w, minus_half_w) = (format!("{width} / 2"), format!("-({width}) / 2"));
    // The mounting height, and `d` mm over it.
    let up = |d: f64| f(format!("{mounting} + ({d})"));
    let mut out = Vec::new();

    // A distribution board: a box on the wall, its door a little proud of it.
    out.push((
        w(msg!("Distribution Board")),
        json!({
            "category": "equipment",
            "parameters": [size(&width, 400.0), size(&height, 500.0), size(&depth, 120.0), size(&mounting, 1300.0), material(&mat, &metal)],
            "types": {"12 circuits": {}, "24 circuits": {&width: 500, &height: 700}, "36 circuits": {&width: 600, &height: 900}},
            "room_calculation_point": room_point(f(format!("{mounting} + {height} / 2"))),
            "forms": [
                block([f(minus_half_w.clone()), f(format!("-({depth})")), f(half_w.clone()), n(0.0)], f(mounting.clone()), f(format!("{mounting} + {height}")), &mat),
                block(
                    [f(format!("{minus_half_w} + 15")), f(format!("-({depth}) - 12")), f(format!("{half_w} - 15")), f(format!("-({depth})"))],
                    up(15.0),
                    f(format!("{mounting} + {height} - 15")),
                    &mat
                )
            ]
        }),
    ));

    // A ceiling luminaire, round: its body against the slab and its lens under it.
    let r = format!("{diameter} / 2");
    out.push((
        w(msg!("Ceiling Luminaire")),
        json!({
            "category": "lighting",
            "parameters": [size(&diameter, 300.0), size(&mounting, 3000.0), load(&load_name, 12.0)],
            "types": {"300": {}, "400": {&diameter: 400, &load_name: 18}},
            "connectors": [power(f(load_name.clone()), 0.95, "lighting")],
            "forms": [
                post(n(0.0), n(0.0), f(r.clone()), up(-40.0), f(mounting.clone()), &plaster),
                post(n(0.0), n(0.0), f(format!("{r} * 0.9")), up(-60.0), up(-40.0), &glass)
            ]
        }),
    ));

    // A recessed luminaire, square, flush with the ceiling's underside.
    out.push((
        w(msg!("Recessed Luminaire")),
        json!({
            "category": "lighting",
            "parameters": [size(&width, 600.0), size(&depth, 600.0), size(&mounting, 3000.0), load(&load_name, 36.0)],
            "types": {"600 x 600": {}, "1200 x 300": {&width: 1200, &depth: 300, &load_name: 40}},
            "connectors": [power(f(load_name.clone()), 0.95, "lighting")],
            "forms": [
                block([f(minus_half_w.clone()), f(format!("-({depth}) / 2")), f(half_w.clone()), f(format!("{depth} / 2"))], up(-30.0), f(mounting.clone()), &metal),
                block(
                    [f(format!("{minus_half_w} + 15")), f(format!("-({depth}) / 2 + 15")), f(format!("{half_w} - 15")), f(format!("{depth} / 2 - 15"))],
                    up(-35.0),
                    up(-30.0),
                    &glass
                )
            ]
        }),
    ));

    // An outlet and a switch: a 100 mm plate on the wall, centred on the height its type says, a socket cut into the one and a
    // rocker on the other.
    let plate = block([n(-50.0), n(-12.0), n(50.0), n(0.0)], up(-50.0), up(50.0), &plaster);
    let socket = void(json!({"plane": "xz", "circle": {"centre": [0, mounting.clone()], "radius": 25}, "from": -12, "to": -6}));
    out.push((
        w(msg!("Outlet")),
        json!({
            "category": "outlet",
            "parameters": [size(&mounting, 300.0), load(&load_name, 100.0)],
            "types": {"Low 300": {}, "Medium 1100": {&mounting: 1100}, "High 2100": {&mounting: 2100}},
            "connectors": [power(f(load_name.clone()), 0.8, "receptacle")],
            "room_calculation_point": room_point(f(mounting.clone())),
            "forms": [plate.clone(), socket.clone()]
        }),
    ));
    // A three-phase outlet, 220 V between phases: each phase may draw its own load, as its type says.
    let phases = [format!("{load_name} L1"), format!("{load_name} L2"), format!("{load_name} L3")];
    out.push((
        w(msg!("Three-Phase Outlet")),
        json!({
            "category": "outlet",
            "parameters": [size(&mounting, 1100.0), load(&phases[0], 2000.0), load(&phases[1], 2000.0), load(&phases[2], 2000.0)],
            "types": {"Balanced 1100": {}, "Unbalanced 1100": {&phases[0]: 3000, &phases[1]: 2000, &phases[2]: 1000}},
            "connectors": [{
                "kind": "power", "system": "power-unbalanced", "poles": 3, "voltage": 220, "power_factor": 0.8,
                "load_va": phases.iter().map(|p| f(p.clone())).collect::<Vec<_>>(), "classification": "receptacle"
            }],
            "room_calculation_point": room_point(f(mounting.clone())),
            "forms": [plate.clone(), socket]
        }),
    ));
    out.push((
        w(msg!("Switch")),
        json!({
            "category": "switch",
            "parameters": [size(&mounting, 1100.0)],
            "types": {"Medium 1100": {}, "Low 300": {&mounting: 300}},
            "connectors": [{"kind": "switch", "system": "switch", "classification": "switching"}],
            "room_calculation_point": room_point(f(mounting.clone())),
            "forms": [plate, block([n(-12.0), n(-18.0), n(12.0), n(-12.0)], up(-30.0), up(30.0), &plaster)]
        }),
    ));
    out
}

/// Lightning protection (NBR 5419): an air terminal, an earthing electrode and an inspection box. A terminal stands on its base; a
/// rod and an inspection box go down from the level they are placed on, which is where the ground is.
fn lightning(language: Language) -> Vec<(String, Value)> {
    let w = |s: &str| language.word(s).to_string();
    let (height, diameter, mat, metal, concrete) = (w("Height"), w("Diameter"), w("Material"), w("Metal"), w("Concrete"));
    let n = |x: f64| json!(x);
    // Types named by one size each, that parameter set to it.
    let sizes = |name: &str, items: &[(&str, f64)]| -> Value {
        items.iter().map(|(k, v)| (k.to_string(), json!({name: v}))).collect::<serde_json::Map<String, Value>>().into()
    };
    vec![
        // A Franklin air terminal: a rod on a round base, as tall as `Height`.
        (
            w(msg!("Air Terminal")),
            json!({
                "category": "airterminal",
                "parameters": [size(&height, 500.0), size(&diameter, 10.0), material(&mat, &metal)],
                "types": sizes(&height, &[("500", 500.0), ("1000", 1000.0), ("2000", 2000.0)]),
                "forms": [
                    post(n(0.0), n(0.0), n(60.0), n(0.0), n(15.0), &mat),
                    post(n(0.0), n(0.0), f(format!("{diameter} / 2")), n(15.0), f(height.clone()), &mat)
                ]
            }),
        ),
        // An earthing electrode: a rod driven into the ground, its head at the level.
        (
            w(msg!("Earthing Electrode")),
            json!({
                "category": "earthing",
                "parameters": [size(&height, 2400.0), size(&diameter, 16.0), material(&mat, &metal)],
                "types": sizes(&height, &[("2400", 2400.0), ("3000", 3000.0)]),
                "forms": [post(n(0.0), n(0.0), f(format!("{diameter} / 2")), f(format!("-({height})")), n(0.0), &mat)]
            }),
        ),
        // An inspection box: a round box in the ground, open at the top, its rim flush with the level.
        (
            w(msg!("Inspection Box")),
            json!({
                "category": "inspectionbox",
                "parameters": [size(&diameter, 300.0), size(&height, 300.0), material(&mat, &concrete)],
                "types": sizes(&diameter, &[("300", 300.0), ("250", 250.0)]),
                "forms": [
                    post(n(0.0), n(0.0), f(format!("{diameter} / 2")), f(format!("-({height})")), n(0.0), &mat),
                    void(post(n(0.0), n(0.0), f(format!("{diameter} / 2 - 20")), f(format!("-({height}) + 20")), n(0.0), ""))
                ]
            }),
        ),
    ]
}

/// Data and voice (NBR 14565): outlets, a patch panel and a rack. A wall device stands as an electrical one does, its back on its
/// x axis, at the height its type says, here its bottom.
fn telecom(language: Language) -> Vec<(String, Value)> {
    let w = |s: &str| language.word(s).to_string();
    let (width, depth, height, mounting) = (w("Width"), w("Depth"), w("Height"), w("Mounting Height"));
    let (mat, metal, plaster) = (w("Material"), w("Metal"), w("Plaster"));
    let n = |x: f64| json!(x);
    // The mounting height, and `d` mm over it.
    let up = |d: f64| f(format!("{mounting} + ({d})"));
    let (half_w, minus_half_w) = (format!("{width} / 2"), format!("-({width}) / 2"));
    // A wall plate with a jack opening cut into it for each of `ports`.
    let plate = |ports: usize| {
        let mut forms = vec![block([n(-42.0), n(-12.0), n(42.0), n(0.0)], f(mounting.clone()), up(85.0), &plaster)];
        for k in 0..ports {
            let x = (k as f64 - (ports as f64 - 1.0) / 2.0) * 28.0;
            forms.push(void(block([n(x - 8.0), n(-12.0), n(x + 8.0), n(-5.0)], up(30.0), up(55.0), "")));
        }
        forms
    };
    vec![
        (
            w(msg!("Data Outlet")),
            json!({
                "category": "dataoutlet",
                "parameters": [size(&mounting, 300.0)],
                "types": {"Low 300": {}, "Medium 1100": {&mounting: 1100}},
                "room_calculation_point": room_point(up(42.5)),
                "forms": plate(2)
            }),
        ),
        (
            w(msg!("Voice Outlet")),
            json!({
                "category": "voiceoutlet",
                "parameters": [size(&mounting, 300.0)],
                "types": {"Low 300": {}, "Medium 1100": {&mounting: 1100}},
                "room_calculation_point": room_point(up(42.5)),
                "forms": plate(1)
            }),
        ),
        // A patch panel, 19 inches wide and one unit high, on the wall.
        (
            w(msg!("Patch Panel")),
            json!({
                "category": "patchpanel",
                "parameters": [size(&mounting, 1500.0), material(&mat, &metal)],
                "types": {"24 ports": {}, "48 ports": {}},
                "room_calculation_point": room_point(up(22.0)),
                "forms": [block([n(-241.5), n(-50.0), n(241.5), n(0.0)], f(mounting.clone()), up(44.0), &mat)]
            }),
        ),
        // A floor rack, 19 inches: its frame and its front door.
        (
            w("Rack"),
            json!({
                "category": "rack",
                "parameters": [size(&width, 600.0), size(&depth, 1000.0), size(&height, 2000.0), material(&mat, &metal)],
                "types": {"600 x 1000": {}, "800 x 1000": {&width: 800}, "600 x 800": {&depth: 800}},
                "forms": [
                    block([f(minus_half_w.clone()), f(format!("-({depth})")), f(half_w.clone()), n(0.0)], n(0.0), f(height.clone()), &mat),
                    block(
                        [f(format!("{minus_half_w} + 20")), f(format!("-({depth}) - 25")), f(format!("{half_w} - 20")), f(format!("-({depth})"))],
                        n(60.0),
                        f(format!("{height} - 40")),
                        &plaster
                    )
                ]
            }),
        ),
    ]
}

/// The duct fittings' and hangers' families, by their English names, and the parameters the commands set on them
/// (`commands/hvac.rs`, [`crate::hangers`]).
pub const RECT_ELBOW: &str = msg!("Rectangular Duct Elbow");
pub const ROUND_ELBOW: &str = msg!("Round Duct Elbow");
pub const RECT_TEE: &str = msg!("Rectangular Duct Tee");
pub const ROUND_TEE: &str = msg!("Round Duct Tee");
pub const RECT_TRANSITION: &str = msg!("Rectangular Duct Transition");
pub const ROUND_TRANSITION: &str = msg!("Round Duct Transition");
pub const RECT_ROUND: &str = msg!("Rectangular to Round Duct Transition");
pub const TRAPEZE: &str = msg!("Trapeze Hanger");
pub const CLEVIS: &str = msg!("Clevis Hanger");
pub const ROD: &str = msg!("Rod Hanger");
pub const ANGLE: &str = msg!("Angle");
pub const RADIUS: &str = msg!("Radius");
pub const LENGTH: &str = msg!("Length");
pub const COLLAR: &str = msg!("Collar");
pub const DIAMETER: &str = msg!("Diameter");
pub const BRANCH_WIDTH: &str = msg!("Branch Width");
pub const BRANCH_HEIGHT: &str = msg!("Branch Height");
pub const BRANCH_DIAMETER: &str = msg!("Branch Diameter");
pub const WIDTH_2: &str = msg!("End Width");
pub const HEIGHT_2: &str = msg!("End Height");
pub const DIAMETER_2: &str = msg!("End Diameter");
pub const OFFSET_Y: &str = msg!("Side Offset");
pub const OFFSET_Z: &str = msg!("Rise");
/// The system a fitting or an air terminal is of, as a run's: schedules group by it and IFC assigns it.
pub const SYSTEM: &str = msg!("System");
/// What a unit cools by, W, and the air a unit or an air terminal moves, m³/h.
pub const COOLING_CAPACITY: &str = msg!("Cooling Capacity");
pub const AIRFLOW: &str = msg!("Airflow");

/// `p` as an instance parameter: each component its own.
fn instance(mut p: Value) -> Value {
    if let Some(o) = p.as_object_mut() {
        o.insert("instance".into(), json!(true));
    }
    p
}

/// A parameter of `kind` (`power`, W; `airflow`, m³/h; `angle`; `yesno`; `text`).
fn of_kind(name: &str, kind: &str, value: Value) -> Value {
    json!({"name": name, "kind": kind, "value": value})
}

/// A duct connector of `domain` (none: a fitting's, which takes its duct's), rectangular with a `height`, else round.
fn duct(domain: Option<&str>, flow: &str, at: [Value; 3], direction: [Value; 3], size: Value, height: Option<Value>) -> Value {
    let mut c = json!({"kind": "duct", "flow": flow, "at": at, "direction": direction, "size": size});
    if let Some(o) = c.as_object_mut() {
        if let Some(d) = domain {
            o.insert("domain".into(), json!(d));
        }
        if let Some(h) = height {
            o.insert("height".into(), h);
        }
    }
    c
}

/// A unit's power connector: single-phase, 220 V, its load in VA `load_va`.
fn unit_power(load_va: &str) -> Value {
    json!({
        "kind": "power", "system": "power-balanced", "poles": 2, "voltage": 220, "load_va": load_va, "power_factor": 0.9,
        "classification": "hvac"
    })
}

/// Air conditioning: a split system's indoor units (on a wall, in a ceiling) and its outdoor one, a ducted fan coil, and the air
/// terminals. A wall unit stands as the wall devices do, its back on its x axis; what goes in a ceiling is work plane-based, its
/// face at z = 0 on the ceiling's underside and its body over it. Their refrigerant, condensate, duct and power connectors are
/// where the lines leave them. The capacities and airflows are examples to edit, not a maker's.
fn air_conditioning(language: Language) -> Vec<(String, Value)> {
    let w = |s: &str| language.word(s).to_string();
    let (width, depth, height, diameter) = (w("Width"), w("Depth"), w("Height"), w("Diameter"));
    let (mat, metal, plaster) = (w("Material"), w("Metal"), w("Plaster"));
    let (capacity, airflow, system, load_name) = (w(COOLING_CAPACITY), w(AIRFLOW), w(SYSTEM), w("Load"));
    let n = |x: f64| json!(x);
    let half = |e: &str| f(format!("{e} / 2"));
    let neg_half = |e: &str| f(format!("-({e}) / 2"));
    let dn = |liquid: f64, gas: f64, at: [Value; 3], beside: [Value; 3], way: [f64; 3]| {
        [pipe("refrigerant", "in", at, way, liquid), pipe("refrigerant", "out", beside, way, gas)]
    };
    let unit = |cap: f64, flow: f64, va: f64| -> Vec<Value> {
        vec![
            of_kind(&capacity, "power", n(cap)),
            of_kind(&airflow, "airflow", n(flow)),
            load(&load_name, va),
            instance(of_kind(&system, "text", json!(""))),
        ]
    };
    let params = |own: Vec<Value>, more: Vec<Value>| -> Vec<Value> { own.into_iter().chain(more).collect() };
    let mut out = Vec::new();

    // A wall unit: its body, the air outlet cut along its foot and the vane in it.
    let [liquid, gas] = dn(
        6.35,
        9.52,
        [f(format!("{width} / 2 - 60")), n(0.0), n(60.0)],
        [f(format!("{width} / 2 - 100")), n(0.0), n(60.0)],
        [0.0, 1.0, 0.0],
    );
    out.push((
        w(msg!("Wall Split Indoor Unit")),
        json!({
            "category": "mechanicalequipment", "kind": "indoor_unit", "default_elevation": 2200,
            "parameters": params(vec![size(&width, 800.0), size(&height, 290.0), size(&depth, 220.0), material(&mat, &plaster)], unit(2500.0, 550.0, 40.0)),
            "types": {
                "2.5 kW": {},
                "3.5 kW": {&width: 850, &capacity: 3500, &airflow: 650},
                "5.0 kW": {&width: 1000, &height: 320, &capacity: 5000, &airflow: 900, &load_name: 60}
            },
            "room_calculation_point": room_point(half(&height)),
            "forms": [
                block([neg_half(&width), f(format!("-({depth})")), half(&width), n(0.0)], n(0.0), f(height.clone()), &mat),
                void(block([f(format!("-({width}) / 2 + 40")), f(format!("-({depth}) - 1")), f(format!("{width} / 2 - 40")), f(format!("-({depth}) + 90"))], n(-1.0), n(45.0), "")),
                block([f(format!("-({width}) / 2 + 40")), f(format!("-({depth}) + 10")), f(format!("{width} / 2 - 40")), f(format!("-({depth}) + 80"))], n(12.0), n(20.0), &mat)
            ],
            "connectors": [liquid, gas, pipe("condensate", "out", [f(format!("{width} / 2 - 140")), n(0.0), n(30.0)], [0.0, 1.0, 0.0], 25.0), unit_power(&load_name)]
        }),
    ));

    // A four-way cassette: its body over the ceiling, its panel under it, the grille in the middle and the four outlets round it.
    let panel = msg!("Panel Width");
    let panel = w(panel);
    let outlet = |x0: String, y0: String, x1: String, y1: String| void(block([f(x0), f(y0), f(x1), f(y1)], n(-31.0), n(-10.0), ""));
    let (p, q) = (format!("{panel} / 2"), format!("{panel} / 2 - 160"));
    let [liquid, gas] = dn(9.52, 15.88, [half(&width), n(80.0), n(160.0)], [half(&width), n(140.0), n(160.0)], [1.0, 0.0, 0.0]);
    out.push((
        w(msg!("Cassette Indoor Unit")),
        json!({
            "category": "mechanicalequipment", "kind": "indoor_unit", "work_plane_based": true, "default_elevation": 2700,
            "parameters": params(vec![size(&width, 840.0), size(&panel, 950.0), size(&height, 240.0), material(&mat, &plaster)], unit(7100.0, 1200.0, 90.0)),
            "types": {"7.1 kW": {}, "10.0 kW": {&height: 290, &capacity: 10000, &airflow: 1700, &load_name: 130}},
            "room_calculation_point": [0, 0, -150],
            "forms": [
                block([neg_half(&width), neg_half(&width), half(&width), half(&width)], n(0.0), f(height.clone()), &metal),
                block([neg_half(&panel), neg_half(&panel), half(&panel), half(&panel)], n(-30.0), n(0.0), &mat),
                outlet(format!("-({q})"), format!("{p} - 110"), q.clone(), format!("{p} - 50")),
                outlet(format!("-({q})"), format!("-({p}) + 50"), q.clone(), format!("-({p}) + 110")),
                outlet(format!("{p} - 110"), format!("-({q})"), format!("{p} - 50"), q.clone()),
                outlet(format!("-({p}) + 50"), format!("-({q})"), format!("-({p}) + 110"), q.clone()),
                void(block([n(-230.0), n(-230.0), n(230.0), n(230.0)], n(-31.0), n(-12.0), ""))
            ],
            "connectors": [liquid, gas, pipe("condensate", "out", [half(&width), n(-120.0), n(200.0)], [1.0, 0.0, 0.0], 25.0), unit_power(&load_name)]
        }),
    ));

    // An outdoor unit on its feet: its body, and the fan's ring and boss in its front.
    let fan = |r: Value, from: Value, to: Value| json!({"plane": "xz", "circle": {"centre": [f(format!("-({width}) * 0.12")), f(format!("40 + ({height}) / 2"))], "radius": r}, "from": from, "to": to, "material": mat});
    let foot =
        |x: &str| block([f(format!("{x} - 30")), f(format!("-({depth}) - 20")), f(format!("{x} + 30")), n(20.0)], n(0.0), n(40.0), &metal);
    let [liquid, gas] = dn(9.52, 15.88, [half(&width), n(-60.0), n(160.0)], [half(&width), n(-60.0), n(100.0)], [1.0, 0.0, 0.0]);
    let front = |d: f64| f(format!("-({depth}) + {d}"));
    out.push((
        w(msg!("Outdoor Unit")),
        json!({
            "category": "mechanicalequipment", "kind": "outdoor_unit",
            "parameters": params(vec![size(&width, 850.0), size(&height, 700.0), size(&depth, 320.0), material(&mat, &metal)], unit(5000.0, 2400.0, 1600.0)),
            "types": {
                "5.0 kW": {},
                "7.1 kW": {&width: 950, &height: 840, &depth: 340, &capacity: 7100, &airflow: 3300, &load_name: 2300},
                "10.0 kW": {&width: 950, &height: 1300, &depth: 340, &capacity: 10000, &airflow: 6000, &load_name: 3200}
            },
            "forms": [
                block([neg_half(&width), f(format!("-({depth})")), half(&width), n(0.0)], n(40.0), f(format!("{height} + 40")), &mat),
                void(fan(f(format!("({height}) * 0.36")), front(-1.0), front(50.0))),
                fan(f(format!("({height}) * 0.08")), front(10.0), front(50.0)),
                foot(&format!("(-({width}) / 2 + 120)")),
                foot(&format!("({width} / 2 - 120)"))
            ],
            "connectors": [liquid, gas, unit_power(&load_name)]
        }),
    ));

    // A ducted fan coil over a ceiling: its body, its drain pan, and a collar for the duct at each end: supply in front, return behind.
    let collar = |y0: Value, y1: Value| {
        block([f(format!("-({width}) / 2 + 50")), y0, f(format!("{width} / 2 - 50")), y1], n(35.0), f(format!("{height} - 25")), &mat)
    };
    let mouth = || (f(format!("{width} - 100")), Some(f(format!("{height} - 60"))), f(format!("({height} + 10) / 2")));
    let ((sw, sh, sz), (rw, rh, rz)) = (mouth(), mouth());
    let [liquid, gas] = dn(9.52, 15.88, [half(&width), n(60.0), n(120.0)], [half(&width), n(120.0), n(120.0)], [1.0, 0.0, 0.0]);
    out.push((
        w(msg!("Ducted Fan Coil")),
        json!({
            "category": "mechanicalequipment", "kind": "fan_coil", "default_elevation": 2700,
            "parameters": params(vec![size(&width, 900.0), size(&depth, 700.0), size(&height, 260.0), material(&mat, &metal)], unit(7100.0, 1200.0, 200.0)),
            "types": {"7.1 kW": {}, "10.5 kW": {&width: 1200, &capacity: 10500, &airflow: 1800, &load_name: 300}},
            "forms": [
                block([neg_half(&width), neg_half(&depth), half(&width), half(&depth)], n(10.0), f(height.clone()), &mat),
                block([f(format!("-({width}) / 2 + 20")), n(0.0), f(format!("{width} / 2 - 20")), f(format!("{depth} / 2 - 20"))], n(0.0), n(10.0), &mat),
                collar(f(format!("-({depth}) / 2 - 50")), neg_half(&depth)),
                collar(half(&depth), f(format!("{depth} / 2 + 50")))
            ],
            "connectors": [
                duct(Some("supply"), "out", [n(0.0), f(format!("-({depth}) / 2 - 50")), sz], [n(0.0), n(-1.0), n(0.0)], sw, sh),
                duct(Some("return"), "in", [n(0.0), f(format!("{depth} / 2 + 50")), rz], [n(0.0), n(1.0), n(0.0)], rw, rh),
                liquid, gas,
                pipe("condensate", "out", [half(&width), n(200.0), n(20.0)], [1.0, 0.0, 0.0], 25.0),
                unit_power(&load_name)
            ]
        }),
    ));

    // A square supply diffuser: its face under the ceiling, cut into rings, and the round neck its duct drops to.
    let ring = |inset: f64| {
        let e = |sign: &str, d: f64| f(format!("{sign}({width}) / 2 {} {d}", if sign.is_empty() { "-" } else { "+" }));
        void(json!({
            "profile": [[e("-", inset), e("-", inset)], [e("", inset), e("-", inset)], [e("", inset), e("", inset)], [e("-", inset), e("", inset)]],
            "from": -9, "to": -3
        }))
    };
    let square = |inset: f64, z0: f64, z1: f64| {
        block(
            [
                f(format!("-({width}) / 2 + {inset}")),
                f(format!("-({width}) / 2 + {inset}")),
                f(format!("{width} / 2 - {inset}")),
                f(format!("{width} / 2 - {inset}")),
            ],
            n(z0),
            n(z1),
            &mat,
        )
    };
    let air =
        |flow: f64, name: &str| vec![instance(of_kind(&airflow, "airflow", n(flow))), instance(of_kind(&system, "text", json!(w(name))))];
    out.push((
        w(msg!("Supply Air Diffuser")),
        json!({
            "category": "diffuser", "kind": "diffuser", "work_plane_based": true, "default_elevation": 2700,
            "parameters": params(vec![size(&width, 450.0), size(&diameter, 200.0), material(&mat, &metal)], air(300.0, msg!("Supply Air"))),
            "types": {"450 x 450": {}, "600 x 600": {&width: 600, &diameter: 250}},
            "room_calculation_point": [0, 0, -150],
            // Its face, then rings in it: each a cut, and the plate left standing inside it.
            "forms": [
                square(0.0, -8.0, 0.0), ring(35.0), square(65.0, -8.0, 0.0), ring(95.0), square(125.0, -8.0, 0.0),
                post(n(0.0), n(0.0), half(&diameter), n(0.0), n(150.0), &mat)
            ],
            "connectors": [duct(Some("supply"), "in", [n(0.0), n(0.0), n(150.0)], [n(0.0), n(0.0), n(1.0)], f(diameter.clone()), None)]
        }),
    ));

    // A return grille: a frame, its slats, and a plenum over it with the duct leaving at its top.
    let slats = (0..5).map(|k| {
        let at = format!("-({depth}) / 2 + 30 + ({depth} - 60) * {}", (f64::from(k) + 0.5) / 5.0);
        block(
            [f(format!("-({width}) / 2 + 30")), f(format!("{at} - 6")), f(format!("{width} / 2 - 30")), f(format!("{at} + 6"))],
            n(-8.0),
            n(-2.0),
            &mat,
        )
    });
    let mut forms = vec![
        block([neg_half(&width), neg_half(&depth), half(&width), half(&depth)], n(-8.0), n(0.0), &mat),
        void(block(
            [
                f(format!("-({width}) / 2 + 30")),
                f(format!("-({depth}) / 2 + 30")),
                f(format!("{width} / 2 - 30")),
                f(format!("{depth} / 2 - 30")),
            ],
            n(-9.0),
            n(-2.0),
            "",
        )),
    ];
    forms.extend(slats);
    forms.push(block(
        [
            f(format!("-({width}) / 2 + 25")),
            f(format!("-({depth}) / 2 + 25")),
            f(format!("{width} / 2 - 25")),
            f(format!("{depth} / 2 - 25")),
        ],
        n(0.0),
        n(100.0),
        &mat,
    ));
    out.push((
        w(msg!("Return Air Grille")),
        json!({
            "category": "diffuser", "kind": "grille", "work_plane_based": true, "default_elevation": 2700,
            "parameters": params(vec![size(&width, 600.0), size(&depth, 300.0), material(&mat, &metal)], air(600.0, msg!("Return Air"))),
            "types": {"600 x 300": {}, "600 x 600": {&depth: 600}},
            "room_calculation_point": [0, 0, -150],
            "forms": forms,
            "connectors": [duct(Some("return"), "out", [n(0.0), n(0.0), n(100.0)], [n(0.0), n(0.0), n(1.0)], f(format!("{width} - 50")), Some(f(format!("{depth} - 50"))))]
        }),
    ));

    // A supply register in a wall: its frame on the wall's face, its vanes, and the neck through it.
    let bar = |k: u32| {
        let z = format!("({height}) * {}", (f64::from(k) + 0.5) / 4.0);
        block(
            [f(format!("-({width}) / 2 + 20")), n(-14.0), f(format!("{width} / 2 - 20")), n(-4.0)],
            f(format!("{z} - 3")),
            f(format!("{z} + 3")),
            &mat,
        )
    };
    out.push((
        w(msg!("Wall Supply Register")),
        json!({
            "category": "diffuser", "kind": "register", "default_elevation": 2300,
            "parameters": params(vec![size(&width, 400.0), size(&height, 200.0), size(&depth, 150.0), material(&mat, &metal)], air(400.0, msg!("Supply Air"))),
            "types": {"400 x 200": {}, "600 x 200": {&width: 600}},
            "room_calculation_point": room_point(half(&height)),
            "forms": [
                block([neg_half(&width), n(-15.0), half(&width), n(0.0)], n(0.0), f(height.clone()), &mat),
                void(block([f(format!("-({width}) / 2 + 20")), n(-16.0), f(format!("{width} / 2 - 20")), n(-3.0)], n(20.0), f(format!("{height} - 20")), "")),
                bar(0), bar(1), bar(2), bar(3),
                block([f(format!("-({width}) / 2 + 20")), n(0.0), f(format!("{width} / 2 - 20")), f(depth.clone())], n(20.0), f(format!("{height} - 20")), &mat)
            ],
            "connectors": [duct(Some("supply"), "in", [n(0.0), f(depth.clone()), half(&height)], [n(0.0), n(1.0), n(0.0)], f(format!("{width} - 40")), Some(f(format!("{height} - 40"))))]
        }),
    ));
    out
}

/// Duct fittings, their centre lines at z = 0: an elbow and a transition start at their origin and go toward +x, a tee's run is
/// along x through it and its branch toward +y. Each component holds its own sizes, which `duct_fitting` takes from the ducts.
fn ductwork(language: Language) -> Vec<(String, Value)> {
    let w = |s: &str| language.word(s).to_string();
    let (width, height, diameter, mat, metal) = (w("Width"), w("Height"), w(DIAMETER), w("Material"), w("Metal"));
    let (angle, radius, length, collar, system) = (w(ANGLE), w(RADIUS), w(LENGTH), w(COLLAR), w(SYSTEM));
    let (b_width, b_height, b_diameter) = (w(BRANCH_WIDTH), w(BRANCH_HEIGHT), w(BRANCH_DIAMETER));
    let (e_width, e_height, e_diameter, aside, rise) = (w(WIDTH_2), w(HEIGHT_2), w(DIAMETER_2), w(OFFSET_Y), w(OFFSET_Z));
    let zero = || json!(0);
    let own = |name: &str, value: f64| instance(size(name, value));
    // The corners of a section `a` across by `b` up, its middle at (`y`, `z`).
    let corners = |a: &str, b: &str, y: &str, z: &str| -> Vec<[Value; 2]> {
        [("-", "-"), ("+", "-"), ("+", "+"), ("-", "+")]
            .into_iter()
            .map(|(s, t)| [f(format!("({y}) {s} ({a}) / 2")), f(format!("({z}) {t} ({b}) / 2"))])
            .collect()
    };
    // The same as a loop of sketch lines.
    let lines = |pts: Vec<[Value; 2]>| -> Vec<Value> {
        (0..pts.len()).map(|i| json!({"start": pts[i], "end": pts[(i + 1) % pts.len()]})).collect()
    };
    let circle = |d: &str, y: &str, z: &str| vec![json!({"centre": [f(y), f(z)], "radius": f(format!("({d}) / 2"))})];
    let end = |at: [Value; 3], way: [Value; 3], a: &str, b: Option<&str>| duct(None, "both", at, way, f(a), b.map(f));
    let back = || [json!(-1), json!(0), json!(0)];
    let on = || [json!(1), json!(0), json!(0)];
    let fitting = |kind: &str, sizes: Vec<Value>, forms: Value, connectors: Value| {
        let mut parameters = sizes;
        parameters.push(material(&mat, &metal));
        parameters.push(instance(of_kind(&system, "text", json!(""))));
        json!({"category": "ductfitting", "kind": kind, "parameters": parameters, "types": {(w(msg!("Standard"))): {}}, "forms": forms, "connectors": connectors})
    };
    let (rect, round) = ((width.as_str(), Some(height.as_str())), (diameter.as_str(), None));

    // An elbow: its section turned about an upright line `Radius` to its left.
    let elbow = |form: Value, (a, b): (&str, Option<&str>), sizes: Vec<Value>| {
        let far = [f(format!("({radius}) * sin({angle})")), f(format!("({radius}) * (1 - cos({angle}))")), zero()];
        let way = [f(format!("cos({angle})")), f(format!("sin({angle})")), zero()];
        let sizes = sizes.into_iter().chain([own(&radius, 400.0), instance(of_kind(&angle, "angle", json!(90)))]).collect();
        fitting("bend", sizes, json!([form]), json!([end([zero(), zero(), zero()], back(), a, b), end(far, way, a, b)]))
    };
    let axis = json!([[radius, 0], [radius, 1]]);
    let bent = json!({"plane": "yz", "profile": corners(&width, &height, "0", "0"), "axis": axis, "from": 0, "to": angle, "material": mat});
    let bent_round = json!({"plane": "yz", "circle": {"centre": [0, 0], "radius": format!("{diameter} / 2")}, "axis": axis, "from": 0, "to": angle, "material": mat});

    // A tee: its run past the branch by a collar each way, and its branch out past the run by one.
    let straight = |plane: &str, a: &str, b: Option<&str>, from: String, to: String| match b {
        // On the xz plane x is across; on yz, y.
        Some(b) => json!({"plane": plane, "profile": corners(a, b, "0", "0"), "from": from, "to": to, "material": mat}),
        None => {
            json!({"plane": plane, "circle": {"centre": [0, 0], "radius": format!("({a}) / 2")}, "from": from, "to": to, "material": mat})
        }
    };
    let tee = |(a, b): (&str, Option<&str>), (c, d): (&str, Option<&str>), sizes: Vec<Value>| {
        let (half, leg) = (format!("({c}) / 2 + {collar}"), format!("({a}) / 2 + {collar}"));
        let sizes = sizes.into_iter().chain([own(&collar, 100.0)]).collect();
        fitting(
            "tee",
            sizes,
            json!([straight("yz", a, b, format!("-({half})"), half.clone()), straight("xz", c, d, "0".into(), leg.clone())]),
            json!([
                end([f(format!("-({half})")), zero(), zero()], back(), a, b),
                end([f(half.clone()), zero(), zero()], on(), a, b),
                end([zero(), f(leg), zero()], [json!(0), json!(1), json!(0)], c, d)
            ]),
        )
    };

    // A transition: from one section at its origin to another `Length` on, moved `Side Offset` and `Rise`.
    let transition = |base: Vec<Value>, top: Vec<Value>, (a, b): (&str, Option<&str>), (c, d): (&str, Option<&str>), sizes: Vec<Value>| {
        let sizes = sizes.into_iter().chain([own(&length, 300.0), own(&aside, 0.0), own(&rise, 0.0)]).collect();
        fitting(
            "transition",
            sizes,
            json!([{"plane": "yz", "sketch": base, "top": top, "from": 0, "to": length, "material": mat}]),
            json!([end([zero(), zero(), zero()], back(), a, b), end([f(length.clone()), f(aside.clone()), f(rise.clone())], on(), c, d)]),
        )
    };
    let (e_rect, e_round) = ((e_width.as_str(), Some(e_height.as_str())), (e_diameter.as_str(), None));
    vec![
        (w(RECT_ELBOW), elbow(bent, rect, vec![own(&width, 400.0), own(&height, 300.0)])),
        (w(ROUND_ELBOW), elbow(bent_round, round, vec![own(&diameter, 300.0)])),
        (
            w(RECT_TEE),
            tee(
                rect,
                (&b_width, Some(&b_height)),
                vec![own(&width, 400.0), own(&height, 300.0), own(&b_width, 300.0), own(&b_height, 200.0)],
            ),
        ),
        (w(ROUND_TEE), tee(round, (&b_diameter, None), vec![own(&diameter, 300.0), own(&b_diameter, 200.0)])),
        (
            w(RECT_TRANSITION),
            transition(
                lines(corners(&width, &height, "0", "0")),
                lines(corners(&e_width, &e_height, &aside, &rise)),
                rect,
                e_rect,
                vec![own(&width, 600.0), own(&height, 400.0), own(&e_width, 400.0), own(&e_height, 300.0)],
            ),
        ),
        (
            w(ROUND_TRANSITION),
            transition(
                circle(&diameter, "0", "0"),
                circle(&e_diameter, &aside, &rise),
                round,
                e_round,
                vec![own(&diameter, 300.0), own(&e_diameter, 200.0)],
            ),
        ),
        (
            w(RECT_ROUND),
            transition(
                lines(corners(&width, &height, "0", "0")),
                circle(&diameter, &aside, &rise),
                rect,
                round,
                vec![own(&width, 400.0), own(&height, 300.0), own(&diameter, 300.0)],
            ),
        ),
    ]
}

/// Hangers, their rods going up from z = 0 by `Rod Length` to the structure, which [`crate::hangers`] works out with the size of
/// what they hold: a trapeze's bar under it, its rods either side; a clevis round it, its rod from its top; a rod alone.
fn hangers(language: Language) -> Vec<(String, Value)> {
    let w = |s: &str| language.word(s).to_string();
    let (width, height, mat, metal) = (w("Width"), w("Height"), w("Material"), w("Metal"));
    let (rod, diameter, supported) = (w(crate::hangers::ROD_LENGTH), w(msg!("Rod Diameter")), w(crate::hangers::SUPPORTED));
    let n = |x: f64| json!(x);
    let stem = |y: Value, z0: Value| post(n(0.0), y, f(format!("{diameter} / 2")), z0, f(rod.clone()), &mat);
    let family = |kind: &str, sized: bool, forms: Value| {
        let mut parameters = vec![
            instance(size(&rod, 500.0)),
            instance(of_kind(&supported, "yesno", json!(false))),
            size(&diameter, 10.0),
            material(&mat, &metal),
        ];
        if sized {
            parameters.extend([instance(size(&width, 200.0)), instance(size(&height, 200.0))]);
        }
        json!({"category": "hanger", "kind": kind, "parameters": parameters, "types": {"M8": {&diameter: 8}, "M10": {}}, "forms": forms})
    };
    // A rod's place beside what the trapeze holds, and the end of its bar past it.
    let (beside, over) = (format!("({width}) / 2 + 30"), format!("({width}) / 2 + 60"));
    vec![
        (
            w(TRAPEZE),
            family(
                "trapeze",
                true,
                json!([
                    block([n(-20.0), f(format!("-({over})")), n(20.0), f(over.clone())], n(-40.0), n(0.0), &mat),
                    stem(f(beside.clone()), n(-50.0)),
                    stem(f(format!("-({beside})")), n(-50.0))
                ]),
            ),
        ),
        (
            w(CLEVIS),
            family(
                "clevis",
                true,
                json!([
                    // A strap round it: a disc 4 mm larger, less what it holds.
                    {"plane": "yz", "circle": {"centre": [0, format!("-({height}) / 2")], "radius": format!("({height}) / 2 + 4")}, "from": -12, "to": 12, "material": mat},
                    {"plane": "yz", "circle": {"centre": [0, format!("-({height}) / 2")], "radius": format!("({height}) / 2")}, "from": -13, "to": 13, "void": true},
                    stem(n(0.0), n(0.0))
                ]),
            ),
        ),
        (w(ROD), family("rod", false, json!([stem(n(0.0), n(0.0))]))),
    ]
}
