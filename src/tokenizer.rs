pub struct Tokenizer<'a> {
    source: &'a str,
    pos: usize,
}

impl<'a> Tokenizer<'a> {
    pub fn new(source: &'a str) -> Tokenizer<'a> {
        Tokenizer { source, pos: 0 }
    }
}

static SPECIALIZED_CHARS: [char; 2] = ['\\', '"'];

enum TokenStatus {
    Escape,
    PushNext,
    EvalNext,
}

impl<'a> Iterator for Tokenizer<'a> {
    type Item = String;

    fn next(&mut self) -> Option<Self::Item> {
        let mut token: String = "".to_string();
        let mut single_quotes: usize = 0;
        let mut double_quotes: usize = 0;
        let mut spaces: usize = 0;
        let mut state = TokenStatus::EvalNext;

        for (idx, c) in self.source.chars().enumerate().skip(self.pos) {
            let single_quotes_balanced = single_quotes.is_multiple_of(2);
            let double_quotes_balanced = double_quotes.is_multiple_of(2);
            let quotes_balanced = single_quotes_balanced && double_quotes_balanced;

            // if we got a non-space char with at least a single space collapsed in a balanced quote scenario, then we have a token
            if spaces > 0 && c != ' ' && quotes_balanced {
                break;
            }

            match state {
                TokenStatus::Escape => {
                    if SPECIALIZED_CHARS.contains(&c) {
                        // if it's a specialized char, then we escape it
                        token.push(c);
                    } else {
                        // otherwise we keep the whole stream literally
                        token.push('\\');
                        token.push(c);
                    }
                    state = TokenStatus::EvalNext;
                }
                TokenStatus::PushNext => {
                    token.push(c);
                    state = TokenStatus::EvalNext;
                }
                TokenStatus::EvalNext => {
                    match c {
                        '\\' => {
                            // escaping only applies within double quotes
                            if !double_quotes_balanced {
                                state = TokenStatus::Escape;
                            } else if quotes_balanced {
                                // otherwise, if all quoting is balanced, we just request to push the next char
                                state = TokenStatus::PushNext;
                            } else {
                                // in case of unbalanced single quote, we just publish the current char
                                token.push(c);
                            }
                        }
                        ' ' if quotes_balanced => spaces += 1, // space collapsing
                        '\'' => {
                            if double_quotes_balanced {
                                single_quotes += 1;
                            } else {
                                token.push(c);
                            }
                        }
                        '"' => {
                            if single_quotes_balanced {
                                double_quotes += 1
                            } else {
                                token.push(c);
                            }
                        }
                        _ => token.push(c),
                    }
                }
            }

            self.pos = idx + 1;
        }

        if token.is_empty() {
            None
        } else {
            Some(token)
        }
    }
}
