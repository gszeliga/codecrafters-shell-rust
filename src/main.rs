mod autocomplete;
mod cmd;
mod history;
mod tokenizer;

use rustyline::error::ReadlineError;

use crate::{autocomplete::new_autocomplete, cmd::cmdchunks::CmdCtx, history::History};

#[allow(unused_imports)]
use crate::{
    cmd::{cmdchunks::CommandChunks, cmdnative::CmdStdio},
    tokenizer::Tokenizer,
};

fn main() {
    let mut history = History::new();

    match new_autocomplete() {
        Ok(mut term) => loop {
            match term.readline("$ ") {
                Ok(cmd) => {
                    // save up history
                    history.push(cmd.clone());

                    let mut tokenizer = Tokenizer::new(cmd.trim());
                    let cmds = CommandChunks::from((&mut tokenizer).peekable());
                    let chunks: Vec<_> = cmds.collect();

                    let last_is_terminal = chunks
                        .last()
                        .map(|c| c.is_terminal_output())
                        .unwrap_or(false);

                    let chunk_count = chunks.len();
                    let output: Option<CmdStdio> =
                        chunks
                            .into_iter()
                            .enumerate()
                            .fold(None, |stdio, (idx, chunk)| {
                                let is_last = idx == chunk_count - 1;
                                let terminal = is_last && last_is_terminal;
                                chunk.handle(CmdCtx {
                                    stdio,
                                    history: &history,
                                    terminal,
                                })
                            });

                    // builtin cmd will need this
                    if let Some(mut stdio) = output {
                        stdio.print_stdout();
                        stdio.print_stderr();
                    }
                }
                Err(ReadlineError::Interrupted) => {
                    break;
                }
                Err(e) => panic!("{}", e),
            }
        },
        Err(e) => panic!("{}", e),
    }
}
