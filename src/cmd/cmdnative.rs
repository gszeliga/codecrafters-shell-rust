use core::fmt;
use std::{
    env, fs,
    io::{pipe, PipeWriter, Read, Write},
    os::fd::OwnedFd,
    path::{self, Path},
    process::{self, Child, ChildStderr, ChildStdout, Command, Stdio},
    usize,
};

use std::os::unix::fs::PermissionsExt;

use rustyline::history;

use crate::history::History;

pub trait BuiltInCmdHandler {
    fn handler(&self) -> fn(Vec<&String>, history: &mut History) -> CmdStdio;
}

pub enum BuiltInCmd<'a> {
    Exit,
    Echo,
    Type,
    Pwd,
    Cd,
    History,
    Unknown(&'a String),
}

pub struct CmdStdio {
    pub stdout: ChildStdout,
    pub stderr: ChildStderr,
    pub child: Option<Child>,
}

fn stderr_empty() -> ChildStderr {
    let (reader, writer) = pipe().unwrap();
    drop(writer);
    ChildStderr::from(OwnedFd::from(reader))
}

fn stdout_empty() -> ChildStdout {
    let (reader, writer) = pipe().unwrap();
    drop(writer);
    ChildStdout::from(OwnedFd::from(reader))
}

impl CmdStdio {
    pub fn child(mut child: Child) -> CmdStdio {
        CmdStdio {
            stdout: child.stdout.take().unwrap_or_else(stdout_empty),
            stderr: child.stderr.take().unwrap_or_else(stderr_empty),
            child: Some(child),
        }
    }

    pub fn empty() -> CmdStdio {
        CmdStdio {
            stdout: stdout_empty(),
            stderr: stderr_empty(),
            child: None,
        }
    }

    fn stdout_only(v: ChildStdout) -> CmdStdio {
        CmdStdio {
            stdout: v,
            stderr: stderr_empty(),
            child: None,
        }
    }

    pub fn stdout(s: &Vec<u8>) -> CmdStdio {
        Self::stdout_raw(|writer| {
            let _ = writer.write_all(s);
        })
    }

    pub fn stdout_raw<F>(mut f: F) -> CmdStdio
    where
        F: FnMut(&mut PipeWriter),
    {
        if let Ok((reader, mut writer)) = pipe() {
            f(&mut writer);
            drop(writer); // EOF
            let stdout = ChildStdout::from(OwnedFd::from(reader));
            CmdStdio::stdout_only(stdout)
        } else {
            CmdStdio::empty()
        }
    }

    pub fn stderr(s: &Vec<u8>) -> CmdStdio {
        if let Ok((reader, mut writer)) = pipe() {
            let _ = writer.write_all(s);
            drop(writer); // EOF
            let stderr = ChildStderr::from(OwnedFd::from(reader));
            CmdStdio::stderr_only(stderr)
        } else {
            CmdStdio::empty()
        }
    }

    fn stderr_only(v: ChildStderr) -> CmdStdio {
        CmdStdio {
            stdout: stdout_empty(),
            stderr: v,
            child: None,
        }
    }

    // pub fn wait_child(&mut self) {
    //     if let Some(ref mut child) = self.child {
    //         let _ = child.wait();
    //     }
    // }

    pub fn print_stdout(&mut self) {
        let mut stdout_str = String::new();
        let bytes = self.stdout.read_to_string(&mut stdout_str);

        if let Ok(size) = bytes && size > 0 {
            if stdout_str.ends_with("\n") {
                print!("{}", stdout_str)
            } else {
                println!("{}", stdout_str)
            }
        }
    }

    pub fn print_stderr(&mut self) {
        let mut stderr_str = String::new();
        let bytes = self.stderr.read_to_string(&mut stderr_str);

        if let Ok(size) = bytes  && size > 0{
            if stderr_str.ends_with("\n") {
                print!("{}", stderr_str)
            } else {
                println!("{}", stderr_str)
            }
        }
    }
}

impl<'a> BuiltInCmdHandler for BuiltInCmd<'a> {
    fn handler(&self) -> fn(Vec<&String>, history: &mut History) -> CmdStdio {
        match self {
            BuiltInCmd::Exit => BuiltInCmd::handle_exit,
            BuiltInCmd::Echo => BuiltInCmd::handle_echo,
            BuiltInCmd::Pwd => BuiltInCmd::handle_pwd,
            BuiltInCmd::Cd => BuiltInCmd::handle_cd,
            BuiltInCmd::Type => BuiltInCmd::handle_type,
            BuiltInCmd::History => BuiltInCmd::handle_history,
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
            BuiltInCmd::History => write!(f, "history"),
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
                "history" => Some(BuiltInCmd::History),
                _ => Some(BuiltInCmd::Unknown(s)),
            },
            _ => None,
        }
    }

    fn handle_exit(_: Vec<&String>, history: &mut History) -> CmdStdio {
        history.flush_to_disk();
        process::exit(0);
    }

    fn handle_echo(tokens: Vec<&String>, _history: &mut History) -> CmdStdio {
        let mut stdout = tokens
            .iter()
            .map(|v| (**v).to_string())
            .collect::<Vec<String>>()
            .join(" ");

        // echo always ends with newline
        stdout = format!("{}\n", stdout);

        CmdStdio::stdout(&stdout.into_bytes())
    }

    fn handle_pwd(_: Vec<&String>, _history: &mut History) -> CmdStdio {
        if let Ok(pwd) = env::current_dir() {
            let pwd_str = format!("{}", pwd.display()).into_bytes();
            CmdStdio::stdout(&pwd_str)
        } else {
            CmdStdio::empty()
        }
    }

    fn handle_cd(tokens: Vec<&String>, _history: &mut History) -> CmdStdio {
        if let Some(path) = tokens.first().map(Path::new) {
            if path.eq("~") && let Some(home) = env::home_dir() {
                env::set_current_dir(home).expect("Failed to set home");
                CmdStdio::empty()
            } else if path.try_exists().unwrap_or(false) {
                env::set_current_dir(path).expect("Failed to set current directory");
                CmdStdio::empty()
            } else {
                let err_str = format!("cd: {}: No such file or directory", path.display()).into_bytes();
                CmdStdio::stderr(&err_str)
            }
        } else {
            CmdStdio::empty()
        }
    }

    fn handle_type(tokens: Vec<&String>, _history: &mut History) -> CmdStdio {
        match BuiltInCmd::from(Option::map(tokens.first(), |v| *v)) {
            Some(BuiltInCmd::Unknown(cmd)) => match OsCmd::from(cmd) {
                Some(os_cmd) => {
                    let type_str = format!("{} is {}", cmd, os_cmd.as_string()).into_bytes();
                    CmdStdio::stdout(&type_str)
                }
                None => {
                    let type_err_str = format!("{} not found", cmd).into_bytes();
                    CmdStdio::stdout(&type_err_str)
                }
            },
            Some(cmd) => {
                let shell_str = format!("{} is a shell builtin", cmd).into_bytes();
                CmdStdio::stdout(&shell_str)
            }
            None => CmdStdio::empty(),
        }
    }

    fn handle_history(tokens: Vec<&String>, history: &mut History) -> CmdStdio {
        CmdStdio::stdout_raw(|writer| {
            let mut limit = 0;

            // Do we need to load/write/append history?
            if tokens.len() == 2 {
                let param = *tokens.first().unwrap();
                if "-r".eq(param) {
                    history.load(tokens.get(1).unwrap());
                    return;
                } else if "-w".eq(param) {
                    history.write(tokens.get(1).unwrap());
                    return;
                } else if "-a".eq(param) {
                    history.append(tokens.get(1).unwrap());
                    return;
                }
            }

            // Otherwise, it's just a listing command
            if tokens.len() == 1 && let Some(limit_param) = tokens.first() {
                if let Ok(l) = limit_param.parse::<usize>() {
                    limit = l;
                }
            }

            for (idx, line) in history.list(limit).iter().enumerate() {
                if idx + 1 > 1 {
                    let _ = writer.write(b"\n");
                }
                let _ = writer.write_all(line.as_bytes());
            }
        })
    }
}

#[derive(Debug)]
pub struct OsCmd<'a> {
    command: &'a str,
    path: String,
}

impl<'a> OsCmd<'a> {
    pub fn exec(
        &self,
        args: Vec<&String>,
        stdio: Option<CmdStdio>,
        terminal: bool,
    ) -> Option<CmdStdio> {
        if terminal {
            // Terminal output: capture stdout to detect trailing newline
            let (stdin, mut prev_child) = match stdio {
                Some(cmd_stdio) => (Stdio::from(cmd_stdio.stdout), cmd_stdio.child),
                None => (Stdio::inherit(), None),
            };

            let mut child = Command::new(self.command)
                .args(args)
                .stdin(stdin)
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn()
                .expect("Command execution failed");

            // Read and print stdout, tracking if it ends with newline
            use std::io::{Read, Write};
            let mut last_byte = None;
            if let Some(ref mut stdout) = child.stdout {
                let mut buffer = [0u8; 4096];
                while let Ok(n) = stdout.read(&mut buffer) {
                    if n == 0 {
                        break;
                    }
                    let _ = std::io::stdout().write_all(&buffer[..n]);
                    last_byte = Some(buffer[n - 1]);
                }
                let _ = std::io::stdout().flush();
            }

            let _ = child.wait();

            // Add newline if output didn't end with one
            if let Some(b) = last_byte {
                if b != b'\n' {
                    println!();
                }
            }

            // Wait for upstream pipeline process after terminal command finishes
            if let Some(ref mut prev) = prev_child {
                let _ = prev.wait();
            }

            None
        } else {
            match stdio {
                Some(cmd_stdio) => {
                    let child = Command::new(self.command)
                        .args(args)
                        .stdin(Stdio::from(cmd_stdio.stdout))
                        .stdout(Stdio::piped())
                        .spawn()
                        .expect("Command execution failed");

                    // Wait for the previous child before passing this one along
                    if let Some(mut prev) = cmd_stdio.child {
                        let _ = prev.wait();
                    }

                    Some(CmdStdio::child(child))
                }
                None => {
                    // regular command regular execution
                    let child = Command::new(self.command)
                        .args(args)
                        .stdout(Stdio::piped())
                        .stderr(Stdio::piped())
                        .spawn()
                        .expect("Command execution failed");

                    Some(CmdStdio::child(child))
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
