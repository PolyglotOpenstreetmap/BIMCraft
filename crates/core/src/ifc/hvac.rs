//! Heating, ventilation and air conditioning in IFC: the units power and airflow are in, and the property sets of equipment, air
//! terminals, duct fittings and hangers, ducts and pipes. What a family calls its own goes in [`FAMILY_PARAMETERS`], under its
//! own names; what IFC4 has a property for goes in IFC's own set too. A unit's cooling capacity has none that fits (its sets ask
//! for the sensible and the latent apart), so it is in the family's set alone, an `IfcPowerMeasure`.
use super::*;
use crate::family::{Category, ConnectorKind, Domain, Family, Kind, Val};
use crate::runs::Geom;

impl Step {
    /// The units of power (W) and of airflow (m³/s), where a placed family says either: a file with neither is as it was.
    pub(super) fn hvac_units(&mut self, m: &Model) -> Vec<u64> {
        let mut names: BTreeSet<&str> = BTreeSet::new();
        for e in m.elements.values() {
            match e {
                Element::Component(c) => names.insert(&c.family),
                Element::Nested(n) => names.insert(&n.family),
                _ => continue,
            };
        }
        let says = |k: Kind| names.iter().filter_map(|n| m.families.get(*n)).any(|f| f.parameters.iter().any(|p| p.kind == k));
        let (power, airflow) = (says(Kind::Power), says(Kind::Airflow));
        let mut out = Vec::new();
        if power {
            out.push(self.add("IFCSIUNIT(*,.POWERUNIT.,$,.WATT.)"));
        }
        if airflow {
            let metre = self.add("IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.)");
            let second = self.add("IFCSIUNIT(*,.TIMEUNIT.,$,.SECOND.)");
            let cubed = self.add(format!("IFCDERIVEDUNITELEMENT(#{metre},3)"));
            let each = self.add(format!("IFCDERIVEDUNITELEMENT(#{second},-1)"));
            // IFC4.3 added the unit's name.
            let name = if self.schema == Schema::Ifc4x3 { ",$" } else { "" };
            out.push(self.add(format!("IFCDERIVEDUNIT((#{cubed},#{each}),.VOLUMETRICFLOWRATEUNIT.,${name})")));
        }
        out
    }

    fn enumerated(&mut self, name: &str, value: &str) -> u64 {
        self.add(format!("IFCPROPERTYENUMERATEDVALUE({},$,(IFCLABEL({})),$)", s(name), s(value)))
    }

    /// The property sets of `ent`, component `id` of family `f`, whose parameters are `values` and whose type is `reference`.
    pub(super) fn hvac_component(&mut self, ent: u64, id: Id, f: &Family, values: &BTreeMap<String, Val>, reference: &str) {
        let props = self.family_property_ids(&family_metadata::properties(f, values, false));
        if !props.is_empty() {
            self.define(ent, FAMILY_PARAMETERS, &props, (HVAC_PSET, HVAC_DEFINES), id);
        }
        let set = match f.category {
            Category::MechanicalEquipment => "Pset_UnitaryEquipmentTypeCommon",
            Category::DuctFitting => "Pset_DuctFittingTypeCommon",
            Category::Diffuser => "Pset_AirTerminalTypeCommon",
            _ => return,
        };
        let common = [self.typed_property("Reference", "IFCIDENTIFIER", &s(reference))];
        self.define(ent, set, &common, (HVAC_COMMON, HVAC_COMMON_DEFINES), id);
        if f.category != Category::Diffuser {
            return;
        }
        // Which way the air goes is its duct connector's to say.
        let mut props = Vec::new();
        let domain = f.connectors.iter().find(|c| c.kind == ConnectorKind::Duct).and_then(|c| c.domain);
        let air = match domain {
            Some(Domain::Supply) => Some("SUPPLYAIR"),
            Some(Domain::Return) => Some("RETURNAIR"),
            Some(Domain::Exhaust) => Some("EXHAUSTAIR"),
            Some(_) => Some("OTHER"),
            None => None,
        };
        if let Some(air) = air {
            props.push(self.enumerated("AirflowType", air));
        }
        let flow = f.parameters.iter().find(|p| p.kind == Kind::Airflow).and_then(|p| values.get(&p.name));
        if let Some(Val::Number(x)) = flow {
            props.push(self.typed_property("AirFlowRate", "IFCVOLUMETRICFLOWRATEMEASURE", &ratio(x / 3600.0)));
        }
        if !props.is_empty() {
            self.define(ent, "Pset_AirTerminalOccurrence", &props, (HVAC_OCCURRENCE, HVAC_OCCURRENCE_DEFINES), id);
        }
    }

    /// IFC's own property sets of `ent`, run `id`: a duct's section, and how a pipe falls and where its underside inside starts.
    pub(super) fn hvac_run(&mut self, ent: u64, id: Id, e: &Element, g: &Geom, type_name: &str) {
        match e {
            Element::Duct(_) => {
                let mut props = vec![
                    self.typed_property("Reference", "IFCIDENTIFIER", &s(type_name)),
                    self.enumerated("Shape", if g.round { "ROUND" } else { "RECTANGULAR" }),
                    self.typed_property("NominalDiameterOrWidth", "IFCPOSITIVELENGTHMEASURE", &real(g.width)),
                ];
                if !g.round {
                    props.push(self.typed_property("NominalHeight", "IFCPOSITIVELENGTHMEASURE", &real(g.depth)));
                }
                self.define(ent, "Pset_DuctSegmentTypeCommon", &props, (HVAC_COMMON, HVAC_COMMON_DEFINES), id);
            }
            // The fall over the length, which IFC takes only over zero: a level pipe says none.
            Element::Pipe(_) if !g.vertical() && (g.a[2] - g.b[2]).abs() > 1e-6 => {
                let fall = (g.a[2] - g.b[2]).abs() / g.plan_length();
                let props = [self.typed_property("Gradient", "IFCPOSITIVERATIOMEASURE", &ratio(fall))];
                self.define(ent, "Pset_PipeSegmentOccurrence", &props, (HVAC_OCCURRENCE, HVAC_OCCURRENCE_DEFINES), id);
            }
            _ => {}
        }
    }
}
