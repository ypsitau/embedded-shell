pub struct Args<'a> {
    line: &'a str,
    ibyte_cur: usize,
}

impl<'a> Args<'a> {
    pub fn new(line: &'a str) -> Self {
        Self { line, ibyte_cur: 0 }
    }
}

impl<'a> Iterator for Args<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        #[derive(Clone, Copy)]
        enum State {
            Unquoted,
            Quoted,
            AfterQuoted,
        }
        let line = self.line;
        let mut state = State::Unquoted;
        let mut pick_outer = false;
        let mut ibyte_start_outer = 0;
        while self.ibyte_cur < line.len() {
            let ch = line[self.ibyte_cur..].chars().next().unwrap();
            if ch == '"' {
                state = State::Quoted;
                ibyte_start_outer = self.ibyte_cur;
                self.ibyte_cur += ch.len_utf8();
                break;
            }
            if !ch.is_whitespace() {
                break;
            }
            self.ibyte_cur += ch.len_utf8();
        }
        if self.ibyte_cur == line.len() {
            return None;
        }
        let ibyte_start_inner = self.ibyte_cur;
        let mut ibyte_quote_end = 0;
        while self.ibyte_cur < line.len() {
            let ch = line[self.ibyte_cur..].chars().next().unwrap();
            let ibyte_next = self.ibyte_cur + ch.len_utf8();
            match state {
                State::Unquoted => match ch {
                    '"' => {
                        state = State::Quoted;
                    }
                    ch if ch.is_whitespace() => {
                        let rtn = if pick_outer {
                            &line[ibyte_start_outer..self.ibyte_cur]
                        } else {
                            &line[ibyte_start_inner..self.ibyte_cur]
                        };
                        self.ibyte_cur = ibyte_next;
                        return Some(rtn);
                    }
                    _ => {}
                },
                State::Quoted => {
                    if ch == '"' {
                        ibyte_quote_end = self.ibyte_cur;
                        state = State::AfterQuoted;
                    }
                }
                State::AfterQuoted => match ch {
                    ch if ch.is_whitespace() => {
                        let rtn = if pick_outer {
                            &line[ibyte_start_outer..self.ibyte_cur]
                        } else {
                            &line[ibyte_start_inner..ibyte_quote_end]
                        };
                        self.ibyte_cur = ibyte_next;
                        return Some(rtn);
                    }
                    _ => {
                        pick_outer = true;
                    }
                },
            }
            self.ibyte_cur = ibyte_next;
        }
        match state {
            State::AfterQuoted => {
                let rtn = if pick_outer {
                    &line[ibyte_start_outer..self.ibyte_cur]
                } else {
                    &line[ibyte_start_inner..ibyte_quote_end]
                };
                return Some(rtn);
            }
            _ => {}
        }
        Some(&line[ibyte_start_inner..self.ibyte_cur])
    }
}

#[cfg(test)]
mod tests {
    use super::Args;

    #[test]
    fn iterator_splits_whitespace_and_groups_double_quoted_fields() {
        let line = r#"  echo "hello world" "" tail  "#;
        let mut args = Args::new(line);
        assert_eq!(args.next().as_deref(), Some("echo"));
        assert_eq!(args.next().as_deref(), Some("hello world"));
        assert_eq!(args.next().as_deref(), Some(""));
        assert_eq!(args.next().as_deref(), Some("tail"));
        assert_eq!(args.next(), None);
        assert_eq!(args.next(), None);
    }

    #[test]
    fn iterator_returns_borrowed_fields_and_treats_unclosed_quotes_as_quoted() {
        let line = r#"first "second third"#;
        let mut args = Args::new(line);
        let first = args.next().unwrap();
        let second = args.next().unwrap();

        assert_eq!(first, "first");
        assert_eq!(second, "second third");
        assert_eq!(args.next(), None);
    }
}
