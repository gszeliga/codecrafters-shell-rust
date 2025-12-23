use core::fmt;
#[allow(unused_imports)]
use std::io::{self, Write};
use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{self, Path},
    process::{self, Command},
};

fn main() {
    loop {
        print!("$ ");
        io::stdout().flush().unwrap();

        let mut cmd = String::new();
        io::stdin().read_line(&mut cmd).unwrap();

        let mut tokens = cmd.trim().split(" ");

        match builtin_cmd(tokens.next()) {
            Some(BuiltInCmd::Exit) => process::exit(0),
            Some(BuiltInCmd::Echo) => println!("{}", tokens.collect::<Vec<&str>>().join(" ")),
            Some(BuiltInCmd::Type) => match builtin_cmd(tokens.next()) {
                Some(BuiltInCmd::Unknown(v)) => match cmd_os_path(v) {
                    Some(cmd_os_path) => println!(
                        "{} is {}{}{}",
                        v,
                        cmd_os_path.path,
                        path::MAIN_SEPARATOR_STR,
                        cmd_os_path.command
                    ),
                    None => println!("{} not found", v),
                },
                Some(v) => println!("{} is a shell builtin", v),
                None => println!(),
            },
            Some(BuiltInCmd::Unknown(v)) => match cmd_os_path(v) {
                Some(cmd_os_path) => exec(cmd_os_path, tokens.collect()),
                None => println!("{}: command not found", v),
            },
            None => panic!(),
        }
    }
}

enum BuiltInCmd<'a> {
    Exit,
    Echo,
    Type,
    Unknown(&'a str),
}

impl fmt::Display for BuiltInCmd<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BuiltInCmd::Echo => write!(f, "echo"),
            BuiltInCmd::Exit => write!(f, "exit"),
            BuiltInCmd::Type => write!(f, "type"),
            BuiltInCmd::Unknown(_) => write!(f, "unknown"),
        }
    }
}

fn builtin_cmd(cmd: Option<&str>) -> Option<BuiltInCmd<'_>> {
    match cmd {
        Some(v) => match v {
            "exit" => Some(BuiltInCmd::Exit),
            "echo" => Some(BuiltInCmd::Echo),
            "type" => Some(BuiltInCmd::Type),
            v => Some(BuiltInCmd::Unknown(v)),
        },
        _ => None,
    }
}

struct CmdOsPath<'a> {
    command: &'a str,
    path: String,
}

fn cmd_os_path<'a>(cmd: &'a str) -> Option<CmdOsPath<'a>> {
    match env::var("PATH") {
        Ok(path) => env::split_paths(&path).find_map(|p| {
            let path_str = format!("{}", p.display());
            let cmd_path_str = format!("{}{}{}", path_str, path::MAIN_SEPARATOR_STR, cmd);
            let cmd_path = Path::new(&cmd_path_str);
            if cmd_path.try_exists().unwrap_or(false) && is_executable(cmd_path) {
                Some(CmdOsPath {
                    command: cmd,
                    path: path_str,
                })
            } else {
                None
            }
        }),
        Err(_) => None,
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

fn exec(cmd: CmdOsPath, args: Vec<&str>) {
    let output = Command::new(cmd.command)
        .args(args)
        .output()
        .expect("Command execution failed");
    if output.status.success() {
        print!("{}", String::from_utf8_lossy(&output.stdout))
    } else {
        eprint!("{}", String::from_utf8_lossy(&output.stderr))
    }
}
