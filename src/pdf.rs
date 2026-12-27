use crate::drawing::*;
use crate::ui::theme::*;
use eframe::egui::{Color32, Pos2};
use std::fmt::Write;

fn color(c: Color32) -> String {
    // Export on white paper, independently of the dark workspace.
    let c = match c {
        PALE | CHROME | CANVAS | FIELD => Color32::WHITE,
        INK => Color32::from_rgb(34, 42, 54),
        BLUE => Color32::from_rgb(16, 93, 164),
        RED => Color32::from_rgb(180, 48, 33),
        TEAL => Color32::from_rgb(0, 110, 104),
        AMBER => Color32::from_rgb(148, 84, 8),
        other => other,
    };
    format!(
        "{:.3} {:.3} {:.3}",
        c.r() as f32 / 255.,
        c.g() as f32 / 255.,
        c.b() as f32 / 255.
    )
}
// Keep simple ASCII labels compact. Use embedded TrueType glyph IDs for
// Unicode and a ToUnicode CMap so engineering symbols survive copy/paste.
#[derive(Default)]
struct Glyphs(
    std::collections::BTreeMap<u16, char>,
    Option<ttf_parser::Face<'static>>,
);
impl Glyphs {
    fn encode(&mut self, t: &str) -> (&'static str, String) {
        if t.is_ascii() {
            return (
                "F",
                format!(
                    "({})",
                    t.replace('\\', "\\\\")
                        .replace('(', "\\(")
                        .replace(')', "\\)")
                ),
            );
        }
        let face = self.1.get_or_insert_with(|| {
            ttf_parser::Face::parse(epaint_default_fonts::UBUNTU_LIGHT, 0).unwrap()
        });
        let mut out = String::from("<");
        for c in t.chars() {
            let text = if face.glyph_index(c).is_some() {
                c.to_string()
            } else {
                format!("[U+{:04X}]", c as u32)
            };
            for ch in text.chars() {
                let id = face.glyph_index(ch).unwrap().0;
                self.0.insert(id, ch);
                write!(out, "{id:04X}").unwrap();
            }
        }
        out.push('>');
        ("U", out)
    }
    fn objects(&self) -> Vec<String> {
        let face = self.1.as_ref().unwrap();
        let mut widths = String::new();
        let mut map=String::from("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /OpenFLOSIM def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n");
        for group in self.0.iter().collect::<Vec<_>>().chunks(100) {
            writeln!(map, "{} beginbfchar", group.len()).unwrap();
            for &(&id, &ch) in group {
                let w = face.glyph_hor_advance(ttf_parser::GlyphId(id)).unwrap() as f32 * 1000.
                    / face.units_per_em() as f32;
                write!(widths, "{id} [{w:.2}] ").unwrap();
                write!(map, "<{id:04X}> <").unwrap();
                for unit in ch.encode_utf16(&mut [0; 2]) {
                    write!(map, "{unit:04X}").unwrap();
                }
                map.push_str(">\n");
            }
            map.push_str("endbfchar\n");
        }
        map.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend end\n");
        vec![
 "<< /Type /Font /Subtype /Type0 /BaseFont /Ubuntu-Light /Encoding /Identity-H /DescendantFonts [7 0 R] /ToUnicode 8 0 R >>".into(),
 format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Ubuntu-Light /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /CIDToGIDMap /Identity /FontDescriptor 9 0 R /W [{widths}] >>"),
 format!("<< /Length {} >>\nstream\n{map}endstream",map.len()),
 "<< /Type /FontDescriptor /FontName /Ubuntu-Light /Flags 32 /FontBBox [-500 -500 1500 1200] /ItalicAngle 0 /Ascent 930 /Descent -230 /CapHeight 700 /StemV 70 /FontFile2 10 0 R >>".into()]
    }
}
pub fn render(d: &Drawing, view: usize, title: &str) -> Vec<u8> {
    let bounds = d.bounds();
    let scale = (790. / bounds.width()).min(470. / bounds.height()).min(1.3);
    let map = |p: Pos2| {
        let v = (p - bounds.center()) * scale;
        (421. + v.x, 300. - v.y)
    };
    let mut glyphs = Glyphs::default();
    let (font, footer) = glyphs.encode(&format!(
        "{title}    |    Steady state    |    Educational drawing"
    ));
    let mut stream = format!(
        "{} rg 26 538 790 2 re f BT /F 18 Tf 26 554 Td (OpenFLOSIM    /    {}) Tj ET BT /{font} 11 Tf 26 29 Td {footer} Tj ET\n",
        color(INK),
        VIEWS[view],

    );
    for m in &d.0 {
        match m {
            Mark::Line(ps, ..) | Mark::Area(ps, ..) => {
                for (i, p) in ps.iter().enumerate() {
                    let (x, y) = map(*p);
                    write!(stream, "{x:.3} {y:.3} {} ", if i == 0 { "m" } else { "l" }).unwrap();
                }
                match m {
                    Mark::Line(_, c, w) => {
                        writeln!(stream, "{} RG {:.3} w S", color(*c), w * scale)
                    }
                    Mark::Area(_, f, c) => writeln!(
                        stream,
                        "{} rg {} RG {:.3} w h B",
                        color(*f),
                        color(*c),
                        1.4 * scale
                    ),
                    _ => unreachable!(),
                }
                .unwrap();
            }
            Mark::Label(p, t, s, c, _) => {
                let (x, y) = map(*p);
                let size = s * scale;
                let (font, text) = glyphs.encode(t);
                let width = t
                    .chars()
                    .map(|c| match c {
                        ' ' | '.' | 'i' | 'l' => 0.25,
                        'A'..='Z' => 0.68,
                        _ => 0.53,
                    })
                    .sum::<f32>()
                    * size;
                writeln!(
                    stream,
                    "{} rg BT /{font} {size:.3} Tf {:.3} {:.3} Td {text} Tj ET",
                    color(*c),
                    x - width / 2.,
                    y - size * 0.35,
                )
                .unwrap();
            }
        }
    }
    let mut pdf = b"%PDF-1.4\n".to_vec();
    use std::io::Write as _;
    let unicode = glyphs.1.is_some();
    let count = if unicode { 11 } else { 6 };
    let mut xref = format!("xref\n0 {count}\n0000000000 65535 f \n");
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 842 595] /Resources << /Font << /F 4 0 R /U 6 0 R >> >> /Contents 5 0 R >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        format!("<< /Length {} >>\nstream\n{stream}endstream", stream.len()),
    ];
    if unicode {
        objects.extend(glyphs.objects());
    } else {
        objects[2] = objects[2].replace(" /U 6 0 R", "");
    }
    for (i, obj) in objects.iter().enumerate() {
        writeln!(xref, "{:010} 00000 n ", pdf.len()).unwrap();
        writeln!(pdf, "{} 0 obj\n{obj}\nendobj", i + 1).unwrap();
    }
    if unicode {
        writeln!(xref, "{:010} 00000 n ", pdf.len()).unwrap();
        let bytes = epaint_default_fonts::UBUNTU_LIGHT;
        writeln!(
            pdf,
            "10 0 obj\n<< /Length {0} /Length1 {0} >>\nstream",
            bytes.len()
        )
        .unwrap();
        pdf.extend_from_slice(bytes);
        pdf.extend_from_slice(b"\nendstream\nendobj\n");
    }
    let offset = pdf.len();
    write!(
        pdf,
        "{xref}trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{offset}\n%%EOF\n"
    )
    .unwrap();
    pdf
}

#[test]
fn ascii_export_omits_font() {
    let d = crate::drawing::diagram(&flowsim::Project::example(), &Default::default(), 0, false);
    let bytes = render(&d, 0, "ASCII");
    assert!(bytes.len() < 30000);
    let text = std::str::from_utf8(&bytes).unwrap();
    assert!(!text.contains("/FontFile2") && !text.contains("/U 6"));
}
