fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    println!("{:?}", khatwa::diagnose::diagnose(&a[0], &a[1]));
}
