//! Air conditioning through the commands every front end drives: equipment and air terminals, duct fittings, sloped pipes,
//! hangers, and what schedules, the network, a saved file and IFC make of them.

use serde_json::{Value, json};

use crate::engine::Session;
use crate::family::{Category, ConnectorKind};
use crate::geom::P2;
use crate::model::Element;
use crate::view3d::{P3, dot, sub};

fn run(s: &mut Session, id: &str, p: Value) -> Value {
    s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}

fn refused(s: &mut Session, id: &str, p: Value, says: &str) {
    let before = s.model.to_json().unwrap();
    let e = s.execute(id, &p).expect_err(&format!("{id} {p} is refused"));
    assert!(e.contains(says), "{id} {p}: `{e}` doesn't say `{says}`");
    assert_eq!(s.model.to_json().unwrap(), before, "a refused {id} leaves the model");
}

fn id(v: &Value) -> u64 {
    v["id"].as_u64().or_else(|| v["ids"][0].as_u64()).unwrap_or_else(|| panic!("no id in {v}"))
}

fn duct(s: &mut Session, points: Value, more: Value) -> u64 {
    let mut p = json!({"points": points, "offset": 2700});
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    id(&run(s, "duct", p))
}

fn round(s: &mut Session, diameter: f64) -> String {
    let name = format!("R{diameter}");
    run(s, "type", json!({"category": "duct", "name": name, "width": diameter, "round": true}));
    name
}

fn rect(s: &mut Session, w: f64, h: f64) -> String {
    let name = format!("{w} x {h}");
    run(s, "type", json!({"category": "duct", "name": name, "width": w, "depth": h, "round": false}));
    name
}

/// The duct connectors of component `c`, where they are and the way they face.
fn mouths(s: &Session, c: u64) -> Vec<(P3, P3, f64, Option<f64>)> {
    let Some(Element::Component(cp)) = s.model.elements.get(c) else { panic!("{c} isn't a component") };
    let f = &s.model.families[&cp.family];
    let place = s.model.component_placement(cp);
    f.connector_values(&cp.type_name, &cp.params)
        .unwrap()
        .into_iter()
        .filter(|k| k.kind == ConnectorKind::Duct)
        .map(|k| {
            let at = k.at.unwrap();
            let far: P3 = std::array::from_fn(|i| at[i] + k.direction.unwrap()[i]);
            let (a, b) = (place.place(at), place.place(far));
            (a, sub(b, a), k.size.unwrap(), k.height)
        })
        .collect()
}

/// Whether each of `c`'s mouths has an end of a duct of its size in line with it, and `network` joins them with no warning.
fn joined(s: &mut Session, c: u64, ducts: &[u64]) {
    let mouths = mouths(s, c);
    assert_eq!(mouths.len(), ducts.len());
    for (at, way, size, height) in mouths {
        let met = ducts.iter().any(|d| {
            let g = s.model.run_geom(s.model.elements.get(*d).unwrap()).unwrap();
            [(g.a, g.b), (g.b, g.a)].into_iter().any(|(end, other)| {
                let gap = sub(end, at);
                let on = sub(other, end);
                dot(gap, gap).sqrt() < 0.01
                    && dot(on, way) / dot(on, on).sqrt() > 0.99999
                    && g.width == size
                    && height == (!g.round).then_some(g.depth)
            })
        });
        assert!(met, "no duct at {at:?} toward {way:?}, {size} x {height:?}");
    }
    let n = run(s, "network", json!({"category": "duct"}));
    assert_eq!(n["warnings"], json!([]), "{n}");
    let group = n["groups"].as_array().unwrap().iter().find(|g| g["elements"].as_array().unwrap().contains(&json!(c))).unwrap();
    assert!(ducts.iter().all(|d| group["elements"].as_array().unwrap().contains(&json!(d))), "{group}");
}

#[test]
fn an_elbow_joins_two_ducts_at_any_angle_and_trims_them() {
    let mut s = Session::new();
    let (r, w) = (round(&mut s, 250.0), rect(&mut s, 400.0, 200.0));
    for (k, (t, to)) in
        [(&r, [4000, 3000]), (&w, [4000, 3000]), (&w, [4000, -3000]), (&r, [7000, 2000]), (&w, [2000, -3000]), (&r, [2500, 900])]
            .into_iter()
            .enumerate()
    {
        let y = 10000 * k as i64;
        // Drawn toward the corner and away from it, and both toward it.
        for flip in [false, true] {
            let corner = json!([4000, y]);
            let far = json!([to[0], to[1] + y]);
            let a = duct(&mut s, json!([[0, y], corner]), json!({"type": t, "system": "Supply Air"}));
            let b =
                duct(&mut s, if flip { json!([far, corner]) } else { json!([corner, far]) }, json!({"type": t, "system": "Supply Air"}));
            let steps = s.model.elements.len();
            let made = run(&mut s, "duct_fitting", json!({"ids": [a, b]}));
            assert_eq!(made["kind"], "bend", "{t} {to:?}");
            let c = id(&made);
            assert_eq!(s.model.elements.len(), steps + 1);
            joined(&mut s, c, &[a, b]);
            let Some(Element::Component(cp)) = s.model.elements.get(c) else { panic!() };
            assert_eq!(s.model.component_system(cp), Some("Supply Air"));
            assert_eq!(s.model.families[&cp.family].category, Category::DuctFitting);
            // One step undoes the fitting and both trims.
            run(&mut s, "undo", json!({}));
            assert_eq!(s.model.elements.len(), steps);
            let g = s.model.run_geom(s.model.elements.get(a).unwrap()).unwrap();
            assert_eq!(g.b[0], 4000.0);
            run(&mut s, "delete", json!({"ids": [a, b]}));
        }
    }
}

#[test]
fn round_ducts_rise_through_an_elbow() {
    let mut s = Session::new();
    let r = round(&mut s, 200.0);
    let a = duct(&mut s, json!([[0, 0], [3000, 0]]), json!({"type": r}));
    let b = duct(&mut s, json!([[3000, 0], [3000, 0]]), json!({"type": r, "end_offset": 5000}));
    let c = id(&run(&mut s, "duct_fitting", json!({"ids": [a, b], "radius": 300})));
    joined(&mut s, c, &[a, b]);
    // And a sloped one meeting a level one, square neither to the plan nor to each other.
    let a = duct(&mut s, json!([[0, 9000], [3000, 9000]]), json!({"type": r}));
    let b = duct(&mut s, json!([[3000, 9000], [6000, 12000]]), json!({"type": r, "end_offset": 3700}));
    let c = id(&run(&mut s, "duct_fitting", json!({"ids": [a, b]})));
    joined(&mut s, c, &[a, b]);
}

#[test]
fn a_tee_parts_the_duct_it_leaves_or_joins_three() {
    let mut s = Session::new();
    let (r3, r2) = (round(&mut s, 300.0), round(&mut s, 200.0));
    let (w4, w3) = (rect(&mut s, 400.0, 300.0), rect(&mut s, 300.0, 200.0));
    for (k, (main, branch)) in [(&r3, &r2), (&w4, &w3)].into_iter().enumerate() {
        for side in [1, -1] {
            let y = 20000 * k as i64;
            let a = duct(&mut s, json!([[0, y], [8000, y]]), json!({"type": main}));
            let b = duct(&mut s, json!([[5000, y], [5000, y + 3000 * side]]), json!({"type": branch}));
            let on_left = run(&mut s, "hanger", json!({"ids": [a], "at": [[1000, y], [7000, y]]}));
            let made = run(&mut s, "duct_fitting", json!({"ids": [a, b]}));
            assert_eq!(made["kind"], "tee");
            let far = made["new_duct"].as_u64().unwrap();
            joined(&mut s, id(&made), &[a, far, b]);
            // What hung from the far piece hangs from it still, where it was.
            let h: Vec<_> = on_left["ids"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
            for (h, (host, x)) in h.into_iter().zip([(a, 1000.0), (far, 7000.0)]) {
                let Some(Element::Component(cp)) = s.model.elements.get(h) else { panic!() };
                assert_eq!(cp.hangs.unwrap().host, s.model.guid(host));
                assert_eq!(cp.at.0, x);
            }
            run(&mut s, "delete", json!({"ids": [a, far, b, id(&made)]}));
        }
        let y = 20000 * k as i64;
        let a = duct(&mut s, json!([[0, y], [4000, y]]), json!({"type": main}));
        let b = duct(&mut s, json!([[4000, y], [8000, y]]), json!({"type": main}));
        let d = duct(&mut s, json!([[4000, y + 3000], [4000, y]]), json!({"type": branch}));
        let made = run(&mut s, "duct_fitting", json!({"ids": [d, a, b]}));
        assert_eq!((made["kind"].as_str(), made.get("new_duct")), (Some("tee"), None));
        joined(&mut s, id(&made), &[a, b, d]);
        run(&mut s, "delete", json!({"ids": [a, b, d, id(&made)]}));
    }
}

#[test]
fn a_transition_takes_one_size_to_another() {
    let mut s = Session::new();
    let (r3, r2) = (round(&mut s, 300.0), round(&mut s, 200.0));
    let (w4, w3) = (rect(&mut s, 400.0, 300.0), rect(&mut s, 300.0, 200.0));
    for (k, (p, q)) in [(&r3, &r2), (&r2, &r3), (&w4, &w3), (&w4, &r3), (&r3, &w4)].into_iter().enumerate() {
        let y = 5000 * k as i64;
        for (aside, flip) in [(0, false), (0, true), (50, false)] {
            let a = duct(&mut s, json!([[0, y], [4000, y]]), json!({"type": p}));
            let far = json!([8000, y + aside]);
            let start = json!([4000, y + aside]);
            let b = duct(&mut s, if flip { json!([far, start]) } else { json!([start, far]) }, json!({"type": q}));
            let made = run(&mut s, "duct_fitting", json!({"ids": [a, b], "length": 400}));
            assert_eq!(made["kind"], "transition");
            joined(&mut s, id(&made), &[a, b]);
            run(&mut s, "delete", json!({"ids": [a, b, id(&made)]}));
        }
    }
}

#[test]
fn a_fitting_that_cannot_be_says_why() {
    let mut s = Session::new();
    let (r3, r2) = (round(&mut s, 300.0), round(&mut s, 200.0));
    let w = rect(&mut s, 400.0, 300.0);
    let a = duct(&mut s, json!([[0, 0], [4000, 0]]), json!({"type": r3}));
    let small = duct(&mut s, json!([[4000, 0], [4000, 4000]]), json!({"type": r2}));
    refused(&mut s, "duct_fitting", json!({"ids": [a, small]}), "change size");
    refused(&mut s, "duct_fitting", json!({"ids": [a]}), "2 or 3");
    let high = duct(&mut s, json!([[4000, 0], [4000, 4000]]), json!({"type": r3, "offset": 3200}));
    refused(&mut s, "duct_fitting", json!({"ids": [a, high]}), "500 mm apart");
    let short = duct(&mut s, json!([[4000, 0], [4000, -100]]), json!({"type": r3}));
    refused(&mut s, "duct_fitting", json!({"ids": [a, short]}), "too short");
    let cross = duct(&mut s, json!([[2000, -2000], [2000, 2000]]), json!({"type": r3}));
    refused(&mut s, "duct_fitting", json!({"ids": [a, cross]}), "cross");
    let skew = duct(&mut s, json!([[2000, 0], [4000, 2000]]), json!({"type": r3}));
    refused(&mut s, "duct_fitting", json!({"ids": [a, skew]}), "leaves square");
    let boxy = duct(&mut s, json!([[2000, 0], [2000, 2000]]), json!({"type": w}));
    refused(&mut s, "duct_fitting", json!({"ids": [a, boxy]}), "not one of each");
    let same = duct(&mut s, json!([[4000, 0], [8000, 0]]), json!({"type": r3}));
    refused(&mut s, "duct_fitting", json!({"ids": [a, same]}), "one size and in line");
    let other = duct(&mut s, json!([[0, 0], [0, 4000]]), json!({"type": r3, "system": "Return Air"}));
    let one = duct(&mut s, json!([[0, 0], [4000, 0]]), json!({"type": r3, "system": "Supply Air"}));
    refused(&mut s, "duct_fitting", json!({"ids": [one, other]}), "Return Air, Supply Air");
    let pipe = id(&run(&mut s, "pipe", json!({"points": [[0, 0], [0, 3000]]})));
    refused(&mut s, "duct_fitting", json!({"ids": [a, pipe]}), "isn't a duct");
}

#[test]
fn a_duct_that_meets_another_size_bare_is_warned_of() {
    let mut s = Session::new();
    let (r3, r2) = (round(&mut s, 300.0), round(&mut s, 200.0));
    duct(&mut s, json!([[0, 0], [4000, 0]]), json!({"type": r3}));
    duct(&mut s, json!([[4000, 0], [8000, 0]]), json!({"type": r2}));
    let n = run(&mut s, "network", json!({"category": "duct"}));
    assert_eq!(n["warnings"][0]["kind"], "sizes_differ", "{n}");
    assert_eq!(run(&mut s, "network", json!({}))["edges"], json!([]), "the pipe network has no ducts");
    refused(&mut s, "network", json!({"category": "cable"}), "pipe or duct");
}

#[test]
fn a_pipe_falls_by_its_slope_along_its_points() {
    let mut s = Session::new();
    let made = run(
        &mut s,
        "pipe",
        json!({"points": [[0, 0], [4000, 0], [4000, 3000]], "slope": 1, "offset": 2500, "justify": "centre", "system": "Condensate"}),
    );
    let ids: Vec<u64> = made["ids"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
    let said = |s: &mut Session, i: u64| crate::element_json(&s.model, i);
    let (a, b) = (said(&mut s, ids[0]), said(&mut s, ids[1]));
    assert_eq!([&a["start_height"], &a["end_height"], &a["slope"]], [&json!(2500.0), &json!(2460.0), &json!(1.0)], "{a}");
    assert_eq!([&b["start_height"], &b["end_height"], &b["slope"]], [&json!(2460.0), &json!(2430.0), &json!(1.0)]);
    let t = run(&mut s, "schedule", json!({"category": "pipe", "fields": ["System", "Start Height", "End Height", "Slope (%)"]}));
    assert_eq!(t["rows"].as_array().unwrap().len(), 2, "{t}");
    assert_eq!(t["rows"][0][0], "Condensate");
    refused(&mut s, "pipe", json!({"points": [[0, 0], [1000, 0]], "slope": 1, "end_offset": 0}), "not both");
    refused(&mut s, "pipe", json!({"points": [[0, 0], [1000, 0]], "slope": 101}), "percent");
    refused(&mut s, "pipe", json!({"points": [[0, 0], [0, 0]], "slope": 1}), "upright");
}

/// A room with a slab over it, its underside at 3000 - its thickness, and a duct in it at 2700 to its top.
fn under_slab(s: &mut Session) -> (u64, f64) {
    let slab = id(&run(s, "floor", json!({"boundary": [[-1000, -1000], [9000, -1000], [9000, 5000], [-1000, 5000]], "offset": 4000})));
    let under = 4000.0 - s.model.slab_thickness_for_test(slab);
    (slab, under)
}

impl crate::model::Model {
    fn slab_thickness_for_test(&self, id: u64) -> f64 {
        let Some(e) = self.elements.get(id) else { panic!() };
        let (_, under, top) = self.slab_pieces(e).remove(0);
        top.z - under.z
    }
}

fn hanger(s: &Session, id: u64) -> crate::model::Component {
    let Some(Element::Component(c)) = s.model.elements.get(id) else { panic!("no hanger {id}") };
    c.clone()
}

#[test]
fn a_hangers_rod_reaches_the_lowest_structure_over_it() {
    let mut s = Session::new();
    let (slab, under) = under_slab(&mut s);
    let w = rect(&mut s, 400.0, 200.0);
    let d = duct(&mut s, json!([[0, 0], [8000, 0]]), json!({"type": w, "justify": "top"}));
    let made = run(&mut s, "hanger", json!({"ids": [d], "spacing": 3000}));
    let ids: Vec<u64> = made["ids"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
    assert_eq!(ids.len(), 3, "8 m in stretches of up to 3 m");
    assert!(made.get("warnings").is_none(), "{made}");
    // A trapeze takes hold of the duct's underside, 200 under its top.
    let rod = under - 2500.0;
    for h in made["hangers"].as_array().unwrap() {
        assert_eq!([&h["support"], &h["rod_length"]], [&json!(slab), &json!(rod)], "{made}");
    }
    let c = hanger(&s, ids[1]);
    assert_eq!((c.at, c.offset), (crate::geom::P2(4000.0, 0.0), 2500.0));
    assert_eq!(c.params["Width"], json!(400.0));
    // Its solid reaches from its bar to the slab.
    let z = s.model.component_pieces(&c).into_iter().flat_map(|p| p.tris).flatten().map(|p| p[2]).fold(f64::MIN, f64::max);
    assert!((z - under).abs() < 0.01, "{z}");

    // A beam lower than the slab takes the one under it; deleted, the slab does again.
    let beam = id(&run(&mut s, "beam", json!({"points": [[4000, -1000], [4000, 1000]], "offset": 3500})));
    assert_eq!(s.model.hanger_support(ids[1]), Some(beam));
    assert_eq!(s.model.hanger_support(ids[0]), Some(slab));
    assert!(s.model.hanger_rod(ids[1]).unwrap() < rod);
    run(&mut s, "delete", json!({"ids": [beam]}));
    assert_eq!(s.model.hanger_rod(ids[1]), Some(rod));

    // The duct lowered, its hangers go with it, their rods longer.
    run(&mut s, "move", json!({"ids": [d], "by": [0, 500]}));
    assert_eq!(hanger(&s, ids[0]).at.1, 500.0);
    run(&mut s, "modify", json!({"id": d, "offset": 2600}));
    assert_eq!(s.model.hanger_rod(ids[0]), Some(rod + 100.0));

    // Without the slab: no rod to say, no support, and a warning that names it.
    run(&mut s, "delete", json!({"ids": [slab]}));
    let c = hanger(&s, ids[0]);
    assert_eq!((c.params.get("Rod Length"), &c.params["Supported"]), (None, &json!(false)));
    let words = s.model.hanger_warnings();
    assert_eq!(words.len(), 3);
    assert!(words[0].contains(&format!("hanger {}", ids[0])) && words[0].contains("no structure"), "{words:?}");
    run(&mut s, "undo", json!({}));
    assert_eq!(s.model.hanger_rod(ids[0]), Some(rod + 100.0));

    // And they go with their duct.
    run(&mut s, "delete", json!({"ids": [d]}));
    assert!(ids.iter().all(|i| !s.model.elements.contains_key(i)));
}

#[test]
fn an_opening_a_ceiling_and_what_is_lower_hold_no_hanger() {
    let mut s = Session::new();
    let w = rect(&mut s, 400.0, 200.0);
    let d = duct(&mut s, json!([[0, 0], [8000, 0]]), json!({"type": w}));
    run(&mut s, "ceiling", json!({"boundary": [[-1000, -1000], [9000, -1000], [9000, 1000], [-1000, 1000]], "offset": 3200}));
    run(&mut s, "floor", json!({"boundary": [[-1000, -1000], [9000, -1000], [9000, 1000], [-1000, 1000]], "offset": 0}));
    let made = run(&mut s, "hanger", json!({"ids": [d]}));
    assert_eq!(made["hangers"][0]["support"], Value::Null);
    assert_eq!(made["hangers"][0]["rod_length"], Value::Null);
    assert!(made["warnings"][0].as_str().unwrap().contains("no structure"), "{made}");
    // A slab with a hole over its middle.
    let hole = json!([[[3500, -500], [4500, -500], [4500, 500], [3500, 500]]]);
    let f = run(
        &mut s,
        "floor",
        json!({"boundary": [[-1000, -1000], [9000, -1000], [9000, 1000], [-1000, 1000]], "offset": 4000, "openings": hole}),
    );
    assert_eq!(s.model.hanger_support(id(&made)), None);
    let more = run(&mut s, "hanger", json!({"ids": [d], "at": [[2000, 100]]}));
    assert_eq!(more["hangers"][0]["support"], f["id"]);
}

#[test]
fn a_unit_hangs_by_its_corners_and_a_pipe_by_a_clevis() {
    let mut s = Session::new();
    let (_, under) = under_slab(&mut s);
    let unit = id(&run(&mut s, "component", json!({"family": "Ducted Fan Coil", "at": [4000, 2000], "angle": 30})));
    let made = run(&mut s, "hanger", json!({"ids": [unit]}));
    assert_eq!(made["ids"].as_array().unwrap().len(), 4, "{made}");
    assert!(made.get("warnings").is_none(), "{made}");
    let first = hanger(&s, id(&made));
    run(&mut s, "rotate", json!({"ids": [unit], "about": [4000, 2000], "angle": 60}));
    let turned = hanger(&s, id(&made));
    assert!(first.at.dist(turned.at) > 1.0, "the rods turn with the unit");
    refused(&mut s, "hanger", json!({"ids": [unit], "count": 2}), "a run's");
    refused(&mut s, "hanger", json!({"ids": [id(&made)]}), "a hanger itself");

    let p =
        id(&run(&mut s, "pipe", json!({"points": [[0, 0], [4000, 0]], "slope": 2, "offset": 2800, "justify": "bottom", "type": "PVC 50"})));
    let h = run(&mut s, "hanger", json!({"ids": [p], "count": 2}));
    let ids: Vec<u64> = h["ids"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
    assert_eq!(hanger(&s, ids[0]).family, "Clevis Hanger");
    let rods: Vec<f64> = ids.iter().map(|i| s.model.hanger_rod(*i).unwrap()).collect();
    // 1 m and 3 m along a fall of 20 mm a metre: from the pipe's top.
    assert!((rods[0] - (under - 2830.0)).abs() < 0.01 && (rods[1] - rods[0] - 40.0).abs() < 0.01, "{rods:?} {under}");
    // Copied with its host, a hanger holds the copy.
    let copies = run(&mut s, "copy", json!({"ids": [p, ids[0]], "by": [0, 1000]}));
    let copied: Vec<u64> = copies["ids"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
    let (np, nh) =
        if s.model.run_geom(s.model.elements.get(copied[0]).unwrap()).is_some() { (copied[0], copied[1]) } else { (copied[1], copied[0]) };
    assert_eq!(hanger(&s, nh).hangs.unwrap().host, s.model.guid(np));
    assert_eq!(hanger(&s, nh).at.1, 1000.0);
    // Upright, it can't be held so.
    let riser = id(&run(&mut s, "pipe", json!({"points": [[0, 0], [0, 0]], "offset": 0, "end_offset": 2000})));
    refused(&mut s, "hanger", json!({"ids": [riser]}), "upright");
    refused(&mut s, "hanger", json!({"ids": [p], "at": [[9000, 0]]}), "off the end");
}

/// Every starter family of the discipline, placed and built: its solids are there and its connectors lie on or in them.
#[test]
fn every_hvac_family_builds_with_its_connectors() {
    let mut s = Session::new();
    let names: Vec<(String, Category)> =
        s.model.families.iter().filter(|(_, f)| f.category.hvac()).map(|(n, f)| (n.clone(), f.category)).collect();
    assert_eq!(names.len(), 17, "{names:?}");
    for (k, (name, category)) in names.iter().enumerate() {
        let types: Vec<String> = s.model.families[name].types.keys().cloned().collect();
        for (j, t) in types.iter().enumerate() {
            let c = id(&run(&mut s, "component", json!({"family": name, "type": t, "at": [3000 * k, 3000 * j]})));
            let cp = hanger(&s, c);
            let pieces = s.model.component_pieces(&cp);
            let mut lo = [f64::MAX; 3];
            let mut hi = [f64::MIN; 3];
            for p in pieces.iter().flat_map(|p| &p.tris).flatten() {
                for i in 0..3 {
                    lo[i] = lo[i].min(p[i]);
                    hi[i] = hi[i].max(p[i]);
                }
            }
            assert!(lo[0] < hi[0], "{name}: {t} draws nothing");
            for (at, ..) in mouths(&s, c) {
                assert!((0..3).all(|i| at[i] >= lo[i] - 0.01 && at[i] <= hi[i] + 0.01), "{name}: a mouth at {at:?} off {lo:?} {hi:?}");
            }
            if *category == Category::MechanicalEquipment {
                let f = &s.model.families[name];
                let v = f.values(t, &cp.params).unwrap();
                assert!(matches!(v["Cooling Capacity"], crate::family::Val::Number(w) if w >= 1000.0), "{name}");
            }
        }
    }
    assert!(s.model.check().is_ok());
}

#[test]
fn capacity_and_airflow_are_scheduled_in_the_projects_units() {
    let mut s = Session::new();
    let unit = run(&mut s, "component", json!({"family": "Outdoor Unit", "type": "5.0 kW", "at": [0, 0]}));
    run(&mut s, "component", json!({"family": "Supply Air Diffuser", "at": [3000, 0], "params": {"Airflow": 340}}));
    let t = run(&mut s, "schedule", json!({"category": "mechanicalequipment", "fields": ["Family", "Cooling Capacity", "Airflow"]}));
    assert_eq!(t["rows"], json!([["Outdoor Unit", 5000.0, 2400.0]]), "{t}");
    let t = run(&mut s, "schedule", json!({"category": "diffuser", "fields": ["Family", "Airflow", "System"]}));
    assert_eq!(t["rows"], json!([["Supply Air Diffuser", 340.0, "Supply Air"]]), "{t}");
    // What a tag, a schedule on a sheet and Properties show.
    let id = unit["id"].as_u64().unwrap();
    let said = |s: &Session, n: &str| crate::schedule::field_text(&s.model, id, n).unwrap();
    assert_eq!((said(&s, "Cooling Capacity"), said(&s, "Airflow")), ("5.00 kW".into(), "2400 m³/h".into()));
    run(&mut s, "units", json!({"length": "ft"}));
    assert_eq!((said(&s, "Cooling Capacity"), said(&s, "Airflow")), ("17061 Btu/h".into(), "1413 cfm".into()));
}

#[test]
fn a_saved_project_comes_back_as_it_was() {
    let mut s = Session::new();
    under_slab(&mut s);
    let r = round(&mut s, 200.0);
    let a = duct(&mut s, json!([[0, 0], [4000, 0]]), json!({"type": r}));
    let b = duct(&mut s, json!([[4000, 0], [4000, 3000]]), json!({"type": r}));
    run(&mut s, "duct_fitting", json!({"ids": [a, b]}));
    run(&mut s, "hanger", json!({"ids": [a, b]}));
    run(&mut s, "component", json!({"family": "Wall Split Indoor Unit", "at": [2000, 3000]}));
    let file = s.model.to_json().unwrap();
    let back = crate::model::Model::from_json(&file).unwrap();
    assert_eq!(back.to_json().unwrap(), file);
    assert!(back.unsettled_hangers(None).is_empty());
}

fn entities<'a>(ifc: &'a str, class: &str) -> Vec<&'a str> {
    ifc.lines().filter(|l| l.contains(&format!("={class}("))).collect()
}

#[test]
fn ifc_has_each_thing_as_its_own_class_with_its_properties() {
    let mut s = Session::new();
    under_slab(&mut s);
    let r = round(&mut s, 200.0);
    let a = duct(&mut s, json!([[0, 0], [4000, 0]]), json!({"type": r, "system": "Supply Air"}));
    let b = duct(&mut s, json!([[4000, 0], [4000, 3000]]), json!({"type": r, "system": "Supply Air"}));
    run(&mut s, "duct_fitting", json!({"ids": [a, b]}));
    run(&mut s, "hanger", json!({"ids": [a]}));
    run(&mut s, "component", json!({"family": "Wall Split Indoor Unit", "type": "3.5 kW", "at": [2000, 3000]}));
    run(&mut s, "component", json!({"family": "Supply Air Diffuser", "at": [6000, 0], "params": {"Airflow": 360}}));
    run(&mut s, "pipe", json!({"points": [[0, 1000], [4000, 1000]], "slope": 2, "system": "Condensate"}));
    let ifc = crate::ifc::export(&s.model);
    let one = |class: &str, says: &[&str]| {
        let all = entities(&ifc, class);
        assert!(all.iter().any(|l| says.iter().all(|t| l.contains(t))), "{class} {says:?}: {all:?}");
    };
    one("IFCUNITARYEQUIPMENT", &["Wall Split Indoor Unit:3.5 kW", ".SPLITSYSTEM."]);
    one("IFCAIRTERMINAL", &["Supply Air Diffuser", ".DIFFUSER."]);
    one("IFCDUCTFITTING", &["Round Duct Elbow", ".BEND."]);
    one("IFCDUCTSEGMENT", &["R200"]);
    one("IFCDISCRETEACCESSORY", &[".USERDEFINED."]);
    one("IFCSIUNIT", &[".POWERUNIT.", ".WATT."]);
    one("IFCDERIVEDUNIT", &[".VOLUMETRICFLOWRATEUNIT."]);
    one("IFCPROPERTYSINGLEVALUE", &["'Cooling Capacity'", "IFCPOWERMEASURE(3500.)"]);
    one("IFCPROPERTYSINGLEVALUE", &["'AirFlowRate'", "IFCVOLUMETRICFLOWRATEMEASURE(0.1)"]);
    one("IFCPROPERTYSINGLEVALUE", &["'Gradient'", "IFCPOSITIVERATIOMEASURE(0.02)"]);
    one("IFCPROPERTYENUMERATEDVALUE", &["'AirflowType'", "SUPPLYAIR"]);
    assert!(entities(&ifc, "IFCBUILDINGELEMENTPROXY").is_empty(), "nothing is a proxy");
    // Its system: the two ducts, the elbow and the diffuser.
    let system = entities(&ifc, "IFCSYSTEM").into_iter().find(|l| l.contains("'Supply Air'")).unwrap().split('=').next().unwrap();
    let members = entities(&ifc, "IFCRELASSIGNSTOGROUP").into_iter().find(|l| l.ends_with(&format!("{system});"))).unwrap();
    assert_eq!(members.split_once(",(").unwrap().1.split_once(')').unwrap().0.split(',').count(), 4, "{members}");

    // The airflow's unit has every attribute its schema gives it: IFC4.3 added the name.
    use crate::ifc::{Origin, Schema, export_as};
    for (schema, end) in [(Schema::Ifc4, ".VOLUMETRICFLOWRATEUNIT.,$);"), (Schema::Ifc4x3, ".VOLUMETRICFLOWRATEUNIT.,$,$);")] {
        let file = export_as(&s.model, Origin::Internal, schema);
        assert!(entities(&file, "IFCDERIVEDUNIT").iter().all(|l| l.ends_with(end)), "{schema:?}");
    }

    // A project with none of it says no units of it.
    let plain = crate::ifc::export(&Session::new().model);
    assert!(!plain.contains("POWERUNIT") && !plain.contains("VOLUMETRICFLOWRATEUNIT"));

    // Read back: what each was, where it was, with its values.
    let back = crate::import::ifc(ifc.as_bytes(), "back").unwrap();
    assert!(back.skipped.is_empty(), "{:?}", back.skipped);
    let count = |c: &str| {
        let m = &back.model;
        m.elements
            .iter()
            .filter(
                |(_, e)| matches!(e, Element::Component(k) if m.families[&k.family].category == serde_json::from_value(json!(c)).unwrap()),
            )
            .count()
    };
    assert_eq!(["mechanicalequipment", "ductfitting", "diffuser", "hanger"].map(count), [1, 1, 1, 1]);
    let unit = back.model.elements.values().find_map(|e| match e {
        Element::Component(c) if c.family.contains("Split") => Some(c),
        _ => None,
    });
    assert_eq!(unit.unwrap().params["Cooling Capacity"], json!(3500.0));
    let air = |k: &crate::model::Component| back.model.component_system(k) == Some("Supply Air");
    let in_it = back.model.elements.values().filter(|e| matches!(e, Element::Component(k) if air(k))).count();
    assert_eq!(in_it, 2, "the elbow and the diffuser are in their system still");
}

/// The lines of `d` that element `id` owns: how many, and whether every one is dashed.
fn lines(d: &crate::render::Drawing, id: u64) -> (usize, bool) {
    let own: Vec<bool> = d
        .prims
        .iter()
        .zip(&d.owners)
        .filter(|(_, o)| **o == Some(id))
        .filter_map(|(p, _)| match p {
            crate::render::Prim::Line { dash, .. } => Some(dash.is_some()),
            _ => None,
        })
        .collect();
    (own.len(), !own.is_empty() && own.iter().all(|d| *d))
}

#[test]
fn a_plan_dashes_what_is_overhead_and_a_ceiling_plan_sees_what_no_ceiling_hides() {
    let mut s = Session::new();
    run(&mut s, "ceiling", json!({"boundary": [[0, 0], [5000, 0], [5000, 5000], [0, 5000]], "offset": 2500}));
    let r = round(&mut s, 200.0);
    let hidden: Vec<u64> = [[[1000, 1000], [3000, 1000]], [[3000, 1000], [3000, 3000]]]
        .map(|p| duct(&mut s, json!(p), json!({"type": r, "offset": 2800})))
        .to_vec();
    let elbow = id(&run(&mut s, "duct_fitting", json!({"ids": hidden})));
    let bare = duct(&mut s, json!([[7000, 1000], [9000, 1000]]), json!({"type": r, "offset": 2800}));
    let diffuser = id(&run(&mut s, "component", json!({"family": "Supply Air Diffuser", "at": [1000, 4000], "offset": 2500})));
    let outdoor = id(&run(&mut s, "component", json!({"family": "Outdoor Unit", "at": [7000, 4000]})));
    let level = s.model.levels()[0].0;

    let plan = crate::render::plan(&s.model, level, 900, 700);
    for (what, id) in [("elbow", elbow), ("diffuser", diffuser), ("duct", bare)] {
        assert!(lines(&plan, id).1, "the {what} overhead is dashed: {:?}", lines(&plan, id));
    }
    // An elbow's curves are each one line, dashed along it: in short edges of their own they would draw solid.
    let longest = plan
        .prims
        .iter()
        .zip(&plan.owners)
        .filter(|(_, o)| **o == Some(elbow))
        .filter_map(|(p, _)| match p {
            crate::render::Prim::Line { pts, .. } => Some(pts.len()),
            _ => None,
        })
        .max();
    assert!(longest > Some(5), "{longest:?}");
    let (n, dashed) = lines(&plan, outdoor);
    assert!(n > 0 && !dashed, "what is under the cut isn't");

    let rcp = crate::render::ceiling_plan(&s.model, level, 900, 700);
    for (what, id, seen) in [
        ("elbow", elbow, false),
        ("diffuser", diffuser, true),
        ("bare duct", bare, true),
        ("duct", hidden[0], false),
        ("outdoor unit", outdoor, false),
    ] {
        let (n, dashed) = lines(&rcp, id);
        assert_eq!(n > 0, seen, "the {what} in the ceiling plan");
        assert!(!dashed, "the {what} is seen, not overhead");
    }
}

#[test]
fn a_riser_shorter_than_it_is_wide_is_read_back_upright() {
    let mut s = Session::new();
    duct(&mut s, json!([[1000, 2000], [1000, 2000]]), json!({"type": "Round 200", "offset": 2650, "end_offset": 2685}));
    let back = crate::import::ifc(crate::ifc::export(&s.model).as_bytes(), "back").unwrap();
    let d = back.model.elements.values().find_map(|e| match e {
        Element::Duct(r) => Some(r.clone()),
        _ => None,
    });
    let d = d.unwrap();
    assert_eq!((d.start, d.end, d.offset, d.end_offset), (P2(1000.0, 2000.0), P2(1000.0, 2000.0), 2650.0, Some(2685.0)));
    assert!(back.model.parameters.keys().all(|k| !k.starts_with("Nominal") && k != "Reference"), "what a duct is, is no parameter of it");
}

/// Each kind of what the sweep's hostile values go into: the commands with their real keys, on elements that are there.
pub(crate) fn sweep_payloads(s: &mut Session) -> Vec<(&'static str, Value)> {
    let at = 300_000;
    let a = duct(s, json!([[at, 0], [at + 4000, 0]]), json!({"type": "Round 200"}));
    let b = duct(s, json!([[at + 4000, 0], [at + 4000, 3000]]), json!({"type": "Round 200"}));
    let c = duct(s, json!([[at, 9000], [at + 4000, 9000]]), json!({"type": "Rectangular 300 x 200"}));
    run(s, "hanger", json!({"ids": [c]}));
    vec![
        ("duct_fitting", json!({"ids": [a, b], "radius": 300})),
        ("duct_fitting", json!({"ids": [a, b, c], "length": 300, "collar": 100})),
        ("hanger", json!({"ids": [a], "count": 2, "family": "Rod Hanger", "type": "M8"})),
        ("hanger", json!({"ids": [b], "spacing": 1000})),
        ("hanger", json!({"ids": [b], "at": [[at + 4000, 1000]]})),
        ("pipe", json!({"points": [[at, 0], [at + 1000, 0]], "slope": 1})),
        ("network", json!({"category": "duct", "tolerance": 1})),
        ("delete", json!({"ids": [c]})),
    ]
}

#[test]
fn the_sample_office_builds_with_no_warning_and_hangs_from_what_is_over_it() {
    let mut s = Session::new();
    s.script(include_str!("../../../samples/hvac.txt")).unwrap();
    let warned = s.model.warnings();
    assert!(warned.is_empty(), "{warned:?}");
    let hangers: Vec<_> = s.model.elements.values().filter(|e| matches!(e, Element::Component(c) if c.hangs.is_some())).collect();
    assert_eq!(hangers.len(), 9);
    let sheet =
        run(&mut s, "render", json!({"view": "A101", "path": std::env::temp_dir().join(format!("hvac-{}.png", std::process::id()))}));
    let _ = std::fs::remove_file(sheet["path"].as_str().unwrap());
}
