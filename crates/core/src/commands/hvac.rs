//! The HVAC commands: `duct_fitting`, the elbow, tee or transition that joins ducts, sized and placed from them, the ducts trimmed
//! to it; and `hanger`, what a run or a unit hangs by ([`crate::hangers`]). Fittings are components of the starter families
//! ([`crate::fixtures`]): real solids with a duct connector at each end, which `network` joins ducts through.

use super::*;
use crate::family::Category;
use crate::fixtures::{
    ANGLE, BRANCH_DIAMETER, BRANCH_HEIGHT, BRANCH_WIDTH, COLLAR, DIAMETER, DIAMETER_2, HEIGHT_2, LENGTH, OFFSET_Y, OFFSET_Z, RADIUS,
    SYSTEM, WIDTH_2,
};
use crate::view3d::{P3, cross, dot, sub};

/// How far apart, mm, two ducts' lines may pass and still meet.
const MEET: f64 = 1.0;
/// The sine of the angle two ducts may be out of line by and still run on, one after the other.
const STRAIGHT: f64 = 1e-3;
/// The most ducts one tee or elbow joins.
const MOST: usize = 3;
/// The most hangers one command makes.
const MOST_HANGERS: usize = 1000;

/// A duct as a fitting sees it.
#[derive(Clone)]
struct Duct {
    id: Id,
    run: crate::model::Run,
    a: P3,
    b: P3,
    round: bool,
    width: f64,
    depth: f64,
}

impl Duct {
    fn length(&self) -> f64 {
        let d = sub(self.b, self.a);
        dot(d, d).sqrt()
    }

    /// The way it runs, a unit vector.
    fn way(&self) -> P3 {
        let l = self.length();
        sub(self.b, self.a).map(|v| v / l)
    }

    /// How far along it, from its start, the point of its line nearest `p` is.
    fn along(&self, p: P3) -> f64 {
        dot(sub(p, self.a), self.way())
    }

    fn level(&self) -> bool {
        (self.a[2] - self.b[2]).abs() <= MEET
    }

    fn size(&self) -> String {
        if self.round { format!("{} mm round", self.width) } else { format!("{} x {} mm", self.width, self.depth) }
    }

    /// It with its start (or `end`) moved to `p`, a point of its line.
    fn trimmed(&self, end: bool, p: P3) -> crate::model::Run {
        let mut r = self.run.clone();
        r.imported = None;
        let to = micron(P2(p[0], p[1]));
        let last = r.end_offset.unwrap_or(r.offset);
        let thousandth = |x: f64| (x * 1e3).round() / 1e3 + 0.0;
        if end {
            r.end = to;
            r.end_offset = Some(thousandth(last + p[2] - self.b[2]));
        } else {
            r.start = to;
            r.end_offset = Some(last);
            r.offset = thousandth(r.offset + p[2] - self.a[2]);
        }
        r.end_offset = r.end_offset.filter(|e| *e != r.offset);
        r
    }
}

fn add(p: P3, d: P3, by: f64) -> P3 {
    std::array::from_fn(|k| p[k] + d[k] * by)
}

/// Where the lines of `p` and `q` come nearest: the point between them, and how far apart they pass. None for parallel ones.
fn meeting(p: &Duct, q: &Duct) -> Option<(P3, f64)> {
    let (u, v, w) = (p.way(), q.way(), sub(p.a, q.a));
    let (b, d, e) = (dot(u, v), dot(u, w), dot(v, w));
    let k = 1.0 - b * b;
    if k < STRAIGHT * STRAIGHT {
        return None;
    }
    let (s, t) = ((b * e - d) / k, (e - b * d) / k);
    let (x, y) = (add(p.a, u, s), add(q.a, v, t));
    let gap = sub(x, y);
    Some((std::array::from_fn(|i| (x[i] + y[i]) / 2.0), dot(gap, gap).sqrt()))
}

/// A starter family of the HVAC discipline under its name in the project's language, loaded from the library where the project
/// hasn't it (one made before it, or a template without).
fn starter(s: &mut Session, name: &str, category: Category) -> Result<String, String> {
    let said = s.model.language.word(name).to_string();
    match s.model.families.get(&said) {
        Some(f) if f.category == category => return Ok(said),
        Some(_) => return Err(format!("the project's family `{said}` is of another category: rename it, so the starter one can load")),
        None => {}
    }
    let def = crate::fixtures::library(s.model.language).into_iter().find(|(n, _)| *n == said).map(|(_, v)| v);
    let f: crate::family::Family =
        def.and_then(|v| serde_json::from_value(v).ok()).ok_or_else(|| format!("there's no starter family `{said}`"))?;
    s.model_mut().families.insert(said.clone(), f);
    Ok(said)
}

/// What a fitting is: its family, its values, where its origin is and its x and z axes, and each duct's new end.
struct Fitting {
    family: &'static str,
    kind: &'static str,
    values: Vec<(&'static str, f64)>,
    origin: P3,
    x: P3,
    z: P3,
    /// Each duct trimmed: which end (true: its last) and to where.
    ends: Vec<(usize, bool, P3)>,
    /// A duct the tee parts in two: which, and where each piece stops.
    parted: Option<(usize, P3, P3)>,
}

/// The elbow between `ducts[i]` and `ducts[j]`, whose lines meet at `at`, at their nearer ends.
fn elbow(ducts: &[Duct; 2], at: P3, radius: Option<f64>) -> Result<Fitting, String> {
    let [p, q] = ducts;
    if (p.round, p.width, p.depth) != (q.round, q.width, q.depth) {
        return Err(format!(
            "ducts {} ({}) and {} ({}) turn a corner and change size: an elbow joins two of one size; make them one, and put a \
             transition after it",
            p.id,
            p.size(),
            q.id,
            q.size()
        ));
    }
    if !p.round && !(p.level() && q.level()) {
        return Err(format!("ducts {} and {}: a rectangular elbow turns level; make the ducts level, or round", p.id, q.id));
    }
    // Which end of each is at the corner, and the way each runs from its far end to it.
    let near = |d: &Duct| d.along(at) > d.length() / 2.0;
    let toward = |d: &Duct| if near(d) { d.way() } else { d.way().map(|v| -v) };
    let (mut first, mut last) = (0, 1);
    let (mut into, mut out) = (toward(p), toward(q).map(|v| -v));
    let mut n = cross(into, out);
    // Turned left about an axis that points up, so it stands upright.
    if n[2] < 0.0 || (n[2] == 0.0 && (n[1] < 0.0 || (n[1] == 0.0 && n[0] < 0.0))) {
        (first, last) = (last, first);
        (into, out) = (out.map(|v| -v), into.map(|v| -v));
        n = cross(into, out);
    }
    let sin = dot(n, n).sqrt();
    let turn = sin.atan2(dot(into, out));
    let r = radius.unwrap_or(p.width);
    if r <= p.width / 2.0 {
        return Err(format!("`radius` is to the duct's centre line, over half its width ({} mm), not {r}", p.width / 2.0));
    }
    // `turn` near 180° doubles back on itself: its legs would run off.
    if turn > 170f64.to_radians() {
        return Err(format!("ducts {} and {} double back on each other: an elbow turns up to 170°", p.id, q.id));
    }
    let leg = r * (turn / 2.0).tan();
    let (start, end) = (add(at, into, -leg), add(at, out, leg));
    let mut values = vec![(ANGLE, turn.to_degrees()), (RADIUS, r)];
    if p.round {
        values.push((DIAMETER, p.width));
    } else {
        values.extend([(crate::family::WIDTH, p.width), (crate::family::HEIGHT, p.depth)]);
    }
    Ok(Fitting {
        family: if p.round { crate::fixtures::ROUND_ELBOW } else { crate::fixtures::RECT_ELBOW },
        kind: "bend",
        values,
        origin: start,
        x: into,
        z: n.map(|v| v / sin),
        ends: vec![(first, near(&ducts[first]), start), (last, near(&ducts[last]), end)],
        parted: None,
    })
}

/// The tee where `branch`'s end meets the line of `main` at `at`: `main` one duct it runs through, or two in line.
fn tee(ducts: &[Duct], main: &[usize], branch: usize, at: P3, collar: Option<f64>) -> Result<Fitting, String> {
    let (m, b) = (&ducts[main[0]], &ducts[branch]);
    let who = format!("ducts {} and {}", m.id, b.id);
    if let [i, j] = main {
        let (p, q) = (&ducts[*i], &ducts[*j]);
        if (p.round, p.width, p.depth) != (q.round, q.width, q.depth) {
            return Err(format!(
                "ducts {} ({}) and {} ({}) are in line and not of one size: a tee's run is; put a transition after it",
                p.id,
                p.size(),
                q.id,
                q.size()
            ));
        }
    }
    if m.round != b.round {
        return Err(format!("{who}: a tee joins round ducts, or rectangular ones, not one of each"));
    }
    if b.width > m.width.max(m.depth) || b.depth > m.depth {
        return Err(format!("{who}: the branch ({}) is larger than the run ({}) it leaves", b.size(), m.size()));
    }
    if !m.round && !(m.level() && b.level()) {
        return Err(format!("{who}: a rectangular tee lies level; make the ducts level, or round"));
    }
    let end = b.along(at) > b.length() / 2.0;
    let out = if end { b.way().map(|v| -v) } else { b.way() };
    if dot(out, m.way()).abs() > STRAIGHT {
        return Err(format!("{who} meet at {:.1}°: a tee's branch leaves square", dot(out, m.way()).abs().min(1.0).acos().to_degrees()));
    }
    let collar = collar.unwrap_or(100.0);
    let (half, leg) = (b.width / 2.0 + collar, m.width / 2.0 + collar);
    // Its run along x, its branch along y, and z up (or, for a branch up or down, square to both).
    let mut x = m.way();
    let mut z = cross(x, out);
    if z[2] < 0.0 {
        (x, z) = (x.map(|v| -v), z.map(|v| -v));
    }
    let mut ends = vec![(branch, end, add(at, out, leg))];
    let mut parted = None;
    match main {
        [i, j] => {
            for k in [*i, *j] {
                let d = &ducts[k];
                let last = d.along(at) > d.length() / 2.0;
                ends.push((k, last, add(at, d.way(), if last { -half } else { half })));
            }
        }
        _ => {
            let w = m.way();
            parted = Some((main[0], add(at, w, -half), add(at, w, half)));
        }
    }
    let mut values = vec![(COLLAR, collar)];
    if m.round {
        values.extend([(DIAMETER, m.width), (BRANCH_DIAMETER, b.width)]);
    } else {
        values.extend([
            (crate::family::WIDTH, m.width),
            (crate::family::HEIGHT, m.depth),
            (BRANCH_WIDTH, b.width),
            (BRANCH_HEIGHT, b.depth),
        ]);
    }
    Ok(Fitting {
        family: if m.round { crate::fixtures::ROUND_TEE } else { crate::fixtures::RECT_TEE },
        kind: "tee",
        values,
        origin: at,
        x,
        z,
        ends,
        parted,
    })
}

/// The transition between two ducts that run on one after the other, in the middle of the gap between them.
fn transition(ducts: &[Duct; 2], length: Option<f64>) -> Result<Fitting, String> {
    let (mut i, mut j) = (0, 1);
    // From a rectangular one to a round one, as its family is drawn.
    if ducts[0].round && !ducts[1].round {
        (i, j) = (1, 0);
    }
    let (p, q) = (&ducts[i], &ducts[j]);
    let who = format!("ducts {} and {}", p.id, q.id);
    // Which of the ends face each other: the nearest two.
    let gap = |e: bool, f: bool| {
        let d = sub(if f { q.b } else { q.a }, if e { p.b } else { p.a });
        dot(d, d)
    };
    let (e, f) = [(false, false), (false, true), (true, false), (true, true)]
        .into_iter()
        .min_by(|a, b| gap(a.0, a.1).total_cmp(&gap(b.0, b.1)))
        .unwrap_or((true, false));
    let x = if e { p.way() } else { p.way().map(|v| -v) };
    let out = if f { q.way().map(|v| -v) } else { q.way() };
    if dot(x, out) < 0.0 {
        return Err(format!("{who} lie side by side: a transition joins two that run on, one after the other"));
    }
    let level = p.level() && q.level();
    if !(level || p.round && q.round) {
        return Err(format!("{who}: a rectangular transition lies level; make the ducts level, or round"));
    }
    let z = if x[2].abs() < 0.999 {
        let across = cross([0.0, 0.0, 1.0], x);
        let l = dot(across, across).sqrt();
        cross(x, across.map(|v| v / l))
    } else {
        cross(x, [0.0, 1.0, 0.0])
    };
    let y = cross(z, x);
    let (from, to) = (if e { p.b } else { p.a }, if f { q.b } else { q.a });
    let aside = sub(to, from);
    let (dy, dz) = (dot(aside, y), dot(aside, z));
    let thousandth = |v: f64| (v * 1e3).round() / 1e3 + 0.0;
    let (dy, dz) = (thousandth(dy), thousandth(dz));
    if (p.round, p.width, p.depth) == (q.round, q.width, q.depth) && dy == 0.0 && dz == 0.0 {
        return Err(format!("{who} are of one size and in line: there is nothing to change between them; draw them as one duct"));
    }
    let widest = p.width.max(q.width).max(p.depth).max(q.depth);
    if dy.hypot(dz) > widest {
        return Err(format!("{who} run {} mm apart: a transition takes ducts up to their own size aside", dy.hypot(dz).round()));
    }
    let length = length.unwrap_or(300.0);
    let middle = dot(aside, x) / 2.0;
    let start = add(from, x, middle - length / 2.0);
    let end = add(add(add(start, x, length), y, dy), z, dz);
    let mut values = vec![(LENGTH, length), (OFFSET_Y, dy), (OFFSET_Z, dz)];
    let family = match (p.round, q.round) {
        (true, _) => {
            values.extend([(DIAMETER, p.width), (DIAMETER_2, q.width)]);
            crate::fixtures::ROUND_TRANSITION
        }
        (false, true) => {
            values.extend([(crate::family::WIDTH, p.width), (crate::family::HEIGHT, p.depth), (DIAMETER, q.width)]);
            crate::fixtures::RECT_ROUND
        }
        (false, false) => {
            values.extend([(crate::family::WIDTH, p.width), (crate::family::HEIGHT, p.depth), (WIDTH_2, q.width), (HEIGHT_2, q.depth)]);
            crate::fixtures::RECT_TRANSITION
        }
    };
    Ok(Fitting { family, kind: "transition", values, origin: start, x, z, ends: vec![(i, e, start), (j, f, end)], parted: None })
}

/// Which fitting joins `ducts`, by how they meet.
fn chosen(ducts: &[Duct], [radius, length, collar]: [Option<f64>; 3]) -> Result<Fitting, String> {
    match ducts {
        [p, q] => {
            let pair = [p.clone(), q.clone()];
            let Some((at, apart)) = meeting(p, q) else { return transition(&pair, length) };
            if apart > MEET {
                return Err(format!(
                    "ducts {} and {} pass {} mm apart: their centre lines must meet; give them one height",
                    p.id,
                    q.id,
                    apart.round()
                ));
            }
            // A duct the point is well along is run through; at an end of it, it stops there.
            let through = |d: &Duct, by: &Duct| {
                let (t, room) = (d.along(at), by.width / 2.0 + collar.unwrap_or(100.0));
                t > room && d.length() - t > room
            };
            match (through(p, q), through(q, p)) {
                (true, true) => Err(format!(
                    "ducts {} and {} cross: a cross has no starter fitting yet; end one at the other's centre line for a tee",
                    p.id, q.id
                )),
                (true, false) => tee(ducts, &[0], 1, at, collar),
                (false, true) => tee(ducts, &[1], 0, at, collar),
                (false, false) => elbow(&pair, at, radius),
            }
        }
        [_, _, _] => {
            let in_line = |i: usize, j: usize| meeting(&ducts[i], &ducts[j]).is_none();
            let Some((i, j, k)) = [(0, 1, 2), (0, 2, 1), (1, 2, 0)].into_iter().find(|(i, j, _)| in_line(*i, *j)) else {
                return Err("no two of the three ducts are in line: a tee joins two in line and a third square to them".into());
            };
            let (at, apart) = meeting(&ducts[i], &ducts[k]).ok_or("the three ducts are all in line: a tee's third leaves square")?;
            let aside = add(sub(at, ducts[j].a), ducts[j].way(), -ducts[j].along(at));
            if apart > MEET || dot(aside, aside).sqrt() > MEET {
                return Err(format!("ducts {}, {} and {} don't meet in one point", ducts[i].id, ducts[j].id, ducts[k].id));
            }
            tee(ducts, &[i, j], k, at, collar)
        }
        _ => Err(format!("a fitting joins 2 or {MOST} ducts that meet")),
    }
}

pub(super) fn duct_fitting(s: &mut Session, p: &Value) -> R {
    let c = "duct_fitting";
    only(c, p, &["ids", "radius", "length", "collar"])?;
    let m = &s.model;
    let ids = ids_param(c, m, p)?;
    if !(2..=MOST).contains(&ids.len()) {
        return Err(bad(c, format!("`ids` names 2 or {MOST} ducts that meet, not {}", ids.len())));
    }
    let mut ducts = Vec::new();
    for id in &ids {
        let e = m.elements.get(*id).ok_or_else(|| bad(c, format!("no element {id}")))?;
        let (Element::Duct(run), Some(g)) = (e, m.run_geom(e)) else {
            return Err(bad(c, format!("{} {id} isn't a duct", e.category())));
        };
        ducts.push(Duct { id: *id, run: run.clone(), a: g.a, b: g.b, round: g.round, width: g.width, depth: g.depth });
    }
    let sized = |key: &str| -> Result<Option<f64>, String> {
        match num(c, p, key)? {
            Some(v) if !(1.0..=crate::family::MAX_CONNECTOR_SIZE).contains(&v) => {
                Err(bad(c, format!("`{key}` is 1 to {} mm, not {v}", crate::family::MAX_CONNECTOR_SIZE)))
            }
            v => Ok(v),
        }
    };
    let fit = chosen(&ducts, [sized("radius")?, sized("length")?, sized("collar")?]).map_err(|e| bad(c, e))?;
    // What is left of each duct.
    let mut runs: Vec<(Id, crate::model::Run)> = Vec::new();
    for (i, end, to) in &fit.ends {
        let (d, t) = (&ducts[*i], ducts[*i].along(*to));
        let left = if *end { t } else { d.length() - t };
        if left <= TOL {
            return Err(bad(c, format!("duct {} is too short for the {} here: it needs {} mm more", d.id, fit.kind, (TOL - left).ceil())));
        }
        runs.push((d.id, d.trimmed(*end, *to)));
    }
    let mut second = None;
    if let Some((i, stop, on)) = &fit.parted {
        let d = &ducts[*i];
        runs.push((d.id, d.trimmed(true, *stop)));
        second = Some((d.id, d.trimmed(false, *on), d.a, *on));
    }
    let names: BTreeSet<&str> = ducts.iter().map(|d| d.run.system.as_str()).filter(|s| !s.is_empty()).collect();
    if names.len() > 1 {
        let names: Vec<&str> = names.into_iter().collect();
        return Err(bad(c, format!("the ducts are of the systems {}: a fitting joins ducts of one", names.join(", "))));
    }
    let system = names.first().map(|s| s.to_string());
    let level = ducts[0].run.level;
    let family = starter(s, fit.family, Category::DuctFitting).map_err(|e| bad(c, e))?;
    let m = s.model_mut();
    let word = |n: &str| m.language.word(n).to_string();
    let thousandth = |v: f64| (v * 1e3).round() / 1e3 + 0.0;
    let mut params: BTreeMap<String, Value> =
        fit.values.iter().map(|(n, v)| (word(n), json!(if *n == ANGLE { (v * 1e6).round() / 1e6 } else { thousandth(*v) }))).collect();
    if let Some(system) = system {
        params.insert(word(SYSTEM), json!(system));
    }
    let type_name = m.families.get(&family).and_then(|f| f.types.keys().next().cloned()).unwrap_or_default();
    let upright = fit.z[2] > 1.0 - 1e-9;
    let at = micron(P2(fit.origin[0], fit.origin[1]));
    let made = m.insert(Element::Component(Component {
        adaptive: None,
        family,
        type_name,
        level,
        at,
        angle: if upright { degrees(fit.x[1].atan2(fit.x[0]).to_degrees()) } else { 0.0 },
        offset: thousandth(fit.origin[2] - m.elevation(level)),
        mirrored: false,
        tilt: (!upright).then_some([fit.x, fit.z]),
        params,
        host: None,
        panel: None,
        hangs: None,
        void_cuts: Vec::new(),
        face_paint: Vec::new(),
    }));
    for (id, r) in runs {
        if let Some(Element::Duct(old)) = m.elements.get_mut(id) {
            *old = r;
        }
    }
    let mut out = json!({"id": made, "kind": fit.kind, "ducts": ids});
    if let Some((from, r, a, on)) = second {
        // The far piece is a duct of its own, and what hung from it there hangs from it still.
        let new = m.insert(Element::Duct(r));
        let guid = m.guid(new);
        let cut = P2(on[0], on[1]).dist(P2(a[0], a[1]));
        for h in m.hangers_on(m.guid(from)) {
            if let Some(Element::Component(cp)) = m.elements.get_mut(h)
                && let Some(hangs) = &mut cp.hangs
                && hangs.at[0] >= cut
            {
                *hangs = crate::hangers::Hangs { host: guid, at: [thousandth(hangs.at[0] - cut), hangs.at[1]] };
            }
        }
        out["new_duct"] = json!(new);
    }
    Ok(out)
}

pub(super) fn hanger(s: &mut Session, p: &Value) -> R {
    let c = "hanger";
    only(c, p, &["ids", "id", "at", "count", "spacing", "family", "type"])?;
    let m = &s.model;
    let hosts = ids_param(c, m, p)?;
    let count = match num(c, p, "count")? {
        None => None,
        Some(n) if n.fract() == 0.0 && (1.0..=MOST_HANGERS as f64).contains(&n) => Some(n as usize),
        Some(n) => return Err(bad(c, format!("`count` is a whole number from 1 to {MOST_HANGERS}, not {n}"))),
    };
    let spacing = match num(c, p, "spacing")? {
        Some(v) if v < 10.0 => return Err(bad(c, format!("`spacing` is 10 mm or more, not {v}"))),
        v => v,
    };
    let at = if absent(p.get("at")) { None } else { Some(points(c, p, "at")?) };
    if [at.is_some(), count.is_some(), spacing.is_some()].into_iter().filter(|x| *x).count() > 1 {
        return Err(bad(c, "give one of `at`, `count` and `spacing`: each says where the hangers go"));
    }
    // Where on each host, before anything is made.
    let mut places: Vec<(Guid, [f64; 2])> = Vec::new();
    for id in &hosts {
        let g = m.guid(*id);
        if let Some(why) = m.hanger_refusal(g) {
            return Err(bad(c, why));
        }
        let e = m.elements.get(*id).ok_or_else(|| bad(c, format!("no element {id}")))?;
        let run = m.run_geom(e);
        match (&at, &run) {
            (Some(pts), _) => {
                for q in pts {
                    let here = m.hanger_at(g, *q).ok_or_else(|| bad(c, format!("element {id} has no place for a hanger")))?;
                    // On a run, on its line; on a unit, at the point.
                    let here = match &run {
                        Some(r) if here[0] < -TOL || here[0] > r.plan_length() + TOL => {
                            return Err(bad(c, format!("[{}, {}] is off the end of {} {id}", q.0, q.1, e.category())));
                        }
                        Some(_) => [here[0], 0.0],
                        None => here,
                    };
                    places.push((g, here));
                }
            }
            (None, Some(r)) => {
                let along = crate::hangers::spread(r.plan_length(), count, spacing.map(|s| s.max(r.plan_length() / 1e6)));
                if places.len() + along.len() > MOST_HANGERS {
                    return Err(bad(c, format!("that is more than {MOST_HANGERS} hangers: give a wider `spacing`, or fewer `ids`")));
                }
                places.extend(along.into_iter().map(|x| (g, [(x * 1e3).round() / 1e3, 0.0])));
            }
            (None, None) => {
                if count.is_some() || spacing.is_some() {
                    return Err(bad(c, format!("component {id} hangs by its corners or `at` points: `count` and `spacing` are a run's")));
                }
                let corners = m.hanger_corners(g);
                if corners.is_empty() {
                    return Err(bad(c, format!("component {id} has no shape to hang")));
                }
                places.extend(corners.into_iter().map(|q| (g, q)));
            }
        }
    }
    if places.is_empty() || places.len() > MOST_HANGERS {
        return Err(bad(c, format!("1 to {MOST_HANGERS} hangers are made at once, not {}", places.len())));
    }
    let family = string(c, p, "family")?;
    if let Some(n) = &family {
        match m.families.get(n) {
            None => return Err(bad(c, format!("there's no family `{n}`"))),
            Some(f) if f.category != Category::Hanger => return Err(bad(c, format!("family `{n}` isn't of category hanger"))),
            Some(_) => {}
        }
    }
    let type_name = string(c, p, "type")?;
    let mut made = Vec::new();
    for (host, at) in places {
        // Under something with a flat bottom a trapeze, round a pipe a clevis, at a unit's corner a rod.
        let kind = match s.model.elements.get(host) {
            Some(e) => match s.model.run_geom(e) {
                Some(g) if g.round => crate::fixtures::CLEVIS,
                Some(_) => crate::fixtures::TRAPEZE,
                None => crate::fixtures::ROD,
            },
            None => crate::fixtures::ROD,
        };
        let family = match &family {
            Some(n) => n.clone(),
            None => starter(s, kind, Category::Hanger).map_err(|e| bad(c, e))?,
        };
        let m = s.model_mut();
        let f = m.families.get(&family);
        let type_name = match &type_name {
            Some(t) if f.is_some_and(|f| f.types.contains_key(t)) => t.clone(),
            Some(t) => return Err(bad(c, format!("family `{family}` has no type `{t}`"))),
            None => f.and_then(|f| f.types.keys().next().cloned()).unwrap_or_default(),
        };
        let level = m.elements.get(host).and_then(|e| m.level_of(e)).ok_or_else(|| bad(c, "what it holds is on no level"))?;
        made.push(m.insert(Element::Component(Component {
            adaptive: None,
            family,
            type_name,
            level,
            at: P2(0.0, 0.0),
            angle: 0.0,
            offset: 0.0,
            mirrored: false,
            tilt: None,
            params: BTreeMap::new(),
            host: None,
            panel: None,
            hangs: Some(crate::hangers::Hangs { host, at }),
            void_cuts: Vec::new(),
            face_paint: Vec::new(),
        })));
    }
    // Placed now, so the reply says what each hangs from; the engine keeps them so after every command.
    let hung = s.model.placed_hangers(&made);
    s.model_mut().settle(hung);
    let m = &s.model;
    let hangers: Vec<Value> = made
        .iter()
        .map(|id| {
            let rod = m.hanger_rod(*id);
            json!({"id": id, "support": m.hanger_support(*id), "rod_length": rod})
        })
        .collect();
    let mut out = json!({"ids": made, "hangers": hangers});
    let warnings = m.hanger_words(&made);
    if !warnings.is_empty() {
        out["warnings"] = json!(warnings);
    }
    Ok(out)
}
