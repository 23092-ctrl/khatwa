use khatwa::analyze::analyze;
use khatwa::datagen::{Rng, TEMPLATES};
use khatwa::line::normalize;
fn main() {
    let name = std::env::args().nth(1).unwrap();
    let t = TEMPLATES.iter().find(|t| t.name == name).unwrap();
    let mut r = Rng::new(7);
    for _ in 0..12 {
        let Some((b, c, w)) = (t.make)(&mut r) else { continue };
        let (b, c, w) = (normalize(&b), normalize(&c), normalize(&w));
        let rc = analyze(&[&b, &c]);
        let rw = analyze(&[&b, &w]);
        println!("{b} | {c}: {:?} | {w}: {:?}", rc.lines[1].verdict, rw.lines[1].verdict);
    }
}
