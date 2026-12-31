use std::collections::HashSet;

#[derive(Clone, Debug)]
struct Token {
    text: String,
    start: usize,
    end: usize,
    line: usize,
    ident: bool,
}

fn long_bracket(bytes: &[u8], start: usize) -> Option<(usize, usize)> {
    if bytes.get(start) != Some(&b'[') {
        return None;
    }
    let mut j = start + 1;
    while bytes.get(j) == Some(&b'=') {
        j += 1;
    }
    if bytes.get(j) == Some(&b'[') {
        Some((j - start - 1, j + 1))
    } else {
        None
    }
}

fn scan_long_bracket(bytes: &[u8], start: usize) -> Result<Option<(usize, usize)>, String> {
    let Some((eq, content_start)) = long_bracket(bytes, start) else {
        return Ok(None);
    };
    let mut j = content_start;
    let mut closing = String::from("]");
    for _ in 0..eq {
        closing.push('=');
    }
    closing.push(']');
    let close_bytes = closing.as_bytes();
    while j < bytes.len() {
        if bytes[j] == b']' && bytes[j..].starts_with(close_bytes) {
            let end = j + close_bytes.len();
            let newlines = bytes[content_start..j]
                .iter()
                .filter(|&&b| b == b'\n')
                .count();
            return Ok(Some((end, newlines)));
        }
        j += 1;
    }
    Err("unterminated long string or comment in shader source".into())
}

fn tokenize(src: &str) -> Result<Vec<Token>, String> {
    let bytes = src.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    let mut line = 1;
    while i < bytes.len() {
        let c = bytes[i];
        match c {
            b'\n' => {
                line += 1;
                i += 1;
            }
            b' ' | b'\t' | b'\r' => i += 1,
            b'-' if bytes.get(i + 1) == Some(&b'-') => {
                let start = i;
                i += 2;
                if let Some((end, newlines)) = scan_long_bracket(bytes, i)? {
                    line += newlines;
                    i = end;
                } else {
                    while i < bytes.len() && bytes[i] != b'\n' {
                        i += 1;
                    }
                }
                tokens.push(Token {
                    text: src[start..i].to_string(),
                    start,
                    end: i,
                    line,
                    ident: false,
                });
            }
            b'[' => {
                if let Some((end, newlines)) = scan_long_bracket(bytes, i)? {
                    tokens.push(Token {
                        text: src[i..end].to_string(),
                        start: i,
                        end,
                        line,
                        ident: false,
                    });
                    line += newlines;
                    i = end;
                } else {
                    let start = i;
                    i += 1;
                    tokens.push(Token {
                        text: src[start..i].to_string(),
                        start,
                        end: i,
                        line,
                        ident: false,
                    });
                }
            }
            b'\'' | b'"' => {
                let start = i;
                let quote = c;
                i += 1;
                let mut closed = false;
                while i < bytes.len() {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == b'\n' {
                        return Err("unterminated string literal in shader source".into());
                    }
                    if bytes[i] == quote {
                        i += 1;
                        closed = true;
                        break;
                    }
                    i += 1;
                }
                if !closed {
                    return Err("unterminated string literal in shader source".into());
                }
                tokens.push(Token {
                    text: src[start..i].to_string(),
                    start,
                    end: i,
                    line,
                    ident: false,
                });
            }
            _ if c.is_ascii_alphabetic() || c == b'_' => {
                let start = i;
                i += 1;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                tokens.push(Token {
                    text: src[start..i].to_string(),
                    start,
                    end: i,
                    line,
                    ident: true,
                });
            }
            _ if c.is_ascii_digit()
                || (c == b'.' && bytes.get(i + 1).is_some_and(|b| b.is_ascii_digit())) =>
            {
                let start = i;
                i += 1;
                while i < bytes.len() {
                    let b = bytes[i];
                    if b.is_ascii_alphanumeric()
                        || b == b'.'
                        || ((b == b'+' || b == b'-') && matches!(bytes[i - 1], b'e' | b'E'))
                    {
                        i += 1;
                    } else {
                        break;
                    }
                }
                tokens.push(Token {
                    text: src[start..i].to_string(),
                    start,
                    end: i,
                    line,
                    ident: false,
                });
            }
            _ => {
                let start = i;
                let three = src.get(i..i + 3);
                let two = src.get(i..i + 2);
                let len = if three == Some("...") {
                    3
                } else if matches!(
                    two,
                    Some(
                        "==" | "~="
                            | "<="
                            | ">="
                            | "::"
                            | ".."
                            | "//"
                            | "<<"
                            | ">>"
                            | "+="
                            | "-="
                            | "*="
                            | "/="
                            | "%="
                    )
                ) {
                    2
                } else {
                    1
                };
                i += len;
                tokens.push(Token {
                    text: src[start..i].to_string(),
                    start,
                    end: i,
                    line,
                    ident: false,
                });
            }
        }
    }
    Ok(tokens)
}

fn is_statement_keyword(text: &str) -> bool {
    matches!(
        text,
        "if" | "elseif"
            | "else"
            | "while"
            | "for"
            | "repeat"
            | "local"
            | "return"
            | "break"
            | "continue"
            | "end"
            | "until"
    )
}

fn compound_op(text: &str) -> Option<&'static str> {
    match text {
        "+=" => Some("+"),
        "-=" => Some("-"),
        "*=" => Some("*"),
        "/=" => Some("/"),
        "%=" => Some("%"),
        _ => None,
    }
}

fn is_expression_continuation(text: &str) -> bool {
    matches!(
        text,
        "+" | "-"
            | "*"
            | "/"
            | "//"
            | "%"
            | "^"
            | ".."
            | ","
            | "("
            | "["
            | "{"
            | ")"
            | "]"
            | "}"
            | "."
            | ":"
            | "="
            | "=="
            | "~="
            | "<"
            | "<="
            | ">"
            | ">="
            | "+="
            | "-="
            | "*="
            | "/="
            | "%="
            | "and"
            | "or"
            | "not"
    )
}

fn is_open_operator(text: &str) -> bool {
    is_expression_continuation(text) && !matches!(text, ")" | "]" | "}")
}

fn find_mutable(tokens: &[Token]) -> HashSet<String> {
    let mut brace = 0usize;
    let mut mutable = HashSet::new();
    for i in 0..tokens.len() {
        match tokens[i].text.as_str() {
            "{" => brace += 1,
            "}" => brace = brace.saturating_sub(1),
            _ => {}
        }
        if brace > 0 || (tokens[i].text != "=" && compound_op(&tokens[i].text).is_none()) || i == 0
        {
            continue;
        }
        let prev = &tokens[i - 1];
        if !prev.ident || prev.text == "local" || prev.text == "for" {
            continue;
        }
        if i >= 2 && matches!(tokens[i - 2].text.as_str(), "." | ":") {
            continue;
        }
        mutable.insert(prev.text.clone());
    }
    mutable
}

fn needs_result_var(tokens: &[Token]) -> bool {
    let mut stack: Vec<&str> = Vec::new();
    for token in tokens {
        if !token.ident {
            continue;
        }
        match token.text.as_str() {
            "function" | "if" | "while" | "for" | "repeat" => stack.push(token.text.as_str()),
            "do" => {
                if !matches!(stack.last(), Some(&"while") | Some(&"for")) {
                    stack.push("do");
                }
            }
            "end" | "until" => {
                stack.pop();
            }
            "return"
                if stack
                    .last()
                    .is_some_and(|top| matches!(*top, "if" | "while" | "for" | "repeat")) =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

fn depth_at(tokens: &[Token], from: usize, to: usize) -> (i32, i32, i32) {
    let mut paren = 0;
    let mut bracket = 0;
    let mut brace = 0;
    for token in &tokens[from..to] {
        match token.text.as_str() {
            "(" => paren += 1,
            ")" => paren -= 1,
            "[" => bracket += 1,
            "]" => bracket -= 1,
            "{" => brace += 1,
            "}" => brace -= 1,
            _ => {}
        }
    }
    (paren, bracket, brace)
}

fn split_top(tokens: &[Token], lo: usize, hi: usize, sep: &str) -> Vec<(usize, usize)> {
    let mut parts = Vec::new();
    let mut start = lo;
    let (mut paren, mut bracket, mut brace) = (0, 0, 0);
    for (i, token) in tokens.iter().enumerate().take(hi).skip(lo) {
        let text = token.text.as_str();
        if paren == 0 && bracket == 0 && brace == 0 && token.ident && text == sep {
            parts.push((start, i));
            start = i + 1;
            continue;
        }
        match text {
            "(" => paren += 1,
            ")" => paren -= 1,
            "[" => bracket += 1,
            "]" => bracket -= 1,
            "{" => brace += 1,
            "}" => brace -= 1,
            _ => {}
        }
    }
    parts.push((start, hi));
    parts
}

fn condition_expr(src: &str, tokens: &[Token], lo: usize, hi: usize) -> String {
    if lo >= hi {
        return String::new();
    }
    let ors = split_top(tokens, lo, hi, "or");
    if ors.len() > 1 {
        let args: Vec<String> = ors
            .iter()
            .map(|&(a, b)| condition_expr(src, tokens, a, b))
            .collect();
        return format!("or_({})", args.join(", "));
    }
    let ands = split_top(tokens, lo, hi, "and");
    if ands.len() > 1 {
        let args: Vec<String> = ands
            .iter()
            .map(|&(a, b)| condition_expr(src, tokens, a, b))
            .collect();
        return format!("and_({})", args.join(", "));
    }
    if tokens[lo].ident && tokens[lo].text == "not" {
        return format!("not_({})", condition_expr(src, tokens, lo + 1, hi));
    }
    let (paren, bracket, brace) = depth_at(tokens, lo, hi);
    if paren == 0
        && bracket == 0
        && brace == 0
        && tokens[lo].text == "("
        && tokens[hi - 1].text == ")"
        && depth_at(tokens, lo + 1, hi - 1) == (0, 0, 0)
    {
        return condition_expr(src, tokens, lo + 1, hi - 1);
    }
    let (mut paren, mut bracket, mut brace) = (0, 0, 0);
    for i in lo..hi {
        let text = tokens[i].text.as_str();
        if paren == 0 && bracket == 0 && brace == 0 {
            let mapped = match text {
                "<" => Some("lt"),
                "<=" => Some("lte"),
                ">" => Some("gt"),
                ">=" => Some("gte"),
                "==" => Some("eq"),
                "~=" => Some("ne"),
                _ => None,
            };
            if let Some(func) = mapped {
                let lhs = condition_expr(src, tokens, lo, i);
                let rhs = condition_expr(src, tokens, i + 1, hi);
                return format!("{}({}, {})", func, lhs, rhs);
            }
        }
        match text {
            "(" => paren += 1,
            ")" => paren -= 1,
            "[" => bracket += 1,
            "]" => bracket -= 1,
            "{" => brace += 1,
            "}" => brace -= 1,
            _ => {}
        }
    }
    src[tokens[lo].start..tokens[hi - 1].end].to_string()
}

struct Transpiler<'a> {
    src: &'a str,
    tokens: Vec<Token>,
    pos: usize,
    mutable: HashSet<String>,
    loop_vars: Vec<String>,
    loop_depth: usize,
    repeat_counter: usize,
    result_var: bool,
}

impl<'a> Transpiler<'a> {
    fn new(src: &'a str) -> Result<Self, String> {
        let tokens = tokenize(src)?;
        let mutable = find_mutable(&tokens);
        let result_var = needs_result_var(&tokens);
        Ok(Self {
            src,
            tokens,
            pos: 0,
            mutable,
            loop_vars: Vec::new(),
            loop_depth: 0,
            repeat_counter: 0,
            result_var,
        })
    }

    fn raw(&self, lo: usize, hi: usize) -> String {
        self.src[self.tokens[lo].start..self.tokens[hi - 1].end].to_string()
    }

    fn text(&self, index: usize) -> &str {
        self.tokens
            .get(index)
            .map(|t| t.text.as_str())
            .unwrap_or("")
    }

    fn ident(&self, index: usize) -> bool {
        self.tokens.get(index).is_some_and(|t| t.ident)
    }

    fn expect(&mut self, text: &str) -> Result<(), String> {
        if self.text(self.pos) != text {
            return Err(format!("expected '{}' in shader source", text));
        }
        self.pos += 1;
        Ok(())
    }

    fn take_expr(&mut self, stop: &[&str], comma_aware: bool) -> Result<(String, bool), String> {
        let start = self.pos;
        let (mut paren, mut bracket, mut brace) = (0, 0, 0);
        let mut had_comma = false;
        while self.pos < self.tokens.len() {
            let text = self.text(self.pos).to_string();
            if paren == 0 && bracket == 0 && brace == 0 {
                if comma_aware && text == "," {
                    had_comma = true;
                    self.pos += 1;
                    break;
                }
                if stop.contains(&text.as_str())
                    || compound_op(&text).is_some()
                    || (self.ident(self.pos) && is_statement_keyword(&text))
                    || text == ";"
                {
                    break;
                }
                if self.pos > start && self.tokens[self.pos].line > self.tokens[self.pos - 1].line {
                    let prev = self.text(self.pos - 1).to_string();
                    let next = text.clone();
                    if !is_open_operator(&prev) && !is_expression_continuation(&next) {
                        break;
                    }
                }
            }
            match text.as_str() {
                "(" => paren += 1,
                ")" => paren -= 1,
                "[" => bracket += 1,
                "]" => bracket -= 1,
                "{" => brace += 1,
                "}" => brace -= 1,
                _ => {}
            }
            self.pos += 1;
        }
        if self.pos == start {
            return Err("expected expression in shader source".into());
        }
        let end = if had_comma { self.pos - 1 } else { self.pos };
        Ok((self.raw(start, end), had_comma))
    }

    fn take_condition(&mut self, stop: &str) -> Result<String, String> {
        let start = self.pos;
        let (mut paren, mut bracket, mut brace) = (0, 0, 0);
        while self.pos < self.tokens.len() {
            let text = self.text(self.pos).to_string();
            if paren == 0
                && bracket == 0
                && brace == 0
                && (text == stop || (self.ident(self.pos) && is_statement_keyword(&text)))
            {
                break;
            }
            match text.as_str() {
                "(" => paren += 1,
                ")" => paren -= 1,
                "[" => bracket += 1,
                "]" => bracket -= 1,
                "{" => brace += 1,
                "}" => brace -= 1,
                _ => {}
            }
            self.pos += 1;
        }
        if self.pos == start {
            return Err("expected condition in shader source".into());
        }
        Ok(condition_expr(self.src, &self.tokens, start, self.pos))
    }

    fn emit_block(&mut self, stop: &[&str]) -> Result<String, String> {
        let mut out = String::new();
        while self.pos < self.tokens.len() {
            let text = self.text(self.pos).to_string();
            if self.ident(self.pos) && stop.contains(&text.as_str()) {
                break;
            }
            if self.ident(self.pos) && matches!(text.as_str(), "end" | "else" | "elseif" | "until")
            {
                return Err(format!("unexpected '{}' in shader source", text));
            }
            if self.pos + 1 >= self.tokens.len() {
                return Err("unexpected end of shader source".into());
            }
            let chunk = match text.as_str() {
                "if" if self.ident(self.pos) => self.emit_if()?,
                "do" if self.ident(self.pos) => self.emit_do()?,
                "while" if self.ident(self.pos) => self.emit_while()?,
                "repeat" if self.ident(self.pos) => self.emit_repeat()?,
                "for" if self.ident(self.pos) => self.emit_for()?,
                "local" if self.ident(self.pos) => self.emit_local()?,
                "return" if self.ident(self.pos) => self.emit_return()?,
                "break" | "continue" if self.ident(self.pos) => {
                    if self.loop_depth == 0 {
                        return Err(format!("'{}' outside loop in shader source", text));
                    }
                    self.pos += 1;
                    if self.text(self.pos) == ";" {
                        self.pos += 1;
                    }
                    let call = if text == "break" {
                        "loop_break()"
                    } else {
                        "loop_continue()"
                    };
                    call.to_string()
                }
                _ if self.ident(self.pos)
                    && (self.text(self.pos + 1) == "="
                        || compound_op(self.text(self.pos + 1)).is_some())
                    && self.mutable.contains(&text) =>
                {
                    self.emit_assign()?
                }
                _ if self.ident(self.pos) && compound_op(self.text(self.pos + 1)).is_some() => {
                    return Err(format!(
                        "compound assignment requires mutable shader variable '{}'",
                        text
                    ));
                }
                _ => self.emit_raw_statement()?,
            };
            out.push_str(&chunk);
            out.push('\n');
        }
        Ok(out)
    }

    fn emit_if(&mut self) -> Result<String, String> {
        self.expect("if")?;
        let mut branches = Vec::new();
        let cond = self.take_condition("then")?;
        self.expect("then")?;
        let body = self.emit_block(&["elseif", "else", "end"])?;
        branches.push((cond, body));
        while self.text(self.pos) == "elseif" {
            self.pos += 1;
            let cond = self.take_condition("then")?;
            self.expect("then")?;
            let body = self.emit_block(&["elseif", "else", "end"])?;
            branches.push((cond, body));
        }
        let else_body = if self.text(self.pos) == "else" {
            self.pos += 1;
            Some(self.emit_block(&["end"])?)
        } else {
            None
        };
        self.expect("end")?;
        let mut args = Vec::new();
        for (cond, body) in branches {
            args.push(cond);
            args.push(format!("function()\n{}\nend", body));
        }
        if let Some(body) = else_body {
            args.push(format!("function()\n{}\nend", body));
        }
        Ok(format!("when({})", args.join(", ")))
    }

    fn emit_do(&mut self) -> Result<String, String> {
        self.expect("do")?;
        let body = self.emit_block(&["end"])?;
        self.expect("end")?;
        Ok(format!("do\n{}\nend", body))
    }

    fn emit_while(&mut self) -> Result<String, String> {
        self.expect("while")?;
        let cond = self.take_condition("do")?;
        self.expect("do")?;
        self.loop_depth += 1;
        let body = self.emit_block(&["end"]);
        self.loop_depth -= 1;
        let body = body?;
        self.expect("end")?;
        Ok(format!("loop_while({}, function()\n{}\nend)", cond, body))
    }

    fn emit_repeat(&mut self) -> Result<String, String> {
        self.expect("repeat")?;
        self.loop_depth += 1;
        let body = self.emit_block(&["until"]);
        self.loop_depth -= 1;
        let body = body?;
        self.expect("until")?;
        let start = self.pos;
        let _ = self.take_expr(&[], false)?;
        let cond = condition_expr(self.src, &self.tokens, start, self.pos);
        if cond.is_empty() {
            return Err("expected condition in shader source".into());
        }
        let flag = format!("__shadran_first_{}", self.repeat_counter);
        self.repeat_counter += 1;
        Ok(format!(
            "local {} = var(true)\nloop_while(or_({}, not_({})), function()\n{}:set(false)\n{}\nend)",
            flag, flag, cond, flag, body
        ))
    }

    fn emit_for(&mut self) -> Result<String, String> {
        self.expect("for")?;
        if !self.ident(self.pos) {
            return Err("expected loop variable in shader source".into());
        }
        let name = self.text(self.pos).to_string();
        self.pos += 1;
        if self.text(self.pos) == "in" {
            return Err("generic for loops are not supported in shaders".into());
        }
        self.expect("=")?;
        let mut bounds = Vec::new();
        loop {
            let (expr, had_comma) = self.take_expr(&["do"], true)?;
            bounds.push(expr);
            if !had_comma {
                break;
            }
        }
        if !(2..=3).contains(&bounds.len()) {
            return Err("for loop expects start, stop, [step]".into());
        }
        self.expect("do")?;
        self.loop_vars.push(name.clone());
        self.loop_depth += 1;
        let body = self.emit_block(&["end"]);
        self.loop_depth -= 1;
        self.loop_vars.pop();
        let body = body?;
        self.expect("end")?;
        let start = bounds.remove(0);
        Ok(format!(
            "loop({}, function({})\n{}\nend)",
            std::iter::once(start)
                .chain(bounds)
                .collect::<Vec<_>>()
                .join(", "),
            name,
            body
        ))
    }

    fn emit_local(&mut self) -> Result<String, String> {
        self.expect("local")?;
        if !self.ident(self.pos) {
            return Err("expected variable name after local".into());
        }
        let name = self.text(self.pos).to_string();
        self.pos += 1;
        if self.text(self.pos) == "," {
            return Err("multiple local variables are not supported in shaders".into());
        }
        if self.text(self.pos) != "=" {
            if self.mutable.contains(&name) {
                return Err(format!(
                    "mutable shader variable '{}' needs an initial value",
                    name
                ));
            }
            return Ok(format!("local {}", name));
        }
        self.pos += 1;
        let (expr, had_comma) = self.take_expr(&[], false)?;
        if had_comma {
            return Err("multiple local variables are not supported in shaders".into());
        }
        if self.mutable.contains(&name) {
            Ok(format!("local {} = var({})", name, expr))
        } else {
            Ok(format!("local {} = {}", name, expr))
        }
    }

    fn emit_assign(&mut self) -> Result<String, String> {
        let name = self.text(self.pos).to_string();
        self.pos += 1;
        let op = self.text(self.pos).to_string();
        self.pos += 1;
        if self.loop_vars.contains(&name) {
            return Err(format!("cannot assign to loop variable '{}'", name));
        }
        let (expr, had_comma) = self.take_expr(&[], false)?;
        if had_comma {
            return Err("multiple assignments are not supported in shaders".into());
        }
        let value = match compound_op(&op) {
            Some(symbol) => format!("{} {} {}", name, symbol, expr),
            None => expr,
        };
        Ok(format!("{}:set({})", name, value))
    }

    fn emit_return(&mut self) -> Result<String, String> {
        self.expect("return")?;
        let next = self.text(self.pos).to_string();
        if next == ";" || is_statement_keyword(&next) {
            return Err("shader must return a value".into());
        }
        let (expr, had_comma) = self.take_expr(&[], false)?;
        if had_comma {
            return Err("multiple return values are not supported in shaders".into());
        }
        if self.result_var {
            Ok(format!("__shadran_result:set(__shadran_vec4({}))", expr))
        } else {
            Ok(format!("return {}", expr))
        }
    }

    fn emit_raw_statement(&mut self) -> Result<String, String> {
        let start = self.pos;
        let (mut paren, mut bracket, mut brace) = (0, 0, 0);
        let mut nested = 0i32;
        while self.pos < self.tokens.len() {
            let text = self.text(self.pos).to_string();
            if paren == 0 && bracket == 0 && brace == 0 && nested == 0 {
                if text == ";" {
                    self.pos += 1;
                    break;
                }
                if self.pos > start && self.ident(self.pos) && is_statement_keyword(&text) {
                    break;
                }
                if self.pos > start && self.tokens[self.pos].line > self.tokens[self.pos - 1].line {
                    let prev = self.text(self.pos - 1).to_string();
                    let next = text.clone();
                    if !is_open_operator(&prev) && !is_expression_continuation(&next) {
                        break;
                    }
                }
            }
            match text.as_str() {
                "(" => paren += 1,
                ")" => paren -= 1,
                "[" => bracket += 1,
                "]" => bracket -= 1,
                "{" => brace += 1,
                "}" => brace -= 1,
                "function" | "do" if self.ident(self.pos) => nested += 1,
                "end" if self.ident(self.pos) => nested -= 1,
                _ => {}
            }
            self.pos += 1;
        }
        if self.pos == start {
            return Err("unexpected token in shader source".into());
        }
        Ok(self.raw(start, self.pos))
    }
}

pub fn transpile_shader_source(src: &str) -> Result<String, String> {
    let mut transpiler = Transpiler::new(src)?;
    let body = transpiler.emit_block(&[])?;
    if transpiler.pos < transpiler.tokens.len() {
        return Err("unexpected token in shader source".into());
    }
    if transpiler.result_var {
        Ok(format!(
            "local __shadran_result = var(v4(0, 0, 0, 1))\n{}\nreturn __shadran_result\n",
            body
        ))
    } else {
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    use super::transpile_shader_source;

    #[test]
    fn rewrites_lua_control_flow_and_mutables() {
        let src = r#"
                local c = v4(0, 0, 0, 1)
                local i = 0
                if uv.x < 0.5 and uv.y >= 0.2 then
                    c = v4(1, 0, 0, 1)
                elseif not (uv.x > 0.8) or uv.y ~= 0.0 then
                    c = v4(0, 1, 0, 1)
                else
                    c = v4(0, 0, 1, 1)
                end
                while i < 3 do
                    i = i + 1
                end
                for n = 0, 4, 0.5 do
                    c = c + v4(n * 0.01, 0, 0, 0)
                end
                return c
        "#;
        let out = transpile_shader_source(src).unwrap();
        assert!(out.contains("local c = var(v4(0, 0, 0, 1))"));
        assert!(out.contains("when(and_(lt(uv.x, 0.5), gte(uv.y, 0.2)), function()"));
        assert!(out.contains("or_(not_(gt(uv.x, 0.8)), ne(uv.y, 0.0))"));
        assert!(out.contains("c:set(v4(1, 0, 0, 1))"));
        assert!(out.contains("loop_while(lt(i, 3), function()"));
        assert!(out.contains("i:set(i + 1)"));
        assert!(out.contains("loop(0, 4, 0.5, function(n)"));
        assert!(out.contains("return c"));
    }

    #[test]
    fn hoists_returns_from_nested_blocks() {
        let out = transpile_shader_source(
            "do\n    if uv.x > 0.5 then\n        return v3(1, 0, 0)\n    end\nend\nreturn v3(0, 0, 1)",
        )
        .unwrap();
        assert!(out.starts_with("local __shadran_result = var(v4(0, 0, 0, 1))\n"));
        assert!(out.contains("__shadran_result:set(__shadran_vec4(v3(1, 0, 0)))"));
        assert!(out.ends_with("return __shadran_result\n"));
    }

    #[test]
    fn rewrites_compound_assignments_and_repeat_until() {
        let out = transpile_shader_source(
            "local c = v4(0, 0, 0, 1)\n\
             local n = 0\n\
             c += v4(1, 0, 0, 0)\n\
             c -= v4(0.5, 0, 0, 0)\n\
             n *= 2\n\
             n /= 2\n\
             n %= 3\n\
             repeat\n\
                 n += 1\n\
             until n >= 3\n\
             return c",
        )
        .unwrap();
        assert!(out.contains("c:set(c + v4(1, 0, 0, 0))"));
        assert!(out.contains("c:set(c - v4(0.5, 0, 0, 0))"));
        assert!(out.contains("n:set(n * 2)"));
        assert!(out.contains("n:set(n / 2)"));
        assert!(out.contains("n:set(n % 3)"));
        assert!(out.contains("local __shadran_first_0 = var(true)"));
        assert!(out.contains("loop_while(or_(__shadran_first_0, not_(gte(n, 3))), function()"));
        assert!(out.contains("__shadran_first_0:set(false)"));
    }

    #[test]
    fn supports_break_and_continue_in_loops() {
        let out = transpile_shader_source(
            "local i = 0\n\
             while true do\n\
                 i += 1\n\
                 if i % 2 == 0 then continue end\n\
                 if i > 9 then break; end\n\
             end\n\
             for k = 0, 5 do if k == 2 then break end continue end\n\
             repeat\n\
                 i -= 1\n\
                 if i == 3 then continue end\n\
                 if i <= 0 then break end\n\
             until i <= -10\n\
             return v4(i, 0, 0, 1)",
        )
        .unwrap();
        assert!(out.contains("loop_while("), "{out}");
        assert_eq!(out.matches("loop_break()").count(), 3, "{out}");
        assert_eq!(out.matches("loop_continue()").count(), 3, "{out}");
    }

    #[test]
    fn rejects_unsupported_shader_syntax() {
        assert!(transpile_shader_source("for k, v in pairs({1}) do end").is_err());
        assert!(transpile_shader_source("local a, b = 1, 2 return v4(a, b, 0, 1)").is_err());
        assert!(transpile_shader_source("local x return v4(x, 0, 0, 1) x = 2").is_err());
        assert!(transpile_shader_source("for n = 0, 2 do n = n + 1 end").is_err());
        for src in [
            "break return v4(1, 0, 0, 1)",
            "continue return v4(1, 0, 0, 1)",
            "if uv.x > 0.5 then break end return v4(1, 0, 0, 1)",
            "for n = 0, 2 do end break return v4(1, 0, 0, 1)",
            "while true do if uv.x > 1 then break end end continue return v4(1, 0, 0, 1)",
        ] {
            let err = transpile_shader_source(src).unwrap_err();
            assert!(err.contains("outside loop"), "{src}: {err}");
        }
    }
}
