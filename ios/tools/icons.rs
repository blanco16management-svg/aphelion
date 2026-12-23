// Makes App/Look/IconData.swift: rustc --edition 2024 ios/tools/icons.rs -o /tmp/icons && /tmp/icons > ios/App/Look/IconData.swift
mod ui { #[derive(Clone, Copy, Debug)] pub enum Op { Move(f64,f64), Line(f64,f64), Curve([f64;6]), Close } }
#[path = "../../src/icons.rs"] mod icons;
fn main(){
  let src=include_str!("../../src/icons.rs");
  let names:Vec<String>=src.lines().filter_map(|l|l.trim().strip_prefix("(\"")).filter_map(|l|l.split_once("\", \"")).map(|x|x.0.to_string()).collect();
  if std::env::args().nth(1).as_deref()==Some("svg"){ println!("const ICON={{"); for n in &names { println!("{:?}:{:?},",n,icons::svg(n,20)); } println!("}};"); }
  else { println!("// Made from the desktop's src/icons.rs by ios/tools. Do not edit by hand.\n// Each part: \"!\" fills, \"~\" outlines. Then M x y, L x y, C x1 y1 x2 y2 x y and Z on a 20 by 20 grid.\nenum IconData {{\n    static let all: [String: String] = ["); let n=|v:f64|{let v=(v*100.0).round()/100.0;format!("{v}")};
    for name in &names { let s:Vec<String>=icons::get(name).into_iter().map(|(f,ops)|{ let d:Vec<String>=ops.iter().map(|o|match *o{ui::Op::Move(x,y)=>format!("M {} {}",n(x),n(y)),ui::Op::Line(x,y)=>format!("L {} {}",n(x),n(y)),ui::Op::Curve(c)=>format!("C {}",c.map(n).join(" ")),ui::Op::Close=>"Z".into()}).collect(); format!("{} {}",if f {"!"} else {"~"},d.join(" "))}).collect(); println!("        {:?}: {:?},",name,s.join(" ")); }
    println!("    ]\n}}"); }
}
