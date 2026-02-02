use std::io::{pipe, Read, Write};

use std::os::fd::OwnedFd;
use std::process::ChildStderr;
use std::{
    collections::HashMap,
    fs::{File, OpenOptions},
    iter::Peekable,
    sync::LazyLock,
};

use crate::cmd::cmdnative::BuiltInCmdHandler;
use crate::cmd::cmdnative::{BuiltInCmd, OsCmd};
use crate::{cmd::cmdnative::CmdOutput, tokenizer::Tokenizer};

pub struct CommandChunks<'a> {
    tokens: Peekable<&'a mut Tokenizer<'a>>,
}

impl<'a> CommandChunks<'a> {
    pub fn from(tokens: Peekable<&'a mut Tokenizer<'a>>) -> CommandChunks<'a> {
        CommandChunks { tokens }
    }
}

#[derive(PartialEq)]
pub enum CmdChunk {
    CmdExec(Vec<String>),
    StdoutRedirect(Vec<String>),
    StderrRedirect(Vec<String>),
    StdoutAppend(Vec<String>),
    StderrAppend(Vec<String>),
    Pipeline(Vec<String>),
}

impl CmdChunk {
    fn exec(tokens: Vec<String>) -> CmdChunk {
        CmdChunk::CmdExec(tokens)
    }

    fn stdout_redirect(tokens: Vec<String>) -> CmdChunk {
        CmdChunk::StdoutRedirect(tokens)
    }

    fn stderr_redirect(tokens: Vec<String>) -> CmdChunk {
        CmdChunk::StderrRedirect(tokens)
    }

    fn stdout_append(tokens: Vec<String>) -> CmdChunk {
        CmdChunk::StdoutAppend(tokens)
    }

    fn stderr_append(tokens: Vec<String>) -> CmdChunk {
        CmdChunk::StderrAppend(tokens)
    }

    fn pipeline(tokens: Vec<String>) -> CmdChunk {
        CmdChunk::Pipeline(tokens)
    }

    pub fn is_terminal_output(&self) -> bool {
        matches!(self, CmdChunk::CmdExec(_) | CmdChunk::Pipeline(_))
    }

    pub fn handle(&self, output: Option<CmdOutput>, terminal: bool) -> Option<CmdOutput> {
        match &self {
            CmdChunk::CmdExec(tokens) => CmdChunk::handle_exec(tokens, None, terminal),
            CmdChunk::StdoutRedirect(tokens) => CmdChunk::handle_stdout_redirect(tokens, output),
            CmdChunk::StderrRedirect(tokens) => CmdChunk::handle_stderr_redirect(tokens, output),
            CmdChunk::StdoutAppend(tokens) => CmdChunk::handle_stdout_append(tokens, output),
            CmdChunk::StderrAppend(tokens) => CmdChunk::handle_stderr_append(tokens, output),
            CmdChunk::Pipeline(tokens) => CmdChunk::handle_pipeline(tokens, output, terminal),
        }
    }

    fn handle_pipeline(
        tokens: &[String],
        stdio: Option<CmdOutput>,
        terminal: bool,
    ) -> Option<CmdOutput> {
        CmdChunk::handle_exec(tokens, stdio, terminal)
    }

    fn handle_stdout_append(tokens: &[String], output: Option<CmdOutput>) -> Option<CmdOutput> {
        let mut tokens_it = tokens.iter();
        if let Some(file) = tokens_it.next() {
            let (mut append_file, exists) = match OpenOptions::new()
                .create_new(true)
                .write(true)
                .open((*file).clone())
            {
                Ok(file) => (file, false),
                Err(_) => (
                    OpenOptions::new()
                        .append(true)
                        .open((*file).clone())
                        .unwrap(),
                    true,
                ),
            };

            if let Some(mut result) = output {
                let mut stdout_str = Vec::new();
                let bytes = result.stdout.read_to_end(&mut stdout_str);

                if let Ok(size) = bytes && size > 0 {
                    if exists {
                        let _ = append_file.write(b"\n");
                    }
                    let _ = append_file.write(&stdout_str);
                    let _ = append_file.flush();
                }

                result.print_stderr();
            }
        }

        None
    }

    fn handle_stderr_append(tokens: &[String], output: Option<CmdOutput>) -> Option<CmdOutput> {
        let mut tokens_it = tokens.iter();
        if let Some(file) = tokens_it.next() {
            let mut append_file = match OpenOptions::new()
                .create_new(true)
                .write(true)
                .open((*file).clone())
            {
                Ok(file) => file,
                Err(_) => OpenOptions::new()
                    .append(true)
                    .open((*file).clone())
                    .unwrap(),
            };

            if let Some(mut result) = output {
                let mut stderr_str = String::new();
                result.stderr.read_to_string(&mut stderr_str);

                if (!stderr_str.is_empty()) {
                    if append_file.metadata().unwrap().len() > 0 {
                        if !stderr_str.ends_with("\n") {
                            let _result = append_file.write(b"\n");
                        }
                    }
                    let _write_result = append_file.write(stderr_str.as_bytes());
                }

                result.print_stdout();
            }
        }

        None
    }

    fn handle_exec(
        tokens: &[String],
        stdio: Option<CmdOutput>,
        terminal: bool,
    ) -> Option<CmdOutput> {
        let mut tokens_it = tokens.iter();

        match BuiltInCmd::from(tokens_it.next()) {
            Some(BuiltInCmd::Unknown(cmd)) => match OsCmd::from(cmd) {
                Some(os_cmd) => os_cmd.exec(tokens_it.collect(), stdio, terminal),
                None => {
                    let stderr_str = format!("{}: command not found", cmd).into_bytes();
                    if let Ok((reader, mut writer)) = pipe() {
                        let _ = writer.write_all(&stderr_str);
                        drop(writer);
                        let stderr = ChildStderr::from(OwnedFd::from(reader));
                        Some(CmdOutput::stderr(stderr))
                    } else {
                        None
                    }
                }
            },
            Some(cmd) => Some(cmd.handler()(tokens_it.collect())),
            _ => None,
        }
    }

    fn handle_stdout_redirect(tokens: &[String], output: Option<CmdOutput>) -> Option<CmdOutput> {
        Self::redirect_output(
            tokens,
            output,
            |o| {
                let mut stdout = String::new();
                o.stdout.read_to_string(&mut stdout);
                stdout
            },
            |o| o.print_stderr(),
        )
    }

    fn handle_stderr_redirect(tokens: &[String], output: Option<CmdOutput>) -> Option<CmdOutput> {
        Self::redirect_output(
            tokens,
            output,
            |o| {
                let mut stderr = String::new();
                o.stderr.read_to_string(&mut stderr);
                stderr
            },
            |o| o.print_stdout(),
        )
    }

    fn redirect_output(
        tokens: &[String],
        output: Option<CmdOutput>,
        out_f: fn(&mut CmdOutput) -> String,
        print_f: fn(&mut CmdOutput),
    ) -> Option<CmdOutput> {
        let mut tokens_it = tokens.iter();
        if let Some(file) = tokens_it.next() &&  let Some(mut result) = output {
            let payload = out_f(&mut result);
            if let Ok(mut f) = File::create((*file).clone()) && !payload.is_empty(){
                let _write_result = f.write_all(payload.as_bytes());
            }

            print_f(&mut result);
        }

        None
    }
}

static CMD_CHUNK_TYPES: LazyLock<HashMap<&str, fn(Vec<String>) -> CmdChunk>> =
    LazyLock::new(|| {
        let mut m: HashMap<&str, fn(Vec<String>) -> CmdChunk> = HashMap::new();
        m.insert(">", CmdChunk::stdout_redirect);
        m.insert("1>", CmdChunk::stdout_redirect);
        m.insert("2>", CmdChunk::stderr_redirect);
        m.insert(">>", CmdChunk::stdout_append);
        m.insert("1>>", CmdChunk::stdout_append);
        m.insert("2>>", CmdChunk::stderr_append);
        m.insert("|", CmdChunk::pipeline);
        m
    });

impl<'a> Iterator for CommandChunks<'a> {
    type Item = CmdChunk;

    fn next(&mut self) -> Option<Self::Item> {
        let mut cmd_tokens: Vec<String> = Vec::new();
        let mut cmd_chunk_fn = &(CmdChunk::exec as fn(Vec<String>) -> CmdChunk);

        if let Some(cmd) = self.tokens.next() {
            cmd_chunk_fn = match CMD_CHUNK_TYPES.get(cmd.as_str()) {
                Some(f) => f,
                None => {
                    // we need to push the unknown token for further evaluation
                    cmd_tokens.push(cmd);
                    &(CmdChunk::exec as fn(Vec<String>) -> CmdChunk)
                }
            };
        }

        while let Some(token) = self.tokens.peek() {
            if CMD_CHUNK_TYPES.contains_key(&token.as_str()) {
                break;
            } else {
                cmd_tokens.push(self.tokens.next().unwrap());
            }
        }

        if cmd_tokens.is_empty() {
            None
        } else {
            Some(cmd_chunk_fn(cmd_tokens))
        }
    }
}
