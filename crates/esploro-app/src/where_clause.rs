use std::ops::Range;

use esploro_core::DbDriver;
use esploro_core::data::ResultColumn;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SuggestKind {
    Column,
    Operator,
    Keyword,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SuggestItem {
    pub label: String,
    pub detail: String,
    pub kind: SuggestKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestions {
    pub start: usize,
    pub end: usize,
    pub items: Vec<SuggestItem>,
}

const OPERATORS: [&str; 10] = [
    "=",
    "!=",
    ">",
    "<",
    ">=",
    "<=",
    "LIKE",
    "ILIKE",
    "IS NULL",
    "IS NOT NULL",
];

const LOGICAL: [&str; 2] = ["AND", "OR"];

const RESERVED: [&str; 29] = [
    "all", "and", "as", "asc", "between", "by", "case", "desc", "distinct", "else", "end", "false",
    "from", "group", "having", "in", "is", "like", "limit", "not", "null", "or", "order", "select",
    "then", "true", "when", "where", "ilike",
];

const NUMERIC_TYPES: [&str; 20] = [
    "int",
    "int2",
    "int4",
    "int8",
    "integer",
    "bigint",
    "smallint",
    "tinyint",
    "mediumint",
    "serial",
    "bigserial",
    "float",
    "float4",
    "float8",
    "double",
    "decimal",
    "numeric",
    "real",
    "money",
    "double precision",
];

fn clamp_caret(text: &str, caret: usize) -> usize {
    let mut at = caret.min(text.len());
    while at > 0 && !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

fn is_token_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '$' | '"' | '`')
}

fn unquote_word(word: &str) -> &str {
    word.trim_matches(|c| c == '"' || c == '`')
}

fn trailing_word(text: &str) -> Option<(&str, usize)> {
    let trimmed = text.trim_end();
    if trimmed.is_empty() {
        return None;
    }
    let end = trimmed.len();
    let mut start = end;
    for (idx, c) in trimmed.char_indices().rev() {
        if is_token_char(c) {
            start = idx;
        } else {
            break;
        }
    }
    if start == end {
        None
    } else {
        Some((&trimmed[start..end], start))
    }
}

pub fn inside_single_quote(text: &str) -> bool {
    let mut inside = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\'' {
            continue;
        }
        if inside && chars.peek() == Some(&'\'') {
            chars.next();
            continue;
        }
        inside = !inside;
    }
    inside
}

fn is_safe_identifier(name: &str, driver: &DbDriver) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let lower = name.to_lowercase();
    if RESERVED.contains(&lower.as_str()) {
        return false;
    }
    match driver {
        DbDriver::Mysql => {
            (first.is_ascii_alphabetic() || first == '_')
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
        }
        DbDriver::Postgres => {
            (first.is_ascii_lowercase() || first == '_')
                && chars
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '$')
        }
    }
}

pub fn format_identifier(name: &str, driver: &DbDriver) -> String {
    if is_safe_identifier(name, driver) {
        return name.to_string();
    }
    match driver {
        DbDriver::Mysql => format!("`{}`", name.replace('`', "``")),
        DbDriver::Postgres => format!("\"{}\"", name.replace('"', "\"\"")),
    }
}

fn quote_string(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn column_type_base(data_type: &str) -> String {
    let lower = data_type.to_lowercase();
    let base = match lower.find('(') {
        Some(idx) if lower.ends_with(')') => lower[..idx].to_string(),
        _ => lower,
    };
    base.trim().to_string()
}

fn should_keep_bare_value(value: &str, data_type: Option<&str>) -> bool {
    let lower = value.to_lowercase();
    if matches!(lower.as_str(), "null" | "true" | "false") {
        return true;
    }
    let numeric = {
        let digits = value.strip_prefix('-').unwrap_or(value);
        !digits.is_empty()
            && digits.chars().all(|c| c.is_ascii_digit() || c == '.')
            && digits.matches('.').count() <= 1
            && digits != "."
    };
    numeric
        && data_type.is_some_and(|dt| {
            let base = column_type_base(dt);
            NUMERIC_TYPES.contains(&base.as_str())
        })
}

pub fn operator_ranges(text: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut in_string = false;
    while i < bytes.len() {
        let Some(c) = text[i..].chars().next() else {
            break;
        };
        if c == '\'' {
            if in_string && bytes.get(i + 1) == Some(&b'\'') {
                i += 2;
                continue;
            }
            in_string = !in_string;
            i += 1;
            continue;
        }
        if in_string {
            i += c.len_utf8();
            continue;
        }
        let rest = &text[i..];
        let lower = rest.to_ascii_lowercase();
        let mut matched = None;
        for word in ["is not null", "is null", "ilike", "like"] {
            if lower.starts_with(word) {
                let before_ok = i == 0
                    || !text[..i]
                        .chars()
                        .next_back()
                        .is_some_and(|c| c.is_alphanumeric() || c == '_');
                let after = i + word.len();
                let after_ok = after == text.len()
                    || !text[after..]
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_alphanumeric() || c == '_');
                if before_ok && after_ok {
                    matched = Some(word.len());
                    break;
                }
            }
        }
        if let Some(len) = matched {
            ranges.push(i..i + len);
            i += len;
            continue;
        }
        if rest.starts_with("!=")
            || rest.starts_with("<>")
            || rest.starts_with(">=")
            || rest.starts_with("<=")
        {
            ranges.push(i..i + 2);
            i += 2;
            continue;
        }
        if matches!(c, '=' | '>' | '<') {
            ranges.push(i..i + 1);
            i += 1;
            continue;
        }
        i += c.len_utf8();
    }
    ranges
}

fn symbol_operator_at(text: &str, pos: usize) -> Option<(usize, usize)> {
    for range in operator_ranges(text) {
        let raw = &text[range.clone()];
        if raw.chars().any(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        if pos >= range.start && pos <= range.end {
            return Some((range.start, range.end));
        }
    }
    None
}

fn token_span(text: &str, caret: usize) -> (usize, usize, String) {
    let mut start = caret;
    for (idx, c) in text[..caret].char_indices().rev() {
        if is_token_char(c) {
            start = idx;
        } else {
            break;
        }
    }
    let mut end = caret;
    for (idx, c) in text[caret..].char_indices() {
        if is_token_char(c) {
            end = caret + idx + c.len_utf8();
        } else {
            break;
        }
    }
    let typed = unquote_word(&text[start..caret]).to_string();
    (start, end, typed)
}

fn column_match<'a>(columns: &'a [ResultColumn], word: &str) -> Option<&'a ResultColumn> {
    let name = unquote_word(word).to_lowercase();
    columns
        .iter()
        .find(|column| column.name.to_lowercase() == name)
}

fn normalize_operator_key(text: &str) -> String {
    let mut parts = Vec::new();
    for word in text.split_whitespace() {
        parts.push(word.to_uppercase());
    }
    parts.join(" ")
}

fn operator_context_start(
    text: &str,
    token_start: usize,
    columns: &[ResultColumn],
) -> Option<usize> {
    let prefix = &text[..token_start];
    let (word, word_start) = trailing_word(prefix)?;
    let lower = word.to_lowercase();
    if lower == "is" || lower == "not" {
        let mut op_start = word_start;
        if let Some((prev, prev_start)) = trailing_word(&text[..op_start]) {
            if prev.eq_ignore_ascii_case("is") {
                op_start = prev_start;
            }
        }
        let (col_word, _) = trailing_word(&text[..op_start])?;
        if column_match(columns, col_word).is_some() {
            return Some(op_start);
        }
        return None;
    }
    if column_match(columns, word).is_some() {
        return Some(token_start);
    }
    None
}

fn column_matches(columns: &[ResultColumn], query: &str) -> Vec<SuggestItem> {
    let query = query.to_lowercase();
    let mut items: Vec<(bool, String, String)> = columns
        .iter()
        .filter_map(|column| {
            let lower = column.name.to_lowercase();
            if query.is_empty() || lower.contains(&query) {
                Some((
                    !query.is_empty() && lower.starts_with(&query),
                    column.name.clone(),
                    column.data_type.clone(),
                ))
            } else {
                None
            }
        })
        .collect();
    items.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    items
        .into_iter()
        .map(|(_, name, data_type)| SuggestItem {
            label: name,
            detail: data_type,
            kind: SuggestKind::Column,
        })
        .collect()
}

fn operator_matches(typed: &str) -> Option<Vec<SuggestItem>> {
    let needle = normalize_operator_key(typed);
    let lower = needle.to_lowercase();
    if !lower.is_empty()
        && OPERATORS
            .iter()
            .any(|op| normalize_operator_key(op).to_lowercase() == lower)
    {
        return None;
    }
    let mut matches: Vec<(bool, &str)> = OPERATORS
        .iter()
        .filter_map(|op| {
            let key = normalize_operator_key(op).to_lowercase();
            if lower.is_empty() || key.contains(&lower) {
                Some((!lower.is_empty() && key.starts_with(&lower), *op))
            } else {
                None
            }
        })
        .collect();
    if matches.is_empty() {
        return None;
    }
    matches.sort_by(|a, b| b.0.cmp(&a.0));
    Some(
        matches
            .into_iter()
            .map(|(_, op)| SuggestItem {
                label: op.to_string(),
                detail: "operator".to_string(),
                kind: SuggestKind::Operator,
            })
            .collect(),
    )
}

fn logical_matches(typed: &str) -> Option<Vec<SuggestItem>> {
    let lower = typed.to_lowercase();
    if lower.is_empty() {
        return None;
    }
    let mut matches: Vec<(bool, &str)> = LOGICAL
        .iter()
        .filter_map(|word| {
            let key = word.to_lowercase();
            if key.contains(&lower) {
                Some((key.starts_with(&lower), *word))
            } else {
                None
            }
        })
        .collect();
    if matches.is_empty() {
        return None;
    }
    matches.sort_by(|a, b| b.0.cmp(&a.0));
    Some(
        matches
            .into_iter()
            .map(|(_, word)| SuggestItem {
                label: word.to_string(),
                detail: "keyword".to_string(),
                kind: SuggestKind::Keyword,
            })
            .collect(),
    )
}

fn looks_like_value_end(text: &str, columns: &[ResultColumn]) -> bool {
    let trimmed = text.trim_end();
    if trimmed.is_empty() {
        return false;
    }
    let Some(last) = trimmed.chars().next_back() else {
        return false;
    };
    if matches!(last, '\'' | '"' | '`' | ')' | ']') || last.is_ascii_digit() {
        return true;
    }
    if let Some((word, _)) = trailing_word(trimmed) {
        let lower = unquote_word(word).to_lowercase();
        if matches!(lower.as_str(), "true" | "false" | "null") {
            return true;
        }
        if column_match(columns, word).is_some() {
            return false;
        }
        return true;
    }
    false
}

fn is_logical_word(word: &str) -> bool {
    matches!(word.to_lowercase().as_str(), "and" | "or" | "where" | "not")
}

pub fn suggestions(
    text: &str,
    caret: usize,
    columns: &[ResultColumn],
    _driver: &DbDriver,
) -> Option<Suggestions> {
    let caret = clamp_caret(text, caret);
    let before = &text[..caret];
    if inside_single_quote(before) {
        return None;
    }
    if let Some((start, end)) = symbol_operator_at(text, caret) {
        let current = normalize_operator_key(&text[start..end]);
        let mut ordered: Vec<&str> = Vec::new();
        if let Some(current_op) = OPERATORS
            .iter()
            .find(|op| normalize_operator_key(op) == current)
        {
            ordered.push(current_op);
        }
        for op in OPERATORS {
            if !ordered.contains(&op) {
                ordered.push(op);
            }
        }
        let items = ordered
            .into_iter()
            .map(|op| SuggestItem {
                label: op.to_string(),
                detail: if normalize_operator_key(op) == current {
                    "current".to_string()
                } else {
                    "operator".to_string()
                },
                kind: SuggestKind::Operator,
            })
            .collect();
        return Some(Suggestions { start, end, items });
    }
    let (token_start, token_end, typed) = token_span(text, caret);
    let prefix = text[..token_start].trim_end();
    let ends_with_column = if prefix.is_empty() {
        true
    } else if prefix.ends_with('(') || prefix.ends_with(',') {
        true
    } else {
        trailing_word(prefix).is_some_and(|(word, _)| is_logical_word(word))
    };
    if ends_with_column {
        if columns.is_empty() {
            return None;
        }
        let items = column_matches(columns, &typed);
        if items.is_empty() {
            return None;
        }
        return Some(Suggestions {
            start: token_start,
            end: token_end,
            items,
        });
    }
    if let Some(op_start) = operator_context_start(text, token_start, columns) {
        let effective = &text[op_start..caret];
        let items = operator_matches(effective)?;
        return Some(Suggestions {
            start: op_start,
            end: token_end,
            items,
        });
    }
    if !typed.is_empty() && looks_like_value_end(&text[..token_start], columns) {
        let items = logical_matches(&typed)?;
        return Some(Suggestions {
            start: token_start,
            end: token_end,
            items,
        });
    }
    None
}

fn has_following_value(text: &str, end: usize) -> bool {
    let rest = text[end.min(text.len())..].trim_start();
    if rest.is_empty() || rest.starts_with(')') {
        return false;
    }
    let first = rest
        .split(|c: char| c.is_whitespace() || matches!(c, ')' | ','))
        .next()
        .unwrap_or("");
    !matches!(first.to_lowercase().as_str(), "and" | "or")
}

fn following_value_end(text: &str, end: usize) -> Option<usize> {
    let mut i = end.min(text.len());
    while i < text.len() {
        let c = text[i..].chars().next()?;
        if c.is_whitespace() {
            i += c.len_utf8();
        } else {
            break;
        }
    }
    if i >= text.len() {
        return None;
    }
    let c = text[i..].chars().next()?;
    if c == ')' || c == ',' {
        return None;
    }
    if c == '\'' {
        let bytes = text.as_bytes();
        let mut j = i + 1;
        while j < bytes.len() {
            if bytes[j] == b'\'' {
                if bytes.get(j + 1) == Some(&b'\'') {
                    j += 2;
                    continue;
                }
                return Some(j + 1);
            }
            j += 1;
        }
        return Some(bytes.len());
    }
    let mut j = i;
    while j < text.len() {
        let Some(ch) = text[j..].chars().next() else {
            break;
        };
        if ch.is_alphanumeric() || matches!(ch, '_' | '$' | '.' | '-') {
            j += ch.len_utf8();
        } else {
            break;
        }
    }
    if j == i {
        return None;
    }
    let word = &text[i..j];
    if matches!(word.to_lowercase().as_str(), "and" | "or") {
        return None;
    }
    Some(j)
}

pub fn apply_completion(
    edit: &mut rune::TextEdit,
    suggestions: &Suggestions,
    item: &SuggestItem,
    driver: &DbDriver,
) -> usize {
    let start = suggestions.start;
    let end = suggestions.end;
    let existing = edit.text.get(start..end).unwrap_or("").to_string();
    let (replace_end, insert, caret) = match item.kind {
        SuggestKind::Column => {
            let ident = format_identifier(&item.label, driver);
            let insert = format!("{ident} ");
            let caret = start + insert.len();
            (end, insert, caret)
        }
        SuggestKind::Keyword => {
            let insert = format!("{} ", item.label);
            let caret = start + insert.len();
            (end, insert, caret)
        }
        SuggestKind::Operator => {
            let op = if item.label.chars().any(|c| c.is_ascii_alphabetic()) {
                normalize_operator_key(&item.label)
            } else {
                item.label.clone()
            };
            let is_null = matches!(op.as_str(), "IS NULL" | "IS NOT NULL");
            if is_null {
                let replace_end = following_value_end(&edit.text, end).unwrap_or(end);
                (replace_end, op.clone(), start + op.len())
            } else {
                let current_null = matches!(
                    normalize_operator_key(&existing).as_str(),
                    "IS NULL" | "IS NOT NULL"
                );
                if has_following_value(&edit.text, end) && !current_null {
                    (end, op.clone(), start + op.len())
                } else {
                    let insert = format!("{op} ''");
                    let caret = start + insert.len() - 1;
                    (end, insert, caret)
                }
            }
        }
    };
    edit.set_selection(start, replace_end.min(edit.text.len()));
    edit.insert(&insert);
    edit.set_caret(caret);
    caret
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TokenKind {
    Space,
    Atom,
    SingleString,
    DoubleQuoted,
    BacktickQuoted,
    Operator,
    Paren,
}

struct Token {
    kind: TokenKind,
    text: String,
    value: Option<String>,
}

fn read_quoted(input: &str, start: usize, quote: char) -> (Token, usize) {
    let mut i = start + quote.len_utf8();
    let mut value = String::new();
    let kind = match quote {
        '\'' => TokenKind::SingleString,
        '"' => TokenKind::DoubleQuoted,
        _ => TokenKind::BacktickQuoted,
    };
    while i < input.len() {
        let c = input[i..].chars().next().unwrap();
        let next = i + c.len_utf8();
        if c == quote {
            if input[next..].starts_with(quote) {
                value.push(quote);
                i = next + quote.len_utf8();
                continue;
            }
            i = next;
            return (
                Token {
                    kind,
                    text: input[start..i].to_string(),
                    value: Some(value),
                },
                i,
            );
        }
        value.push(c);
        i = next;
    }
    (
        Token {
            kind,
            text: input[start..].to_string(),
            value: Some(value),
        },
        input.len(),
    )
}

fn tokenize(input: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < input.len() {
        let Some(c) = input[i..].chars().next() else {
            break;
        };
        if c.is_whitespace() {
            let mut end = i + c.len_utf8();
            while end < input.len() {
                let Some(ch) = input[end..].chars().next() else {
                    break;
                };
                if !ch.is_whitespace() {
                    break;
                }
                end += ch.len_utf8();
            }
            tokens.push(Token {
                kind: TokenKind::Space,
                text: input[i..end].to_string(),
                value: None,
            });
            i = end;
            continue;
        }
        if matches!(c, '\'' | '"' | '`') {
            let (token, end) = read_quoted(input, i, c);
            tokens.push(token);
            i = end;
            continue;
        }
        let rest = &input[i..];
        if rest.starts_with("!=")
            || rest.starts_with("<>")
            || rest.starts_with(">=")
            || rest.starts_with("<=")
        {
            tokens.push(Token {
                kind: TokenKind::Operator,
                text: rest[..2].to_string(),
                value: None,
            });
            i += 2;
            continue;
        }
        if matches!(c, '=' | '>' | '<') {
            tokens.push(Token {
                kind: TokenKind::Operator,
                text: c.to_string(),
                value: None,
            });
            i += 1;
            continue;
        }
        if matches!(c, '(' | ')') {
            tokens.push(Token {
                kind: TokenKind::Paren,
                text: c.to_string(),
                value: None,
            });
            i += 1;
            continue;
        }
        let mut end = i + c.len_utf8();
        while end < input.len() {
            let Some(ch) = input[end..].chars().next() else {
                break;
            };
            if ch.is_whitespace() || matches!(ch, '\'' | '"' | '`' | '=' | '>' | '<' | '(' | ')') {
                break;
            }
            if ch == '!' && input[end + 1..].starts_with('=') {
                break;
            }
            end += ch.len_utf8();
        }
        tokens.push(Token {
            kind: TokenKind::Atom,
            text: input[i..end].to_string(),
            value: Some(input[i..end].to_string()),
        });
        i = end;
    }
    tokens
}

fn next_meaningful(tokens: &[Token], start: usize) -> Option<usize> {
    (start..tokens.len()).find(|&i| tokens[i].kind != TokenKind::Space)
}

fn token_column<'a>(token: &Token, columns: &'a [ResultColumn]) -> Option<&'a ResultColumn> {
    if !matches!(
        token.kind,
        TokenKind::Atom | TokenKind::DoubleQuoted | TokenKind::BacktickQuoted
    ) {
        return None;
    }
    let raw = token.value.as_deref().unwrap_or(&token.text);
    column_match(columns, raw)
}

fn is_comparison_operator(token: &Token) -> bool {
    if token.kind == TokenKind::Operator {
        return true;
    }
    if token.kind != TokenKind::Atom {
        return false;
    }
    matches!(token.text.to_lowercase().as_str(), "like" | "ilike")
}

fn strip_where_prefix(input: &str) -> &str {
    let trimmed = input.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 5 && trimmed[..5].eq_ignore_ascii_case("where") {
        let rest = &trimmed[5..];
        if rest.chars().next().is_none_or(|c| c.is_whitespace()) {
            return rest.trim_start();
        }
    }
    trimmed
}

pub fn normalize(input: &str, columns: &[ResultColumn], driver: &DbDriver) -> String {
    let stripped = strip_where_prefix(input);
    if columns.is_empty() {
        return stripped.to_string();
    }
    let mut tokens = tokenize(stripped);
    for i in 0..tokens.len() {
        let Some(column) = token_column(&tokens[i], columns).cloned() else {
            continue;
        };
        let Some(op_index) = next_meaningful(&tokens, i + 1) else {
            continue;
        };
        if !is_comparison_operator(&tokens[op_index]) {
            continue;
        }
        tokens[i].text = format_identifier(&column.name, driver);
        let Some(value_index) = next_meaningful(&tokens, op_index + 1) else {
            continue;
        };
        if next_meaningful(&tokens, value_index + 1).is_some_and(|next| tokens[next].text == "(") {
            continue;
        }
        match tokens[value_index].kind {
            TokenKind::SingleString => {}
            TokenKind::DoubleQuoted | TokenKind::BacktickQuoted => {
                let content = tokens[value_index].value.clone().unwrap_or_default();
                tokens[value_index].text = if let Some(referenced) = column_match(columns, &content)
                {
                    format_identifier(&referenced.name, driver)
                } else {
                    quote_string(&content)
                };
            }
            TokenKind::Atom => {
                if !should_keep_bare_value(&tokens[value_index].text, Some(&column.data_type)) {
                    let quoted = quote_string(&tokens[value_index].text);
                    tokens[value_index].text = quoted;
                }
            }
            _ => {}
        }
    }
    tokens.into_iter().map(|token| token.text).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn columns() -> Vec<ResultColumn> {
        vec![
            ResultColumn {
                name: "email".into(),
                data_type: "text".into(),
                is_nullable: true,
                is_primary_key: false,
                is_foreign_key: false,
                is_enum: false,
            },
            ResultColumn {
                name: "order_id".into(),
                data_type: "bigint".into(),
                is_nullable: false,
                is_primary_key: true,
                is_foreign_key: false,
                is_enum: false,
            },
            ResultColumn {
                name: "contact".into(),
                data_type: "text".into(),
                is_nullable: true,
                is_primary_key: false,
                is_foreign_key: false,
                is_enum: false,
            },
        ]
    }

    #[test]
    fn suggests_columns_at_expression_start_and_after_and() {
        let cols = columns();
        let driver = DbDriver::Postgres;
        let sug = suggestions("em", 2, &cols, &driver).unwrap();
        assert_eq!(sug.start, 0);
        assert_eq!(sug.end, 2);
        assert_eq!(sug.items[0].label, "email");
        assert_eq!(sug.items[0].kind, SuggestKind::Column);
        assert_eq!(sug.items[0].detail, "text");

        let text = "order_id = 1 and co";
        let sug = suggestions(text, text.len(), &cols, &driver).unwrap();
        assert_eq!(sug.items[0].label, "contact");
        assert_eq!(sug.start, text.len() - 2);
    }

    #[test]
    fn suggests_operators_after_a_column_and_hides_exact_match() {
        let cols = columns();
        let driver = DbDriver::Postgres;
        let text = "email ";
        let sug = suggestions(text, text.len(), &cols, &driver).unwrap();
        assert_eq!(sug.start, text.len());
        assert_eq!(sug.items[0].label, "=");

        let text = "email li";
        let sug = suggestions(text, text.len(), &cols, &driver).unwrap();
        assert_eq!(sug.start, 6);
        assert_eq!(sug.items[0].label, "LIKE");
        assert!(sug.items.iter().any(|item| item.label == "ILIKE"));

        assert!(suggestions("email like", 10, &cols, &driver).is_none());
    }

    #[test]
    fn suggests_is_null_operators_with_shared_start() {
        let cols = columns();
        let driver = DbDriver::Postgres;
        let text = "email is n";
        let sug = suggestions(text, text.len(), &cols, &driver).unwrap();
        assert_eq!(sug.start, 6);
        assert_eq!(sug.end, text.len());
        assert!(sug.items.iter().any(|item| item.label == "IS NULL"));
        assert!(sug.items.iter().any(|item| item.label == "IS NOT NULL"));
        assert!(suggestions("email is null", 14, &cols, &driver).is_none());
    }

    #[test]
    fn suggests_logical_words_after_a_value() {
        let cols = columns();
        let driver = DbDriver::Postgres;
        let text = "email = 'a' a";
        let sug = suggestions(text, text.len(), &cols, &driver).unwrap();
        assert_eq!(sug.items[0].label, "AND");
    }

    #[test]
    fn highlights_operators_outside_strings_only() {
        let ranges = operator_ranges("email ilike '%a = b%' and order_id >= 2");
        let found: Vec<&str> = ranges
            .iter()
            .map(|range| &"email ilike '%a = b%' and order_id >= 2"[range.clone()])
            .collect();
        assert_eq!(found, vec!["ilike", ">="]);
    }

    #[test]
    fn applies_column_and_operator_completions() {
        let cols = columns();
        let driver = DbDriver::Postgres;
        let mut edit = rune::TextEdit::default();
        edit.replace_text("em");
        edit.set_caret(2);
        let sug = suggestions(&edit.text, edit.focus, &cols, &driver).unwrap();
        let caret = apply_completion(&mut edit, &sug, &sug.items[0], &driver);
        assert_eq!(edit.text, "email ");
        assert_eq!(caret, 6);
        assert_eq!(edit.focus, 6);

        let sug = suggestions(&edit.text, edit.focus, &cols, &driver).unwrap();
        let like = sug.items.iter().find(|i| i.label == "LIKE").unwrap();
        apply_completion(&mut edit, &sug, like, &driver);
        assert_eq!(edit.text, "email LIKE ''");
        assert_eq!(edit.focus, 12);
    }

    #[test]
    fn replaces_existing_operator_without_touching_value() {
        let cols = columns();
        let driver = DbDriver::Postgres;
        let mut edit = rune::TextEdit::default();
        edit.replace_text("email = 'a'");
        edit.set_caret(7);
        let sug = suggestions(&edit.text, edit.focus, &cols, &driver).unwrap();
        let like = sug.items.iter().find(|i| i.label == "LIKE").unwrap();
        apply_completion(&mut edit, &sug, like, &driver);
        assert_eq!(edit.text, "email LIKE 'a'");
    }

    #[test]
    fn handles_unicode_values_and_identifiers() {
        let cols = columns();
        let driver = DbDriver::Postgres;
        assert_eq!(
            normalize("email = 'josé'", &cols, &driver),
            "email = 'josé'"
        );
        let text = "email ilike '%josé%'";
        let ranges = operator_ranges(text);
        assert_eq!(ranges.len(), 1);
        assert_eq!(&text[ranges[0].clone()], "ilike");
        assert_eq!(
            suggestions("em", 2, &cols, &driver).unwrap().items[0].label,
            "email"
        );
    }

    #[test]
    fn normalizes_where_clause_values_and_identifiers() {
        let cols = columns();
        let driver = DbDriver::Postgres;
        assert_eq!(
            normalize("where email ilike %clark%", &cols, &driver),
            "email ilike '%clark%'"
        );
        assert_eq!(normalize("order_id = 3", &cols, &driver), "order_id = 3");
        assert_eq!(
            normalize("EMAIL = \"ada@example.com\"", &cols, &driver),
            "email = 'ada@example.com'"
        );
    }
}
