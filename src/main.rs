#[allow(unused_imports)]
use std::io::{self, Write};
use std::process;

fn main() {
    loop {
        print!("$ ");
        io::stdout().flush().unwrap();

        let mut cmd = String::new();
        io::stdin().read_line(&mut cmd).unwrap();

        let mut tokens = cmd.trim().split(" ");

        match tokens.next() {
            Some("exit") => process::exit(0),
            Some("echo") => println!("{}", tokens.collect::<Vec<&str>>().join(" ")),
            cmd => println!("{}: command not found", cmd.unwrap()),
        }
    }
}
