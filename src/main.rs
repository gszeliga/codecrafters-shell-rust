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

                    let output: Option<CmdOutput> =
                        cmds.fold(None, |output, chunk| chunk.handle(output));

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
