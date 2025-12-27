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

        match BuiltInCmd::from(tokens.next()) {
            Some(BuiltInCmd::Exit) => process::exit(0),
            Some(BuiltInCmd::Echo) => println!("{}", tokens.collect::<Vec<&str>>().join(" ")),
            Some(BuiltInCmd::PWd) => {
                if let Ok(pwd) = env::current_dir() {
                    println!("{}", pwd.display())
                }
            }
            Some(BuiltInCmd::Type) => match BuiltInCmd::from(tokens.next()) {
                Some(BuiltInCmd::Unknown(v)) => match CmdOsPath::from(v) {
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
            Some(BuiltInCmd::Unknown(v)) => match CmdOsPath::from(v) {
                Some(cmd_os_path) => cmd_os_path.exec(tokens.collect()),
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
    PWd,
    Unknown(&'a str),
}

impl fmt::Display for BuiltInCmd<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BuiltInCmd::Echo => write!(f, "echo"),
            BuiltInCmd::Exit => write!(f, "exit"),
            BuiltInCmd::Type => write!(f, "type"),
            BuiltInCmd::PWd => write!(f, "pwd"),
            BuiltInCmd::Unknown(_) => write!(f, "unknown"),
        }
    }
}

impl<'a> BuiltInCmd<'a> {
    fn from(cmd: Option<&'a str>) -> Option<Self> {
        match cmd {
            Some(v) => match v {
                "exit" => Some(BuiltInCmd::Exit),
                "echo" => Some(BuiltInCmd::Echo),
                "type" => Some(BuiltInCmd::Type),
                "pwd" => Some(BuiltInCmd::PWd),
                v => Some(BuiltInCmd::Unknown(v)),
            },
            _ => None,
        }
    }
}

#[derive(Debug)]
struct CmdOsPath<'a> {
    command: &'a str,
    path: String,
}

impl<'a> CmdOsPath<'a> {
    fn exec(&self, args: Vec<&'a str>) {
        let output = Command::new(self.command)
            .args(args)
            .output()
            .expect("Command execution failed");
        if output.status.success() {
            print!("{}", String::from_utf8_lossy(&output.stdout))
        } else {
            eprint!("{}", String::from_utf8_lossy(&output.stderr))
        }
    }

    fn from(cmd: &'a str) -> Option<Self> {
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
