use core::fmt;
#[allow(unused_imports)]
use std::io::{self, Write};
use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{self, Path, MAIN_SEPARATOR_STR},
    process,
};

fn main() {
    loop {
        print!("$ ");
        io::stdout().flush().unwrap();

        let mut cmd = String::new();
        io::stdin().read_line(&mut cmd).unwrap();

        let mut tokens = cmd.trim().split(" ");

        match builtin_cmd(tokens.next()) {
            Some(CmdType::Exit) => process::exit(0),
            Some(CmdType::Echo) => println!("{}", tokens.collect::<Vec<&str>>().join(" ")),
            Some(CmdType::Type) => match builtin_cmd(tokens.next()) {
                Some(CmdType::Unknown(v)) => match os_path_cmd(v) {
                    Some(os_path) => println!("{} is {}", v, os_path),
                    None => println!("{} not found", v),
                },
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

fn builtin_cmd(cmd: Option<&str>) -> Option<CmdType<'_>> {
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

fn os_path_cmd(cmd: &str) -> Option<String> {
    match env::var("PATH") {
        Ok(path) => env::split_paths(&path).find_map(|p| {
            let cmd_path_str = format!("{}{}{}", p.display(), path::MAIN_SEPARATOR_STR, cmd);
            let cmd_path = Path::new(&cmd_path_str);
            if cmd_path.try_exists().unwrap_or(false) && is_executable(cmd_path) {
                Some(cmd_path_str)
            } else {
                None
            }
        }),
        Err(e) => None,
    }
}

fn is_executable(path: &Path) -> bool {
    if let Ok(metadata) = fs::metadata(path) {
        let mode = metadata.permissions().mode();
        // Check if any execute bit is set (owner, group, or other)
        (mode & 73) != 0 //001 001 001
    } else {
        false
    }
}
