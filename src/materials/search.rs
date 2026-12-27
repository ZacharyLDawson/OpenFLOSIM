use super::*;
use std::sync::OnceLock;

pub struct Record {
    pub material: Material,
    pub gas: bool,
    name: String,
    keys: Vec<String>,
}

impl Record {
    pub fn exact(&self, query: &str) -> bool {
        let q = normalise(query);
        !q.is_empty() && (q == self.name || self.keys.contains(&q))
    }
}
fn normalise(text: &str) -> String {
    text.trim()
        .chars()
        .map(|c| match c {
            '₀'..='₉' => (b'0' + (c as u32 - '₀' as u32) as u8) as char,
            '–' | '−' => '-',
            _ => c.to_ascii_lowercase(),
        })
        .collect()
}

fn library() -> &'static Vec<Record> {
    static INDEX: OnceLock<Vec<Record>> = OnceLock::new();
    INDEX.get_or_init(|| {
        // Gas Cp at 298.15 K, NIST Chemistry WebBook, CAS identifiers below.
        // Convert J/(mol K) to kJ/(kg K). Liquid properties remain unspecified.
        let gases = [
            ("74-82-8 · CH4", 35.69),
            ("74-84-0 · C2H6", 52.49),
            ("74-98-6 · C3H8", 73.60),
            ("106-97-8 · C4H10", 98.49),
        ];
        let gas_entries = gases.into_iter().enumerate().map(|(i, (reference, cp))| {
            let (name, _, _, _, mw) = thermo::HC[i];
            Material {
                name: name.into(),
                reference: reference.into(),
                mw,
                cp: cp / mw,
                ..Default::default()
            }
        });
        catalog()
            .iter()
            .cloned()
            .chain(gas_entries)
            .map(|material| {
                let name = normalise(&material.name);
                let mut keys: Vec<_> = material.reference.split('·').map(normalise).collect();
                if let Some(alias) = name.strip_prefix("n-") {
                    keys.push(alias.to_owned());
                }
                if ["pentane", "hexane", "heptane", "octane"].contains(&name.as_str()) {
                    keys.push(format!("n-{name}"));
                }
                Record {
                    gas: material.rho == 0.,
                    name,
                    keys,
                    material,
                }
            })
            .collect()
    })
}

pub fn find(query: &str) -> Vec<&'static Record> {
    let q = normalise(query);
    let mut hits = Vec::new();
    for row in library() {
        let rank = if q.is_empty() || row.name == q {
            0
        } else if row.keys.contains(&q) {
            1
        } else if row.name.starts_with(&q) {
            2
        } else if row
            .name
            .split([' ', '-', '('])
            .any(|word| word.starts_with(&q))
        {
            3
        } else if row.keys.iter().any(|k| k.starts_with(&q)) {
            4
        } else if row.name.contains(&q) || row.keys.iter().any(|k| k.contains(&q)) {
            5
        } else {
            continue;
        };
        hits.push((rank, row));
    }
    if !q.is_empty() {
        hits.sort_by_key(|(rank, row)| (*rank, row.name.len(), row.name.as_str()));
    }
    hits.into_iter().map(|(_, row)| row).collect()
}

#[test]
fn exact_gas_identity_and_liquid_search() {
    for q in [" Ethane ", "ETHANE", "C₂H₆", "C2H6", "74-84-0"] {
        let m = &find(q)[0].material;
        assert_eq!(m.name, "Ethane");
        assert_eq!(m.rho, 0.);
        assert!((m.mw * m.cp - 52.49).abs() < 1e-6);
        let mut p = Project::default();
        p.add_material(m).unwrap();
        assert!(p.valid());
    }
    assert_eq!(find("methane")[0].material.name, "Methane");
    assert_eq!(find("Water")[0].material.name, "Water");
    assert_eq!(find("n-hexane")[0].name, "hexane");
    assert!(find("not even a compound").is_empty());
}
