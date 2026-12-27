//! McCabe–Thiele design at the solved product specifications.
//! Total condenser, partial reboiler, q = 1, constant relative volatility and molar overflow.
use super::*;

struct Design {
    minimum: f64,
    intersection: f64,
    feed: Option<usize>,
    steps: Vec<[f64; 2]>,
}

fn design([b, z, d]: [f64; 3], alpha: f64, reflux: f64) -> Result<Design, String> {
    if !(0. < b && b < z && z < d && d < 1. && alpha > 1. && reflux >= 0.) {
        return Err(
            "The light key must be enriched overhead. Check the product fractions and volatility."
                .into(),
        );
    }
    let pinch = equilibrium(z, alpha);
    let minimum = ((d - pinch) / (pinch - z)).max(0.);
    if reflux <= minimum {
        return Err(format!(
            "Increase reflux above R min = {minimum:.4} to avoid a pinch."
        ));
    }
    let rect = |x: f64| (reflux * x + d) / (reflux + 1.);
    let intersection = rect(z);
    let mut stages = Design {
        minimum,
        intersection,
        feed: None,
        steps: vec![[d, d]],
    };
    let mut y = d;
    for i in 1..=500 {
        let x = y / (alpha - (alpha - 1.) * y);
        stages.steps.push([x, y]);
        if x <= z && stages.feed.is_none() {
            stages.feed = Some(i);
        }
        if x <= b + 1e-11 {
            return Ok(stages);
        }
        y = if x >= z {
            rect(x)
        } else {
            b + (x - b) * (intersection - b) / (z - b)
        };
        stages.steps.push([x, y]);
    }
    Err("Over 500 stages. Check separation targets and reflux.".into())
}
fn equilibrium(x: f64, alpha: f64) -> f64 {
    alpha * x / (1. + (alpha - 1.) * x)
}

pub struct Panel {
    pub open: bool,
    index: usize,
    reflux: f64,
    alpha: f64,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            open: false,
            index: 0,
            reflux: 3.,
            alpha: 2.4,
        }
    }
}

impl Panel {
    pub fn show(&mut self, ctx: &Context, p: &Project, r: &Solution) {
        if !self.open {
            return;
        }
        let mut open = true;
        Window::new("Binary column design").open(&mut open).default_width(500.).vscroll(true).show(ctx,|ui|{
        let cols:Vec<_>=p.units.iter().enumerate().filter(|(_,u)|u.kind==Kind::Column).collect();
        if cols.is_empty()||r.failed()||r.states.len()!=p.streams.len(){
            ui.label("Solve a flowsheet containing a binary distillation column. Try the Distillation example.");return;
        }
        self.index=self.index.min(cols.len()-1);
        ComboBox::from_label("Column").selected_text(&cols[self.index].1.tag).show_ui(ui,|ui|{
            for (i,(_,u)) in cols.iter().enumerate(){ui.selectable_value(&mut self.index,i,&u.tag);}
        });
        let (i,u)=cols[self.index];
        let a=p.inputs(i);let o=p.outputs(i);
        if a.len()!=1||o.len()!=2{return;}
        let w=[o[1],a[0],o[0]].map(|j|r.states[j].mix.unwrap_or_default());
        if w[1].iter().filter(|v|**v>0.).count()!=2||!p.data.molar(w[1]){
            ui.label("Use a binary feed and specify both molar masses.");return;
        }
        let x=w.map(|v|convert(v,true,p.data.mw));
        let Some(k)=(0..p.names.len()).find(|&j|x[2][j]>x[1][j]) else{ui.label("A light key must be enriched overhead.");return;};
        let fractions=x.map(|v|v[k]);let [b,z,d]=fractions;
        ui.label(format!("{}   •   Mole fractions    xB {b:.4}    zF {z:.4}    xD {d:.4}",p.names[k]));
        ui.horizontal_wrapped(|ui|{
            ui.add(DragValue::new(&mut self.reflux).prefix("Reflux ratio  ").speed(0.05).range(0.0..=1000.));
            if u.spec.product.is_some(){
                ui.add(DragValue::new(&mut self.alpha).prefix("Relative volatility  ").speed(0.01).range(1.001..=1000.));
            }else{ui.label(format!("Relative volatility   {:.3}",u.spec.volatility));}
        });
        let alpha=if u.spec.product.is_some(){self.alpha}else{u.spec.volatility};
        ui.weak("McCabe–Thiele sizing at the solved compositions. Saturated liquid feed, constant molar overflow, total condenser. This study leaves the flowsheet unchanged.");
        let stages=match design(fractions,alpha,self.reflux){Ok(x)=>x,Err(msg)=>{ui.colored_label(RED,msg);return;}};
        let n=stages.steps.len()/2;
        ui.separator();
        ui.strong(format!("{n} ideal stages including reboiler    •    Feed stage {}    •    R min {:.3}",stages.feed.unwrap_or(n),stages.minimum));
        let e=&u.equipment;
        if matches!(e.variant,Variant::Packed|Variant::Structured){
            ui.label(format!("Packing height {:.2} m at {:.2} m per ideal stage",e.stage_pitch*(n-1) as f64,e.stage_pitch));
        }else{ui.label(format!("{} ideal trays above the reboiler",n-1));}
        let side=ui.available_width().min(335.);
        let (rect,_)=ui.allocate_exact_size(Vec2::splat(side),Sense::hover());
        let plot=rect.shrink(10.);
        let at=|[x,y]:[f64;2]|pos2(plot.left()+plot.width()*x as f32,plot.bottom()-plot.height()*y as f32);
        let paint=ui.painter();
        for i in 0..=10{
            let x=i as f64/10.;
            for (a,b) in [([x,0.],[x,1.]),([0.,x],[1.,x])]{paint.line_segment([at(a),at(b)],Stroke::new(0.6_f32,LINE));}
        }
        paint.line_segment([at([0.,0.]),at([1.,1.])],Stroke::new(1_f32,Color32::GRAY));
        paint.line_segment([at([z,0.]),at([z,stages.intersection])],Stroke::new(1_f32,TEAL));
        paint.add(Shape::line([[b,b],[z,stages.intersection],[d,d]].map(at).to_vec(),Stroke::new(1.8_f32,TEAL)));
        paint.add(Shape::line((0..=100).map(|i|{let x=i as f64/100.;at([x,equilibrium(x,alpha)])}).collect(),Stroke::new(2_f32,BLUE)));
        paint.add(Shape::line(stages.steps.into_iter().map(at).collect(),Stroke::new(1.4_f32,Color32::from_rgb(184,86,17))));
        ui.label("Liquid x →    Vapour y ↑    Both axes run from 0 to 1.");
        ui.horizontal_wrapped(|ui|{ui.colored_label(BLUE,"Equilibrium");ui.colored_label(TEAL,"Operating lines");ui.colored_label(Color32::from_rgb(184,86,17),"Ideal stages");});
    });
        self.open = open;
    }
}
#[test]
fn reflux_and_limits() {
    let f = [0.1, 0.5, 0.9];
    assert!(design(f, 2., 1.).is_err());
    let a = design(f, 2., 2.).unwrap();
    let b = design(f, 2., 100.).unwrap();
    assert!((a.minimum - 1.4).abs() < 1e-8);
    assert!(a.steps.len() > b.steps.len());
    assert_eq!(b.steps.len() / 2, 7);
    assert!(a.feed.is_some());
}
