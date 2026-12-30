use lightcraft_pipeline::{SourceInfo, finish::base_tone};
fn main(){ let info=SourceInfo{raw:true,..Default::default()}; let t=base_tone(&Default::default(),&info,1.0);
 for i in 0..=52{let e=-10.0+i as f32*0.25; print!("{:.5},",t.apply(e.exp2()));} println!(); for e in [-3.0f32,-2.0,-1.0,0.0]{let y=(e+0.0).exp2(); println!("{e} {}",255.0*lightcraft_color::transfer::linear_to_srgb(t.apply(y)));} }
