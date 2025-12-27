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
            Some(BuiltInCmd::Pwd) => {
                if let Ok(pwd) = env::current_dir() {
                    println!("{}", pwd.display())
                }
            }
            Some(BuiltInCmd::Cd) => {
                if let Some(path) = tokens.next().map(Path::new) {
                    if path.try_exists().unwrap_or(false) {
                        env::set_current_dir(path).expect("Failed to set current dir")
                    } else {
                        println!("cd: {}: No such file or directory", path.display())
                    }
                }
            }
            Some(BuiltInCmd::Type) => match BuiltInCmd::from(tokens.next()) {
                Some(BuiltInCmd::Unknown(cmd)) => match OsCmd::from(cmd) {
                    Some(os_cmd) => println!("{} is {}", cmd, os_cmd.as_string()),
                    None => println!("{} not found", cmd),
                },
                Some(v) => println!("{} is a shell builtin", v),
                None => println!(),
            },
            Some(BuiltInCmd::Unknown(cmd)) => match OsCmd::from(cmd) {
                Some(os_cmd) => os_cmd.exec(tokens.collect()),
                None => println!("{}: command not found", cmd),
            },
            None => panic!(),
        }
    }
}

enum BuiltInCmd<'a> {
    Exit,
    Echo,
    Type,
    Pwd,
    Cd,
    Unknown(&'a str),
}

impl fmt::Display for BuiltInCmd<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BuiltInCmd::Echo => write!(f, "echo"),
            BuiltInCmd::Exit => write!(f, "exit"),
            BuiltInCmd::Type => write!(f, "type"),
            BuiltInCmd::Pwd => write!(f, "pwd"),
            BuiltInCmd::Cd => write!(f, "cd"),
            BuiltInCmd::Unknown(_) => write!(f, "unknown"),
        }
    }
}

impl<'a> BuiltInCmd<'a> {
    fn from(cmd: Option<&'a str>) -> Option<Self> {
        match cmd {
            Some(cmd) => match cmd {
                "exit" => Some(BuiltInCmd::Exit),
                "echo" => Some(BuiltInCmd::Echo),
                "type" => Some(BuiltInCmd::Type),
                "pwd" => Some(BuiltInCmd::Pwd),
                "cd" => Some(BuiltInCmd::Cd),
                _ => Some(BuiltInCmd::Unknown(cmd)),
            },
            _ => None,
        }
    }
}

#[derive(Debug)]
struct OsCmd<'a> {
    command: &'a str,
    path: String,
}

impl<'a> OsCmd<'a> {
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

    fn as_string(&self) -> String {
        format!("{}{}{}", self.path, path::MAIN_SEPARATOR_STR, self.command)
    }

    fn from(cmd: &'a str) -> Option<Self> {
        match env::var("PATH") {
            Ok(path) => env::split_paths(&path).find_map(|p| {
                let path_str = format!("{}", p.display());
                let cmd_path_str = format!("{}{}{}", path_str, path::MAIN_SEPARATOR_STR, cmd);
                let cmd_path = Path::new(&cmd_path_str);
                if cmd_path.try_exists().unwrap_or(false) && Self::is_executable(cmd_path) {
                    Some(OsCmd {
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
}
