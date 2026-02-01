use core::fmt;
use std::{
    env, fs,
    io::{pipe, BufReader, Read, Stdin, Write},
    path::{self, Path},
    process::{self, Command, Stdio},
};

use std::io::BufRead;

use std::os::unix::fs::PermissionsExt;

pub trait BuiltInCmdHandler {
    fn handler(&self) -> fn(Vec<&String>) -> CmdOutput;
}

pub enum BuiltInCmd<'a> {
    Exit,
    Echo,
    Type,
    Pwd,
    Cd,
    Unknown(&'a String),
}

pub struct CmdOutput {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

const EMPTY_CMD_OUTPUT: CmdOutput = CmdOutput {
    stdout: Vec::new(),
    stderr: Vec::new(),
};

impl CmdOutput {
    fn empty() -> CmdOutput {
        EMPTY_CMD_OUTPUT
    }

    fn stdout(v: Vec<u8>) -> CmdOutput {
        CmdOutput {
            stdout: v,
            stderr: Vec::new(),
        }
    }

    pub fn stderr(v: Vec<u8>) -> CmdOutput {
        CmdOutput {
            stdout: Vec::new(),
            stderr: v,
        }
    }

    pub fn print_stdout(&self) {
        if !self.stdout.is_empty() {
            let stdout = String::from_utf8_lossy(&self.stdout);

            if stdout.ends_with("\n") {
                print!("{}", stdout)
            } else {
                println!("{}", stdout)
            }
        }
    }

    pub fn print_stderr(&self) {
        if !self.stderr.is_empty() {
            let stderr = String::from_utf8_lossy(&self.stderr);

            if stderr.ends_with("\n") {
                print!("{}", stderr)
            } else {
                println!("{}", stderr)
            }
        }
    }
}

impl<'a> BuiltInCmdHandler for BuiltInCmd<'a> {
    fn handler(&self) -> fn(Vec<&String>) -> CmdOutput {
        match self {
            BuiltInCmd::Exit => BuiltInCmd::handle_exit,
            BuiltInCmd::Echo => BuiltInCmd::handle_echo,
            BuiltInCmd::Pwd => BuiltInCmd::handle_pwd,
            BuiltInCmd::Cd => BuiltInCmd::handle_cd,
            BuiltInCmd::Type => BuiltInCmd::handle_type,
            _ => panic!("Undefined handler"),
        }
    }
}

impl<'a> fmt::Display for BuiltInCmd<'a> {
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
    pub fn from(cmd: Option<&'a String>) -> Option<Self> {
        match cmd {
            Some(s) => match s.as_str() {
                "exit" => Some(BuiltInCmd::Exit),
                "echo" => Some(BuiltInCmd::Echo),
                "type" => Some(BuiltInCmd::Type),
                "pwd" => Some(BuiltInCmd::Pwd),
                "cd" => Some(BuiltInCmd::Cd),
                _ => Some(BuiltInCmd::Unknown(s)),
            },
            _ => None,
        }
    }

    fn handle_exit(_: Vec<&String>) -> CmdOutput {
        process::exit(0);
    }

    fn handle_echo(tokens: Vec<&String>) -> CmdOutput {
        let stdout = tokens
            .iter()
            .map(|v| (**v).to_string())
            .collect::<Vec<String>>()
            .join(" ");

        CmdOutput::stdout(stdout.into_bytes())
    }

    fn handle_pwd(_: Vec<&String>) -> CmdOutput {
        if let Ok(pwd) = env::current_dir() {
            CmdOutput::stdout(format!("{}", pwd.display()).into_bytes())
        } else {
            CmdOutput::empty()
        }
    }

    fn handle_cd(tokens: Vec<&String>) -> CmdOutput {
        if let Some(path) = tokens.first().map(Path::new) {
            if path.eq("~") && let Some(home) = env::home_dir() {
                env::set_current_dir(home).expect("Failed to set home");
                CmdOutput::empty()
            } else if path.try_exists().unwrap_or(false) {
                env::set_current_dir(path).expect("Failed to set current directory");
                CmdOutput::empty()
            } else {
                CmdOutput::stderr(format!("cd: {}: No such file or directory", path.display()).into_bytes())
            }
        } else {
            CmdOutput::empty()
        }
    }

    fn handle_type(tokens: Vec<&String>) -> CmdOutput {
        match BuiltInCmd::from(Option::map(tokens.first(), |v| *v)) {
            Some(BuiltInCmd::Unknown(cmd)) => match OsCmd::from(cmd) {
                Some(os_cmd) => {
                    CmdOutput::stdout(format!("{} is {}", cmd, os_cmd.as_string()).into_bytes())
                }
                None => CmdOutput::stderr(format!("{} not found", cmd).into_bytes()),
            },
            Some(cmd) => CmdOutput::stdout(format!("{} is a shell builtin", cmd).into_bytes()),
            None => CmdOutput::empty(),
        }
    }
}

#[derive(Debug)]
pub struct OsCmd<'a> {
    command: &'a str,
    path: String,
}

impl<'a> OsCmd<'a> {
    pub fn exec(&self, args: Vec<&String>, pipeline: Option<Vec<u8>>) -> CmdOutput {
        match pipeline {
            Some(stdin) => {
                let mut cmd = Command::new(self.command)
                    .args(args)
                    .stdin(Stdio::piped())
                    .spawn()
                    .expect("Command execution failed");

                cmd.stdin.take().unwrap().write_all(&stdin).unwrap();

                let output = cmd.wait_with_output().unwrap();

                CmdOutput {
                    stdout: output.stdout,
                    stderr: output.stderr,
                }
            }
            None => {
                let child = Command::new(self.command)
                    .args(args)
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .expect("Command execution failed");

                let mut stdout = child.stdout.unwrap();
                let mut stderr = child.stderr.unwrap();

                let reader = BufReader::new(&mut stdout);
                let mut stdout_lines: Vec<u8> = Vec::new();

                stdout.read_to_end(&mut stdout_lines);

                // No EOF :/ blocks the whole thing
                // for line in reader.lines() {
                //     if let Ok(mut l) = line {
                //         unsafe {
                //             stdout_lines.append(l.as_mut_vec());
                //         }
                //     }
                // }

                CmdOutput {
                    stdout: stdout_lines,
                    stderr: vec![],
                }
            }
        }
    }

    fn as_string(&self) -> String {
        format!("{}{}{}", self.path, path::MAIN_SEPARATOR_STR, self.command)
    }

    pub fn from(cmd: &'a str) -> Option<Self> {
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

    pub fn starts_with(partial_cmd_name: &'a str) -> Vec<String> {
        match env::var("PATH") {
            Ok(path) => env::split_paths(&path)
                .map(|p| {
                    let mut matches: Vec<String> = Vec::new();

                    for path in fs::read_dir(p).unwrap() {
                        if let Ok(cmd_path) = path {
                            if let Ok(file_name) = cmd_path.file_name().into_string() {
                                if file_name.starts_with(partial_cmd_name)
                                    && Self::is_executable(&cmd_path.path())
                                {
                                    matches.push(file_name);
                                }
                            }
                        }
                    }

                    matches
                })
                .reduce(|mut acc, mut v| {
                    acc.append(&mut v);
                    acc
                })
                .unwrap_or(vec![]),
            Err(_) => vec![],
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
