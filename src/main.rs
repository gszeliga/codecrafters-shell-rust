use core::fmt;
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

        match cmd_type(tokens.next()) {
            Some(CmdType::Exit) => process::exit(0),
            Some(CmdType::Echo) => println!("{}", tokens.collect::<Vec<&str>>().join(" ")),
            Some(CmdType::Type) => match cmd_type(tokens.next()) {
                Some(CmdType::Unknown(v)) => println!("{} not found", v),
                Some(v) => println!("{} is a shell builtin", v),
                None => println!(),
            },
            Some(CmdType::Unknown(v)) => println!("{}: command not found", v),

            None => panic!(),
        }
    }
}

enum CmdType<'a> {
    Exit,
    Echo,
    Type,
    Unknown(&'a str),
}

impl fmt::Display for CmdType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CmdType::Echo => write!(f, "echo"),
            CmdType::Exit => write!(f, "exit"),
            CmdType::Type => write!(f, "type"),
            CmdType::Unknown(_) => write!(f, "unknown"),
        }
    }
}

fn cmd_type(cmd: Option<&str>) -> Option<CmdType<'_>> {
    match cmd {
        Some(v) => match v {
            "exit" => Some(CmdType::Exit),
            "echo" => Some(CmdType::Echo),
            "type" => Some(CmdType::Type),
            v => Some(CmdType::Unknown(v)),
        },
        _ => None,
    }
}
