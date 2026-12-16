use khatwa::analyze::analyze;
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let v: Vec<&str> = args.iter().map(String::as_str).collect();
    println!("{:?}", analyze(&v));
}
