mod autocomplete;
mod cmd;
mod tokenizer;

use rustyline::error::ReadlineError;

use crate::autocomplete::new_autocomplete;

#[allow(unused_imports)]
use crate::{
    cmd::{cmdchunks::CommandChunks, cmdnative::CmdOutput},
    tokenizer::Tokenizer,
};

fn main() {
    match new_autocomplete() {
        Ok(mut term) => loop {
            match term.readline("$ ") {
                Ok(cmd) => {
                    let mut tokenizer = Tokenizer::new(cmd.trim());
                    let cmds = CommandChunks::from((&mut tokenizer).peekable());
                    let chunks: Vec<_> = cmds.collect();

                    let last_is_terminal = chunks
                        .last()
                        .map(|c| c.is_terminal_output())
                        .unwrap_or(false);

                    let chunk_count = chunks.len();
                    let output: Option<CmdOutput> =
                        chunks
                            .into_iter()
                            .enumerate()
                            .fold(None, |output, (idx, chunk)| {
                                let is_last = idx == chunk_count - 1;
                                let terminal = is_last && last_is_terminal;
                                chunk.handle(output, terminal)
                            });

                    // builtin cmd will need this
                    if let Some(mut cmd) = output {
                        cmd.print_stdout();
                        cmd.print_stderr();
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
