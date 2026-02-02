use core::fmt;
use std::{
    env, fs,
    io::{pipe, BufReader, Read, Stdin, Write},
    os::fd::OwnedFd,
    path::{self, Path},
    process::{self, ChildStderr, ChildStdin, ChildStdout, Command, Stdio},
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
    pub stdout: ChildStdout,
    pub stderr: ChildStderr,
}

fn stderr_empty() -> ChildStderr {
    let (reader, mut writer) = pipe().unwrap();
    ChildStderr::from(OwnedFd::from(reader))
}

fn stdout_empty() -> ChildStdout {
    let (reader, mut writer) = pipe().unwrap();
    ChildStdout::from(OwnedFd::from(reader))
}

impl CmdOutput {
    pub fn empty() -> CmdOutput {
        CmdOutput {
            stdout: stdout_empty(),
            stderr: stderr_empty(),
        }
    }

    fn stdout(v: ChildStdout) -> CmdOutput {
        CmdOutput {
            stdout: v,
            stderr: stderr_empty(),
        }
    }

    pub fn stderr(v: ChildStderr) -> CmdOutput {
        CmdOutput {
            stdout: stdout_empty(),
            stderr: v,
        }
    }

    pub fn print_stdout(&mut self) {
        // https://doc.rust-lang.org/std/primitive.pointer.html#method.as_mut
        //let stdout_ref = unsafe { stdout.as_mut().unwrap() };

        let mut stdout_str = String::new();
        self.stdout.read_to_string(&mut stdout_str);

        if !stdout_str.is_empty() {
            if stdout_str.ends_with("\n") {
                print!("{}", stdout_str)
            } else {
                println!("{}", stdout_str)
            }
        }
    }

    pub fn print_stderr(&mut self) {
        let mut stderr_str = String::new();
        self.stderr.read_to_string(&mut stderr_str);

        if (!stderr_str.is_empty()) {
            if stderr_str.ends_with("\n") {
                print!("{}", stderr_str)
            } else {
                println!("{}", stderr_str)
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

        if let Ok((reader, mut writer)) = pipe() {
            writer.write_all(&stdout.into_bytes());
            let stdout = ChildStdout::from(OwnedFd::from(reader));
            CmdOutput::stdout(stdout)
        } else {
            CmdOutput::empty()
        }
    }

    fn handle_pwd(_: Vec<&String>) -> CmdOutput {
        if let Ok(pwd) = env::current_dir() {
            let pwd_str = format!("{}", pwd.display()).into_bytes();
            if let Ok((reader, mut writer)) = pipe() {
                writer.write_all(&pwd_str);
                let stdout = ChildStdout::from(OwnedFd::from(reader));
                CmdOutput::stdout(stdout)
            } else {
                CmdOutput::empty()
            }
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
                let err_str = format!("cd: {}: No such file or directory", path.display()).into_bytes();

                if let Ok((reader, mut writer)) = pipe() {
                    writer.write_all(&err_str);
                    let stderr = ChildStderr::from(OwnedFd::from(reader));
                    CmdOutput::stderr(stderr)
                } else {
                    CmdOutput::empty()
                }
            }
        } else {
            CmdOutput::empty()
        }
    }

    fn handle_type(tokens: Vec<&String>) -> CmdOutput {
        match BuiltInCmd::from(Option::map(tokens.first(), |v| *v)) {
            Some(BuiltInCmd::Unknown(cmd)) => match OsCmd::from(cmd) {
                Some(os_cmd) => {
                    let type_str = format!("{} is {}", cmd, os_cmd.as_string()).into_bytes();

                    if let Ok((reader, mut writer)) = pipe() {
                        writer.write_all(&type_str);
                        let stdout = ChildStdout::from(OwnedFd::from(reader));
                        CmdOutput::stdout(stdout)
                    } else {
                        CmdOutput::empty()
                    }
                }
                None => {
                    let type_err_str = format!("{} not found", cmd).into_bytes();

                    if let Ok((reader, mut writer)) = pipe() {
                        writer.write_all(&type_err_str);
                        let stderr = ChildStderr::from(OwnedFd::from(reader));
                        CmdOutput::stderr(stderr)
                    } else {
                        CmdOutput::empty()
                    }
                }
            },
            Some(cmd) => {
                let shell_str = format!("{} is a shell builtin", cmd).into_bytes();

                if let Ok((reader, mut writer)) = pipe() {
                    writer.write_all(&shell_str);
                    let stdout = ChildStdout::from(OwnedFd::from(reader));
                    CmdOutput::stdout(stdout)
                } else {
                    CmdOutput::empty()
                }
            }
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
    pub fn exec(&self, args: Vec<&String>, pipeline: Option<CmdOutput>) -> CmdOutput {
        match pipeline {
            Some(mut stdio) => {
                let child = Command::new(self.command)
                    .args(args)
                    .stdin(Stdio::from(stdio.stdout))
                    .stdout(Stdio::piped())
                    .spawn()
                    .expect("Command execution failed");

                // cmd.stdin.take().unwrap().write_all(&stdin).unwrap();

                // let output = cmd.wait_with_output().unwrap();

                let mut stdout = child.stdout.unwrap_or_else(|| stdout_empty());
                let mut stderr = child.stderr.unwrap_or_else(|| stderr_empty());

                CmdOutput {
                    stdout: stdout,
                    stderr: stderr,
                }
            }
            None => {
                let child = Command::new(self.command)
                    .args(args)
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .expect("Command execution failed");

                let mut stdout = child.stdout.unwrap_or_else(|| stdout_empty());
                let mut stderr = child.stderr.unwrap_or_else(|| stderr_empty());

                // let reader = BufReader::new(&mut stdout);
                // let mut stdout_lines: Vec<u8> = Vec::new();

                // stdout.read_to_end(&mut stdout_lines);

                // No EOF :/ blocks the whole thing
                // for line in reader.lines() {
                //     if let Ok(mut l) = line {
                //         unsafe {
                //             stdout_lines.append(l.as_mut_vec());
                //         }
                //     }
                // }

                CmdOutput {
                    stdout: stdout,
                    stderr: stderr,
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
