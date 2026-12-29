//! The HVAC tab: ducts drawn and joined, units and terminals placed, on the ceiling there is, and hangers put on what they hold.

use super::*;
use bimcraft_core::family::Category;

/// The components of `category`, each with its id.
fn of(h: &Harness<BimApp>, category: Category) -> Vec<(u64, bimcraft_core::model::Component)> {
    let m = &h.state().session.model;
    m.elements
        .iter()
        .filter_map(|(id, e)| match e {
            Element::Component(c) if m.families[&c.family].category == category => Some((*id, c.clone())),
            _ => None,
        })
        .collect()
}

/// The commands done since the app opened.
fn steps(h: &Harness<BimApp>) -> usize {
    h.state().session.history().len()
}

#[test]
fn the_tab_draws_two_ducts_and_an_elbow_between_them() {
    let mut h = app(BOX);
    press(&mut h, "HVAC");
    press(&mut h, "Duct");
    for p in [P2(1000.0, 1000.0), P2(4000.0, 1000.0), P2(4000.0, 4000.0)] {
        click(&mut h, p);
    }
    key(&mut h, Key::Escape);
    let ducts: Vec<u64> = h.state().session.model.elements.iter().filter(|(_, e)| e.category() == "duct").map(|(id, _)| *id).collect();
    assert_eq!(ducts.len(), 2, "{}", h.state().status.text);

    // With nothing selected the button says what it wants, and changes nothing.
    let before = steps(&h);
    h.state_mut().selection.clear();
    press(&mut h, "HVAC");
    press(&mut h, "Duct Fitting");
    assert!(h.state().status.error && steps(&h) == before, "{}", h.state().status.text);

    // Selecting them brings Modify | Ducts to the front, as selecting anything does.
    h.state_mut().selection = ducts.into_iter().collect();
    h.run();
    press(&mut h, "HVAC");
    press(&mut h, "Duct Fitting");
    assert_eq!(steps(&h), before + 1, "one undo step: {}", h.state().status.text);
    let made = of(&h, Category::DuctFitting);
    assert_eq!(made.len(), 1);
    assert!(h.state().selection.contains(&made[0].0), "the fitting is what's selected");
    h.state_mut().run("undo", json!({}));
    assert!(of(&h, Category::DuctFitting).is_empty());
}

#[test]
fn a_diffuser_goes_on_the_ceiling_over_the_click_and_a_wall_unit_at_its_height() {
    let mut h = app(&format!("{BOX}\nceiling {{\"boundary\": [[0,0],[4000,0],[4000,6000],[0,6000]], \"offset\": 2500}}"));
    press(&mut h, "HVAC");
    press(&mut h, "Air Diffuser");
    click(&mut h, P2(2000.0, 3000.0));
    click(&mut h, P2(6000.0, 3000.0));
    key(&mut h, Key::Escape);
    let made = of(&h, Category::Diffuser);
    assert_eq!(made.len(), 2, "{}", h.state().status.text);
    assert!(made[0].1.host.is_some(), "on the ceiling");
    assert!(made[1].1.host.is_none(), "no ceiling there");
    let m = &h.state().session.model;
    let top = |c: &bimcraft_core::model::Component| {
        m.component_pieces(c).iter().flat_map(|p| &p.tris).flatten().map(|v| v[2]).fold(f64::MAX, f64::min)
    };
    assert!((top(&made[0].1) - 2500.0).abs() < 60.0, "its face at the ceiling: {}", top(&made[0].1));
    assert!(top(&made[1].1) > 2000.0, "at its own height: {}", top(&made[1].1));

    press(&mut h, "Mechanical Equipment");
    click(&mut h, P2(6000.0, 5000.0));
    key(&mut h, Key::Escape);
    assert_eq!(of(&h, Category::MechanicalEquipment).len(), 1, "{}", h.state().status.text);
}

#[test]
fn a_hanger_goes_on_the_duct_clicked_and_says_when_nothing_is_over_it() {
    let mut h = app(&format!(
        "{BOX}\nduct {{\"points\": [[1000,1000],[6000,1000]], \"offset\": 2500}}\nlevel {{\"name\": \"Roof\", \"elevation\": 3000}}"
    ));
    press(&mut h, "HVAC");
    press(&mut h, "Hanger");
    let before = steps(&h);
    click(&mut h, P2(4000.0, 4000.0));
    assert!(h.state().status.error && steps(&h) == before, "on nothing: {}", h.state().status.text);
    click(&mut h, P2(3000.0, 1000.0));
    let made = of(&h, Category::Hanger);
    assert_eq!(made.len(), 1, "{}", h.state().status.text);
    assert_eq!(steps(&h), before + 1, "one undo step");
    assert!(made[0].1.hangs.is_some());
    assert!(h.state().status.error, "nothing over it holds it: {}", h.state().status.text);
}

/// The HVAC tab over the sample office in the three looks, to look at: run with `BIMCRAFT_HVAC_UI_DUMP` a folder.
#[test]
fn the_hvac_tab_in_three_looks() {
    let Ok(folder) = std::env::var("BIMCRAFT_HVAC_UI_DUMP") else { return };
    std::fs::create_dir_all(&folder).unwrap();
    for (name, dark, light_canvas) in [("light", false, false), ("dark", true, false), ("dark-ui-light-canvas", true, true)] {
        let mut h = app(include_str!("../../../../samples/hvac.txt"));
        h.ctx.set_theme(if dark { egui::ThemePreference::Dark } else { egui::ThemePreference::Light });
        h.state_mut().light_canvas = light_canvas;
        h.set_size(vec2(1600., 1000.));
        let coil = of(&h, Category::MechanicalEquipment)[0].0;
        h.state_mut().selection = vec![coil];
        h.run();
        press(&mut h, "HVAC");
        h.run();
        h.render().unwrap().save(std::path::Path::new(&folder).join(format!("hvac-{name}.png"))).unwrap();
    }
}
