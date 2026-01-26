mod cmd;
mod tokenizer;

use std::collections::HashSet;

use crate::cmd::cmdnative::{BuiltInCmd, OsCmd};
#[allow(unused_imports)]
use crate::{
    cmd::{cmdchunks::CommandChunks, cmdnative::CmdOutput},
    tokenizer::Tokenizer,
};
use rustyline::{
    completion::Completer, error::ReadlineError, highlight::Highlighter, hint::Hinter,
    history::FileHistory, validate::Validator, Config, Editor, Helper,
};

fn main() {
    match new_readline() {
        Ok(mut term) => loop {
            match term.readline("$ ") {
                Ok(cmd) => {
                    let mut tokenizer = Tokenizer::new(cmd.trim());
                    let cmds = CommandChunks::from((&mut tokenizer).peekable());

                    let output: Option<CmdOutput> =
                        cmds.fold(None, |output, chunk| chunk.handle(output));

                    if let Some(cmd) = output {
                        cmd.print_stdout();
                        cmd.print_stderr();
                    }
                }
                Err(e) => panic!("{}", e),
            }
        },
        Err(e) => panic!("{}", e),
    }
}

struct MyHelper {
    builtin: Vec<String>,
}

impl MyHelper {
    fn new() -> MyHelper {
        MyHelper {
            builtin: vec![BuiltInCmd::Exit.to_string(), BuiltInCmd::Echo.to_string()],
        }
    }
}

impl Completer for MyHelper {
    type Candidate = String;

    fn complete(
        &self, // FIXME should be `&mut self`
        line: &str,
        pos: usize,
        ctx: &rustyline::Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Self::Candidate>)> {
        let partial_cmd = &line[..pos];

        // it searches builtin cmd first
        let mut candidates: HashSet<String> = HashSet::from_iter(
            self.builtin
                .iter()
                .filter(|b| b.starts_with(partial_cmd))
                .map(|s| (*s).clone()),
        );

        // then we take a look within $PATH
        for candidate in OsCmd::starts_with(partial_cmd) {
            candidates.insert(candidate);
        }

        let mut result = candidates.into_iter().collect::<Vec<String>>();

        if result.len() == 1 {
            // since we have a full match and can't mutate self within the 'update' fn :shrug:
            let pos = result[0].len();
            result[0].insert(pos, ' ');
        } else {
            result.sort();
        }

        let _ = (line, pos, ctx);
        Ok((0, result))
    }

    fn update(
        &self,
        line: &mut rustyline::line_buffer::LineBuffer,
        start: usize,
        elected: &str,
        cl: &mut rustyline::Changeset,
    ) {
        let end = line.pos();
        line.replace(start..end, elected, cl);
        //line.insert(' ', 1, cl);
    }
}

impl Helper for MyHelper {}
impl Validator for MyHelper {}
impl Highlighter for MyHelper {}
impl Hinter for MyHelper {
    type Hint = String;
}

fn new_readline() -> Result<Editor<MyHelper, FileHistory>, ReadlineError> {
    let config = Config::builder()
        .completion_type(rustyline::CompletionType::List)
        .build();

    let h = MyHelper::new();

    let mut rl = Editor::with_config(config)?;
    rl.set_helper(Some(h));
    Ok(rl)
}
