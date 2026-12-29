//! Writes library/scene33.f32: `cargo run --release --example untone -- ../library/scene33.f32`
//! 33^3 sRGB grid -> scene-linear XYZ (D65), through the inverse of LightCraft's default tone curve
use lightcraft_pipeline::{OutputSpace,default_tone,light_v3::prophoto_matrices};
fn mul(m:&[[f32;3];3],d:[f32;3])->[f32;3]{std::array::from_fn(|r|m[r][0]*d[0]+m[r][1]*d[1]+m[r][2]*d[2])}
fn main(){let n:usize=33; let c=default_tone::curve(0.0).unwrap(); let (to,from)=prophoto_matrices();
 let inv=|y:f32|{let y=(y*0.996).clamp(0.,0.996);let(mut a,mut b)=(0f32,16f32);for _ in 0..60{let m=(a+b)/2.;if c.apply(m)<y{a=m}else{b=m}}(a+b)/2.};
 let fw=OutputSpace::Srgb.from_working().map(|r|r.map(f64::from)); let w=lightcraft_color::Mat3(fw).inverse().unwrap();
 eprintln!("grey: {:?}",[0.1f32,0.25,0.5,0.75,0.9,1.0].map(|v|{let l=((v+0.055)/1.055).powf(2.4);(v,inv(l))}));
 let mut o=vec![]; for r in 0..n{for g in 0..n{for b in 0..n{let e=[r,g,b].map(|v|{let v=v as f64/(n-1) as f64;if v<=0.04045{v/12.92}else{((v+0.055)/1.055).powf(2.4)}});
  let d=w.apply(e).map(|v|v as f32); let p=mul(&to,d).map(|v|v.max(0.)); let hi=(0..3).max_by(|a,b|p[*a].total_cmp(&p[*b])).unwrap(); let lo=(0..3).min_by(|a,b|p[*a].total_cmp(&p[*b])).unwrap(); let(a,b2)=(p[hi],p[lo]); let(ia,ib)=(inv(a),inv(b2));
  let q:[f32;3]=std::array::from_fn(|k|if a>b2{ib+(ia-ib)*(p[k]-b2)/(a-b2)}else{ia}); let q=mul(&from,q); for v in q{o.extend_from_slice(&v.to_le_bytes());}}}} std::fs::write(std::env::args().nth(1).unwrap(),o).unwrap();}
