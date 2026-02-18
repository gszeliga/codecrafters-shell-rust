use std::{collections::HashSet, env};

use crate::cmd::cmdnative::{BuiltInCmd, OsCmd};

use rustyline::{
    completion::Completer, error::ReadlineError, highlight::Highlighter, hint::Hinter,
    history::FileHistory, validate::Validator, Config, Editor, Helper,
};

pub struct AutoCompleteHelper {
    builtin: Vec<String>,
}

impl AutoCompleteHelper {
    fn new() -> AutoCompleteHelper {
        AutoCompleteHelper {
            builtin: vec![BuiltInCmd::Exit.to_string(), BuiltInCmd::Echo.to_string()],
        }
    }
}

impl Completer for AutoCompleteHelper {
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

impl Helper for AutoCompleteHelper {}
impl Validator for AutoCompleteHelper {}
impl Highlighter for AutoCompleteHelper {}
impl Hinter for AutoCompleteHelper {
    type Hint = String;
}

pub fn new_autocomplete() -> Result<Editor<AutoCompleteHelper, FileHistory>, ReadlineError> {
    let config = Config::builder()
        .completion_type(rustyline::CompletionType::List)
        .build();

    let h = AutoCompleteHelper::new();

    let mut rl = Editor::with_config(config)?;
    rl.set_helper(Some(h));

    // if HISTFILE is present, then we load it
    if let Ok(file) = env::var("HISTFILE") {
        let _ = rl.load_history(&file);
    }

    Ok(rl)
}
