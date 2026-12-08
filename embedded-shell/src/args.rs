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
    fn args_test() {
        let cases = [
            (r#"arg1 arg2 "arg 3""#, r#"[arg1] [arg2] [arg 3]"#),
            (r#"  echo "hello world" "" tail  "#, r#"[echo] [hello world] [] [tail]"#),
            (r#"first "second third"#, r#"[first] [second third]"#),
            (r#"unclosed "quote test"#, r#"[unclosed] [quote test]"#),
            (r#"mixed "quotes" test"#, r#"[mixed] [quotes] [test]"#),
            (r#"no quotes here"#, r#"[no] [quotes] [here]"#),
            (r#""  quote  ""#, r#"[  quote  ]"#),
            (r#"trailing space "#, r#"[trailing] [space]"#),
            (r#"leading space"#, r#"[leading] [space]"#),
            (r#""abcdefg"hijkl"#, r#"["abcdefg"hijkl]"#),
            (r#""abcdefg"hijkl hoge"#, r#"["abcdefg"hijkl] [hoge]"#),
            (r#""abcdefg"hijkl " hoge  ""#, r#"["abcdefg"hijkl] [ hoge  ]"#),
            (r#""abcdefg"hijkl " hoge  "AAA"#, r#"["abcdefg"hijkl] [" hoge  "AAA]"#),
        ];
        let mut result = heapless::String::<128>::new();
        for (line, expected) in cases {
            let mut args = Args::new(line);
            result.clear();
            while let Some(arg) = args.next() {
                if !result.is_empty() {
                    result.push(' ').unwrap();
                }
                result.push('[').unwrap();
                result.push_str(arg).unwrap();
                result.push(']').unwrap();
            }
            assert_eq!(result, expected);
        }
    }
}
