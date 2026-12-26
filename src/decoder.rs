use std::collections::HashSet;

use serde_json::{Map, Number, Value};

use crate::config::ToonConfig;
use crate::encoder::looks_numeric;
use crate::{Error, MAX_DEPTH, Result};

/// A header field, with its nested group if it has one.
struct Field(String, Option<Vec<Field>>);

#[derive(Clone, Copy)]
struct Line<'s> {
    depth: usize,
    content: &'s str,
    number: usize,
}

struct Header {
    key: Option<String>,
    length: usize,
    keyed: bool,
    delimiter: u8,
    /// Empty unless the header is tabular.
    fields: Vec<Field>,
    inline: String,
    leaves: usize,
}

pub(crate) struct Decoder<'s> {
    indent: usize,
    strict: bool,
    /// Comment-stripped lines; `None` marks a blank line.
    lines: Vec<Option<Line<'s>>>,
    pos: usize,
    /// Line ranges of header spans, checked for blank lines in strict mode.
    spans: Vec<(usize, usize)>,
}

impl<'s> Decoder<'s> {
    pub(crate) fn decode(config: &ToonConfig, toon: &'s str) -> Result<Value> {
        let mut decoder = Self {
            indent: config.indent,
            strict: config.strict,
            lines: Vec::new(),
            pos: 0,
            spans: Vec::new(),
        };
        decoder.scan(toon)?;
        decoder.skip_blank();

        if decoder.pos >= decoder.lines.len() {
            return Ok(Value::Object(Map::new()));
        }

        let value = decoder.root()?;

        if decoder.strict {
            for &(start, end) in &decoder.spans {
                if decoder.lines[start..=end].iter().any(Option::is_none) {
                    return Err(Error::BlankLineInArrayBlock);
                }
            }
        }

        Ok(value)
    }

    fn scan(&mut self, toon: &'s str) -> Result<()> {
        let toon = toon.strip_prefix('\u{FEFF}').unwrap_or(toon);

        for (index, raw) in toon.split('\n').enumerate() {
            let raw = raw.strip_suffix('\r').unwrap_or(raw).trim_end_matches(' ');
            let content = raw.trim_start_matches(' ');

            if content.is_empty() {
                self.lines.push(None);
                continue;
            }

            if content.starts_with('#') {
                continue;
            }

            let stripped = content.trim_start_matches([' ', '\t']);
            let indentation = &raw[..raw.len() - stripped.len()];
            let tabs = indentation.matches('\t').count();
            let spaces = indentation.len() - tabs;

            if tabs > 0 && self.strict {
                return Err(Error::TabInIndentation);
            }

            if stripped.is_empty() {
                self.lines.push(None);
                continue;
            }

            if self.strict && spaces % self.indent != 0 {
                return Err(Error::InvalidIndentation {
                    indent: spaces,
                    expected: self.indent,
                });
            }

            // Non-strict mode counts each tab in the indentation as one level.
            let depth = spaces / self.indent + tabs;

            if depth >= MAX_DEPTH {
                return Err(Error::TooDeep(MAX_DEPTH));
            }

            self.lines.push(Some(Line {
                depth,
                content: stripped,
                number: index + 1,
            }));
        }

        Ok(())
    }

    fn root(&mut self) -> Result<Value> {
        let first = self.lines[self.pos].expect("blank lines are skipped");
        let content = first.content;

        if first.depth > 0 {
            return Err(Error::IndentationJump(first.number));
        }

        if let Some(header) = self.parse_header(content, 0)?
            && header.key.is_none()
        {
            self.pos += 1;
            let value = self.header_body(&header, 1)?;
            self.assert_no_trailing_content()?;

            return Ok(value);
        }

        if content == "[]" {
            self.pos += 1;
            self.assert_no_trailing_content()?;

            return Ok(Value::Array(Vec::new()));
        }

        if self.lines.iter().flatten().count() == 1 && find_unquoted(content, b':', 0).is_none() {
            self.pos += 1;

            return parse_primitive(content);
        }

        let mut object = Map::new();
        self.object_fields(&mut object, 0)?;

        Ok(Value::Object(object))
    }

    fn assert_no_trailing_content(&mut self) -> Result<()> {
        self.skip_blank();

        match self.lines.get(self.pos) {
            Some(Some(line)) => Err(Error::TrailingContent(line.number)),
            _ => Ok(()),
        }
    }

    /// Reads fields at exactly `depth` into `object` until the scope ends.
    fn object_fields(&mut self, object: &mut Map<String, Value>, depth: usize) -> Result<()> {
        while let Some(content) = self.next_line_at(depth)? {
            self.pos += 1;
            let (key, value) = self.field(content, depth + 1)?;
            self.assign(object, key, value)?;
        }

        Ok(())
    }

    /// Parses one key-value or header line whose nested content opens at `content_depth`.
    fn field(&mut self, content: &'s str, content_depth: usize) -> Result<(String, Value)> {
        if let Some(header) = self.parse_header(content, content_depth - 1)? {
            let key = header.key.clone().ok_or(Error::MisplacedHeader)?;

            return Ok((key, self.header_body(&header, content_depth)?));
        }

        let colon =
            find_unquoted(content, b':', 0).ok_or(Error::MissingSyntax("colon after key"))?;
        let key = parse_key(&content[..colon])?;
        let rest = content[colon + 1..].trim_matches(' ');

        let value = match rest {
            "" => self.nested_object(content_depth)?,
            "[]" => Value::Array(Vec::new()),
            rest => parse_primitive(rest)?,
        };

        Ok((key, value))
    }

    fn nested_object(&mut self, content_depth: usize) -> Result<Value> {
        self.open_scope(content_depth)?;

        let mut object = Map::new();
        self.object_fields(&mut object, content_depth)?;

        Ok(Value::Object(object))
    }

    /// Non-strict mode accepts a scope whose first line is indented too deep, and reads the whole
    /// scope as if it stood at `depth`.
    fn open_scope(&mut self, depth: usize) -> Result<()> {
        let Some(first) = self.peek().filter(|line| line.depth > depth) else {
            return Ok(());
        };

        if self.strict {
            return Err(Error::IndentationJump(first.number));
        }

        for line in self.lines[self.pos..].iter_mut().flatten() {
            if line.depth < depth {
                break;
            }

            if line.depth < first.depth {
                return Err(Error::IndentationJump(line.number));
            }

            line.depth -= first.depth - depth;
        }

        Ok(())
    }

    fn header_body(&mut self, header: &Header, depth: usize) -> Result<Value> {
        if !header.inline.is_empty() {
            let values = split_cells(&header.inline, header.delimiter)
                .into_iter()
                .map(parse_primitive)
                .collect::<Result<Vec<_>>>()?;
            self.assert_count(header.length, values.len())?;

            return Ok(Value::Array(values));
        }

        self.open_scope(depth)?;

        if header.keyed {
            self.keyed_body(header, depth)
        } else if header.fields.is_empty() {
            self.list_items(header, depth)
        } else {
            self.tabular_rows(header, depth)
        }
    }

    fn tabular_rows(&mut self, header: &Header, depth: usize) -> Result<Value> {
        let mut rows = Vec::new();
        let mut start = None;

        while let Some(content) = self.next_line_at(depth)? {
            let colon = find_unquoted(content, b':', 0);
            let delimiter = find_unquoted(content, header.delimiter, 0);

            if let Some(colon) = colon
                && delimiter.is_none_or(|delimiter| colon < delimiter)
            {
                break;
            }

            start.get_or_insert(self.pos);
            self.pos += 1;
            rows.push(materialize(header, &row_cells(content, header))?);
        }

        self.record_span(start);
        self.assert_count(header.length, rows.len())?;

        Ok(Value::Array(rows))
    }

    fn keyed_body(&mut self, header: &Header, depth: usize) -> Result<Value> {
        let mut object = Map::new();
        let mut count = 0;
        let mut start = None;

        while let Some(content) = self.next_line_at(depth)? {
            let colon = find_unquoted(content, b':', 0)
                .ok_or(Error::MissingSyntax("colon in keyed entry row"))?;

            start.get_or_insert(self.pos);
            self.pos += 1;
            count += 1;

            let key = parse_key(&content[..colon])?;
            let value = materialize(header, &row_cells(&content[colon + 1..], header))?;
            self.assign(&mut object, key, value)?;
        }

        self.record_span(start);
        self.assert_count(header.length, count)?;

        Ok(Value::Object(object))
    }

    fn list_items(&mut self, header: &Header, depth: usize) -> Result<Value> {
        let mut items = Vec::new();
        let mut start = None;

        while let Some(content) = self.next_line_at(depth)? {
            if !is_list_item(content) {
                break;
            }

            start.get_or_insert(self.pos);
            self.pos += 1;
            items.push(self.list_item(content[1..].trim_matches(' '), depth)?);
        }

        self.record_span(start);
        self.assert_count(header.length, items.len())?;

        Ok(Value::Array(items))
    }

    fn list_item(&mut self, content: &'s str, depth: usize) -> Result<Value> {
        match content {
            "" => return Ok(Value::Object(Map::new())),
            "[]" => return Ok(Value::Array(Vec::new())),
            _ => {}
        }

        let header = self.parse_header(content, depth + 1)?;

        if let Some(header) = &header
            && header.key.is_none()
        {
            if header.fields.is_empty() {
                return self.header_body(header, depth + 1);
            }

            return Err(Error::MisplacedHeader);
        }

        if header.is_none() && find_unquoted(content, b':', 0).is_none() {
            return parse_primitive(content);
        }

        // A first field on the hyphen line stands at depth + 1; its own content opens at depth + 2.
        let (key, value) = self.field(content, depth + 2)?;
        let mut object = Map::new();
        object.insert(key, value);
        self.object_fields(&mut object, depth + 1)?;

        Ok(Value::Object(object))
    }

    /// Parses a header on a line `level` levels deep, or returns `None` when the line isn't one.
    fn parse_header(&self, content: &str, level: usize) -> Result<Option<Header>> {
        let bytes = content.as_bytes();
        let (Some(bracket), Some(colon)) = (
            find_unquoted(content, b'[', 0),
            find_unquoted(content, b':', 0),
        ) else {
            return Ok(None);
        };

        if colon < bracket {
            return Ok(None);
        }

        let key = &content[..bracket];

        if key.ends_with([' ', '\t']) {
            return Err(Error::MalformedHeader);
        }

        let key = (bracket > 0).then(|| parse_key(key)).transpose()?;
        let close = content[bracket..]
            .find(']')
            .map(|offset| bracket + offset)
            .ok_or(Error::MalformedHeader)?;
        let (length, keyed, delimiter) =
            parse_bracket(&content[bracket + 1..close]).ok_or(Error::MalformedHeader)?;

        let mut pos = close + 1;
        let mut fields = Vec::new();

        if bytes.get(pos) == Some(&b'{') {
            fields = self.parse_field_group(content, &mut pos, delimiter, level + 1)?;
        }

        if bytes.get(pos) != Some(&b':') || (keyed && fields.is_empty()) {
            return Err(Error::MalformedHeader);
        }

        let inline = content[pos + 1..].trim_matches(' ').to_string();

        if !fields.is_empty() && !inline.is_empty() {
            return Err(Error::MalformedHeader);
        }

        let leaves = leaf_count(&fields);

        Ok(Some(Header {
            key,
            length,
            keyed,
            delimiter,
            fields,
            inline,
            leaves,
        }))
    }

    /// Parses `{a,b{c,d}}` at `pos`, leaving `pos` past the closing brace. `level` counts the
    /// nesting above it, so lines and groups share one depth budget.
    fn parse_field_group(
        &self,
        content: &str,
        pos: &mut usize,
        delimiter: u8,
        level: usize,
    ) -> Result<Vec<Field>> {
        if level > MAX_DEPTH {
            return Err(Error::TooDeep(MAX_DEPTH));
        }

        let bytes = content.as_bytes();
        let skip_spaces = |pos: &mut usize| {
            while bytes.get(*pos) == Some(&b' ') {
                *pos += 1;
            }
        };
        let mut fields: Vec<Field> = Vec::new();
        let mut names = HashSet::new();
        *pos += 1;

        loop {
            skip_spaces(pos);
            let start = *pos;
            let name = if bytes.get(*pos) == Some(&b'"') {
                let end = closing_quote(content, *pos).ok_or(Error::UnterminatedString)?;
                let name = unescape(&content[*pos + 1..end])?;
                *pos = end + 1;
                skip_spaces(pos);
                name
            } else {
                // Any other token is a literal name, such as `2key`, `x:y` or `a"b"` (spec §7.4).
                while *pos < bytes.len() && ![b'{', b'}', delimiter].contains(&bytes[*pos]) {
                    if bytes[*pos] == b'"' {
                        *pos = closing_quote(content, *pos).ok_or(Error::UnterminatedString)?;
                    }
                    *pos += 1;
                }

                let name = content[start..*pos].trim_end_matches(' ');

                // A delimiter other than the active one is a header error (spec §6).
                if name.is_empty() || name.contains([',', '\t', '|']) {
                    return Err(Error::MalformedHeader);
                }

                name.to_string()
            };

            let mut children = None;

            if bytes.get(*pos) == Some(&b'{') {
                // A nested group follows its field name directly (spec §6).
                if bytes[*pos - 1] == b' ' {
                    return Err(Error::MalformedHeader);
                }

                children = Some(self.parse_field_group(content, pos, delimiter, level + 1)?);
                skip_spaces(pos);
            }

            if self.strict && !names.insert(name.clone()) {
                return Err(Error::DuplicateKey(name));
            }

            fields.push(Field(name, children));

            match bytes.get(*pos) {
                Some(b'}') => {
                    *pos += 1;
                    return Ok(fields);
                }
                Some(&char) if char == delimiter => *pos += 1,
                _ => return Err(Error::MalformedHeader),
            }
        }
    }

    fn assign(&self, object: &mut Map<String, Value>, key: String, value: Value) -> Result<()> {
        if self.strict && object.contains_key(&key) {
            return Err(Error::DuplicateKey(key));
        }

        object.insert(key, value);

        Ok(())
    }

    fn assert_count(&self, declared: usize, actual: usize) -> Result<()> {
        if self.strict && declared != actual {
            return Err(Error::ArrayLengthMismatch { declared, actual });
        }

        Ok(())
    }

    /// The next line at exactly `depth`, or `None` once the scope ends.
    fn next_line_at(&mut self, depth: usize) -> Result<Option<&'s str>> {
        match self.peek() {
            Some(line) if line.depth > depth => Err(Error::IndentationJump(line.number)),
            Some(line) if line.depth == depth => Ok(Some(line.content)),
            _ => Ok(None),
        }
    }

    fn record_span(&mut self, start: Option<usize>) {
        if let Some(start) = start {
            let mut end = self.pos - 1;

            while self.lines[end].is_none() {
                end -= 1;
            }

            self.spans.push((start, end));
        }
    }

    fn peek(&mut self) -> Option<Line<'s>> {
        self.skip_blank();
        self.lines
            .get(self.pos)
            .map(|line| line.expect("blank lines are skipped"))
    }

    fn skip_blank(&mut self) {
        while matches!(self.lines.get(self.pos), Some(None)) {
            self.pos += 1;
        }
    }
}

fn materialize(header: &Header, cells: &[&str]) -> Result<Value> {
    if cells.len() != header.leaves {
        return Err(Error::RowWidthMismatch {
            expected: header.leaves,
            actual: cells.len(),
        });
    }

    materialize_group(&header.fields, cells, &mut 0)
}

fn materialize_group(fields: &[Field], cells: &[&str], index: &mut usize) -> Result<Value> {
    let mut object = Map::new();

    for Field(name, children) in fields {
        if let Some(children) = children {
            object.insert(name.clone(), materialize_group(children, cells, index)?);
            continue;
        }

        object.insert(name.clone(), parse_primitive(cells[*index])?);
        *index += 1;
    }

    Ok(Value::Object(object))
}

fn leaf_count(fields: &[Field]) -> usize {
    fields
        .iter()
        .map(|Field(_, children)| children.as_deref().map_or(1, leaf_count))
        .sum()
}

/// Parses the inside of `[N]`, `[N:]`, `[N|]` or `[N:\t]`.
fn parse_bracket(inside: &str) -> Option<(usize, bool, u8)> {
    let digits_end = inside
        .bytes()
        .position(|byte| !byte.is_ascii_digit())
        .unwrap_or(inside.len());
    let (digits, mut rest) = inside.split_at(digits_end);

    if digits.is_empty() || (digits.len() > 1 && digits.starts_with('0')) {
        return None;
    }

    let keyed = rest.starts_with(':');

    if keyed {
        rest = &rest[1..];
    }

    let delimiter = match rest {
        "" => b',',
        "\t" => b'\t',
        "|" => b'|',
        _ => return None,
    };

    // Digits only fail to parse when they overflow, and no array is that long.
    Some((digits.parse().unwrap_or(usize::MAX), keyed, delimiter))
}

fn row_cells<'c>(content: &'c str, header: &Header) -> Vec<&'c str> {
    let content = content.trim_matches(' ');

    if content.is_empty() {
        Vec::new()
    } else {
        split_cells(content, header.delimiter)
    }
}

fn split_cells(content: &str, delimiter: u8) -> Vec<&str> {
    let mut cells = Vec::new();
    let mut start = 0;

    while let Some(end) = find_unquoted(content, delimiter, start) {
        cells.push(content[start..end].trim_matches(' '));
        start = end + 1;
    }

    cells.push(content[start..].trim_matches(' '));
    cells
}

fn is_list_item(content: &str) -> bool {
    content == "-" || content.starts_with("- ")
}

fn find_unquoted(content: &str, needle: u8, offset: usize) -> Option<usize> {
    let bytes = content.as_bytes();
    let mut in_quotes = false;
    let mut i = offset;

    while i < bytes.len() {
        match bytes[i] {
            b'\\' if in_quotes => i += 1,
            b'"' => in_quotes = !in_quotes,
            byte if !in_quotes && byte == needle => return Some(i),
            _ => {}
        }

        i += 1;
    }

    None
}

fn closing_quote(content: &str, open: usize) -> Option<usize> {
    let bytes = content.as_bytes();
    let mut i = open + 1;

    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'"' => return Some(i),
            _ => {}
        }

        i += 1;
    }

    None
}

fn parse_key(token: &str) -> Result<String> {
    let token = token.trim_matches(' ');

    if token.starts_with('"') {
        parse_quoted(token)
    } else {
        Ok(token.to_string())
    }
}

fn parse_primitive(token: &str) -> Result<Value> {
    let token = token.trim_matches(' ');

    if token.starts_with('"') {
        return parse_quoted(token).map(Value::String);
    }

    Ok(match token {
        "null" => Value::Null,
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        token if is_number(token) => to_number(token),
        token => Value::String(token.to_string()),
    })
}

fn parse_quoted(token: &str) -> Result<String> {
    let end = closing_quote(token, 0).ok_or(Error::UnterminatedString)?;

    if end != token.len() - 1 {
        return Err(Error::ContentAfterQuote);
    }

    unescape(&token[1..end])
}

/// Whether the token matches the JSON number grammar: `^-?(0|[1-9]\d*)(\.\d+)?([eE][+-]?\d+)?$`.
fn is_number(token: &str) -> bool {
    let unsigned = token.strip_prefix('-').unwrap_or(token);

    looks_numeric(unsigned)
        && !unsigned.starts_with(['+', '-'])
        && !(unsigned.starts_with('0')
            && unsigned.as_bytes().get(1).is_some_and(u8::is_ascii_digit))
}

/// A whole number that fits becomes an `i64` or `u64`, exactly. Anything else becomes an `f64`,
/// or stays a string beyond `f64`'s range.
fn to_number(token: &str) -> Value {
    if let Some(int) = integer(token) {
        return int;
    }

    match token.parse::<f64>() {
        Ok(0.0) => Value::Number(0.into()),
        Ok(float) => {
            Number::from_f64(float).map_or_else(|| Value::String(token.into()), Value::Number)
        }
        Err(_) => Value::String(token.to_string()),
    }
}

fn integer(token: &str) -> Option<Value> {
    let (negative, token) = match token.strip_prefix('-') {
        Some(token) => (true, token),
        None => (false, token),
    };
    let (number, exponent) = match token.split_once(['e', 'E']) {
        Some((number, exponent)) => (number, exponent.parse::<i64>().ok()?),
        None => (token, 0),
    };
    let (int, fraction) = number.split_once('.').unwrap_or((number, ""));
    let digits = format!("{int}{fraction}");
    let digits = digits.trim_start_matches('0');

    if digits.is_empty() {
        return Some(Value::Number(0.into()));
    }

    // The value is `digits` times ten to the `shift`.
    let shift = exponent.checked_sub(i64::try_from(fraction.len()).ok()?)?;
    let digits = if shift < 0 {
        let cut = digits
            .len()
            .checked_sub(usize::try_from(shift.unsigned_abs()).ok()?)?;

        if cut == 0 || digits[cut..].bytes().any(|byte| byte != b'0') {
            return None;
        }

        digits[..cut].to_string()
    } else {
        let zeros = usize::try_from(shift).ok()?;

        // u64::MAX has 20 digits.
        if digits.len().saturating_add(zeros) > 20 {
            return None;
        }

        format!("{digits}{}", "0".repeat(zeros))
    };

    if negative {
        format!("-{digits}").parse::<i64>().ok().map(Value::from)
    } else {
        digits.parse::<u64>().ok().map(Value::from)
    }
}

fn unescape(string: &str) -> Result<String> {
    if !string.contains('\\') {
        return Ok(string.to_string());
    }

    let mut result = String::with_capacity(string.len());
    let mut chars = string.chars();

    while let Some(char) = chars.next() {
        if char != '\\' {
            result.push(char);
            continue;
        }

        match chars.next() {
            Some('n') => result.push('\n'),
            Some('r') => result.push('\r'),
            Some('t') => result.push('\t'),
            Some('"') => result.push('"'),
            Some('\\') => result.push('\\'),
            Some('u') => {
                let hex: String = chars.clone().take(4).collect();
                let code = (hex.len() == 4 && hex.chars().all(|c| c.is_ascii_hexdigit()))
                    .then(|| u32::from_str_radix(&hex, 16).ok())
                    .flatten()
                    .and_then(char::from_u32)
                    .ok_or_else(|| Error::InvalidEscapeSequence(format!("u{hex}")))?;
                chars.nth(3);
                result.push(code);
            }
            Some(other) => return Err(Error::InvalidEscapeSequence(other.to_string())),
            None => return Err(Error::InvalidEscapeSequence(String::new())),
        }
    }

    Ok(result)
}
