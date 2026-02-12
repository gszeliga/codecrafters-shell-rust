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
    match new_autocomplete() {
        Ok(mut term) => loop {
            match term.readline("$ ") {
                Ok(cmd) => {
                    // save up history. this allows piggy-backing on rustline natigation features
                    let _ = term.add_history_entry(cmd.as_str());
                    let mut tokenizer = Tokenizer::new(cmd.trim());
                    let cmds = CommandChunks::from((&mut tokenizer).peekable());
                    let chunks: Vec<_> = cmds.collect();

                    let chunk_count = chunks.len();
                    let output: Option<CmdStdio> =
                        chunks
                            .into_iter()
                            .enumerate()
                            .fold(None, |stdio, (idx, chunk)| {
                                let is_last = idx == chunk_count - 1;
                                let terminal = is_last && chunk.is_stdout_writer();
                                chunk.handle(CmdCtx {
                                    stdio,
                                    history: &History::wrap(term.history().into_iter()),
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
