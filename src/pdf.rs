use crate::drawing::*;
use eframe::egui::{Color32, Pos2};
use std::fmt::Write;

fn color(c: Color32) -> String {
    format!(
        "{:.3} {:.3} {:.3}",
        c.r() as f32 / 255.,
        c.g() as f32 / 255.,
        c.b() as f32 / 255.
    )
}
fn escape(t: &str) -> String {
    t.replace('°', " deg ")
        .chars()
        .map(|c| if c.is_ascii_graphic() { c } else { ' ' })
        .collect::<String>()
        .replace('\\', "\\\\")
        .replace('(', "\\(")
        .replace(')', "\\)")
}
pub fn render(d: &Drawing, view: usize, title: &str) -> Vec<u8> {
    let bounds = d.bounds();
    let scale = (790. / bounds.width()).min(470. / bounds.height()).min(1.3);
    let map = |p: Pos2| {
        let v = (p - bounds.center()) * scale;
        (421. + v.x, 300. - v.y)
    };
    let mut stream = format!(
        "{} rg 26 538 790 2 re f BT /F 18 Tf 26 554 Td (OpenFLOSIM    /    {}) Tj ET BT /F 11 Tf 26 29 Td ({}    |    Steady state    |    Educational drawing) Tj ET\n",
        color(INK),
        VIEWS[view],
        escape(title)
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
            Mark::Label(p, t, s, c) => {
                let (x, y) = map(*p);
                let size = s * scale;
                let width = t
                    .replace('°', " deg ")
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
                    "{} rg BT /F {size:.3} Tf {:.3} {:.3} Td ({}) Tj ET",
                    color(*c),
                    x - width / 2.,
                    y - size * 0.35,
                    escape(t)
                )
                .unwrap();
            }
        }
    }
    let mut pdf = String::from("%PDF-1.4\n");
    let mut xref = String::from("xref\n0 6\n0000000000 65535 f \n");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 842 595] /Resources << /Font << /F 4 0 R >> >> /Contents 5 0 R >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        format!("<< /Length {} >>\nstream\n{stream}endstream", stream.len()),
    ];
    for (i, obj) in objects.iter().enumerate() {
        writeln!(xref, "{:010} 00000 n ", pdf.len()).unwrap();
        writeln!(pdf, "{} 0 obj\n{obj}\nendobj", i + 1).unwrap();
    }
    let offset = pdf.len();
    write!(
        pdf,
        "{xref}trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{offset}\n%%EOF\n"
    )
    .unwrap();
    pdf.into_bytes()
}
