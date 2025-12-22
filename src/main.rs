#[allow(unused_imports)]
use std::io::{self, Write};

fn main() {
    print!("$ ");
    io::stdout().flush().unwrap();

    let mut cmd = String::new();
    io::stdin().read_line(&mut cmd).unwrap();

    let msg = format!("{}: command not found", cmd.trim());

    println!("{msg}");
}
