//! Kairo: a message's inline Markdown by Discord's rules, which aren't
//! CommonMark's: `** spaced **` and `a__b__c` are styled, a style runs over
//! blank lines, and what Discord has no syntax for (`+ lists`, tables, HTML,
//! `&amp;`, `[name]: links`) shows as typed with the styles inside it.
//!
//! The text is read as Discord's client reads it: at each place the first
//! rule that fits takes its text, and what's inside is read again. Headings,
//! quotes and fenced code came apart before ([`crate::blocks`]).
//!
//! Kairo's own marks go through it too, as they're put in before the text is
//! drawn: `<font color="#rrggbb">` round a mention, and links to
//! `yapfast:...` for mentions and covered spoilers.

use std::ops::Range;

/// A style or link round some text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tag<'a> {
    Bold,
    Italic,
    Underline,
    Strike,
    /// `[text](address)`, by its address.
    Link(&'a str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event<'a> {
    Start(Tag<'a>),
    End,
    Text(&'a str),
    Code(&'a str),
    /// `<https://...>`: an address that shows as itself.
    Address(&'a str),
    /// `![text](address)`, which shows as typed: Discord has no images.
    Picture(&'a str),
    /// A `<font>` tag, either end.
    Font(&'a str),
    /// A list item's marker: how deep it is, and its number when it has one.
    Item(usize, Option<u64>),
}

/// How deep styles nest before the rest shows as typed.
const DEEPEST: usize = 24;

/// `markdown`'s text and styles in order, each with where it is.
pub fn parse(markdown: &str) -> Vec<(Event<'_>, Range<usize>)> {
    let mut parser = Parser {
        text: markdown,
        events: Vec::new(),
    };
    parser.read(0..markdown.len(), 0, false, true);
    parser.events
}

/// `markdown`'s words alone, its line breaks kept.
pub fn plain(markdown: &str) -> String {
    parse(markdown)
        .into_iter()
        .filter_map(|(event, _)| match event {
            Event::Text(text) | Event::Code(text) | Event::Address(text) | Event::Picture(text) => {
                Some(text)
            }
            _ => None,
        })
        .collect()
}

struct Parser<'a> {
    text: &'a str,
    events: Vec<(Event<'a>, Range<usize>)>,
}

/// What a stretch has no more closing marks of, so none is looked for
/// again from every opening one.
#[derive(Default)]
struct Closed {
    bold: bool,
    underline: bool,
    strike: bool,
    link: bool,
}

/// A list open while its lines are read.
struct List {
    indent: usize,
    next: Option<u64>,
}

impl<'a> Parser<'a> {
    fn words(&mut self, range: Range<usize>) {
        if range.is_empty() {
            return;
        }
        // Text that goes on from the text before it is one.
        if let Some((Event::Text(_), last)) = self.events.last_mut()
            && last.end == range.start
        {
            last.end = range.end;
            let whole = last.clone();
            let text = &self.text[whole];
            self.events.last_mut().expect("just seen").0 = Event::Text(text);
            return;
        }
        self.events
            .push((Event::Text(&self.text[range.clone()]), range));
    }

    fn read(&mut self, range: Range<usize>, depth: usize, linked: bool, fresh: bool) {
        let bytes = self.text.as_bytes();
        let end = range.end;
        let mut at = range.start;
        // Text not yet given.
        let mut from = at;
        let mut line_start = fresh;
        let mut closed = Closed::default();
        let mut lists: Vec<List> = Vec::new();
        macro_rules! give {
            ($start:expr, $stop:expr, $event:expr) => {{
                self.words(from..$start);
                self.events.push(($event, $start..$stop));
                at = $stop;
                from = at;
            }};
        }
        macro_rules! style {
            ($tag:expr, $inner:expr, $stop:expr, $linked:expr) => {{
                let (start, stop) = (at, $stop);
                self.words(from..start);
                self.events.push((Event::Start($tag), start..stop));
                self.read($inner, depth + 1, $linked, false);
                self.events.push((Event::End, start..stop));
                at = stop;
                from = at;
            }};
        }
        while at < end {
            if std::mem::take(&mut line_start) {
                if let Some(item) = item(&self.text[..end], at) {
                    while lists.last().is_some_and(|list| list.indent > item.indent) {
                        lists.pop();
                    }
                    match lists.last_mut() {
                        Some(list) if item.indent < list.indent + 2 => {
                            // Another kind of list starts at the same place.
                            if list.next.is_some() != item.number.is_some() {
                                list.next = item.number;
                            }
                        }
                        _ => lists.push(List {
                            indent: item.indent,
                            next: item.number,
                        }),
                    }
                    let level = lists.len() - 1;
                    let number = lists[level].next;
                    lists[level].next = number.map(|number| number.saturating_add(1));
                    let content = item.content.clone();
                    give!(at, content.start, Event::Item(level, number));
                    if depth < DEEPEST {
                        self.read(content.clone(), depth + 1, linked, false);
                        at = content.end;
                        from = at;
                    }
                    continue;
                }
                lists.clear();
            }
            let rest = &self.text[at..end];
            let styled = depth < DEEPEST;
            match bytes[at] {
                b'\n' => {
                    at += 1;
                    line_start = !linked;
                }
                b'\\' => {
                    // Discord's shrug keeps its backslash.
                    let shrug = self.text[..at].ends_with('\u{af}')
                        && rest[1..].starts_with("_(\u{30c4})_/\u{af}");
                    let next = rest[1..].chars().next();
                    if shrug {
                        at += 1 + "_(\u{30c4})_/\u{af}".len();
                    } else if let Some(next) =
                        next.filter(|next| !next.is_ascii_alphanumeric() && !next.is_whitespace())
                    {
                        self.words(from..at);
                        from = at + 1;
                        at = from + next.len_utf8();
                    } else {
                        at += 1;
                    }
                }
                b'`' => {
                    let run = rest.bytes().take_while(|&byte| byte == b'`').count();
                    let inner = at + run;
                    match crate::spoiler::find_run(&self.text[inner..end], &rest[..run]) {
                        Some(length) if length > 0 => {
                            let stop = inner + length + run;
                            let code = tick_spaces(&self.text[inner..inner + length]);
                            give!(at, stop, Event::Code(code));
                        }
                        _ => at = inner,
                    }
                }
                b'<' => {
                    if let Some(length) = font(rest) {
                        give!(at, at + length, Event::Font(&rest[..length]));
                    } else if let Some(length) = address(rest) {
                        give!(at, at + length, Event::Address(&rest[1..length - 1]));
                    } else {
                        at += 1;
                    }
                }
                // A custom emoji's name: its underscores aren't a style's.
                b':' => at += emoji(rest).unwrap_or(1),
                b'!' if !linked && !closed.link && rest[1..].starts_with('[') => {
                    // Discord has no images: one shows as typed.
                    match link(&rest[1..]) {
                        Some(link) => {
                            give!(
                                at,
                                at + 1 + link.length,
                                Event::Picture(&rest[..1 + link.length])
                            );
                        }
                        None => at += 1,
                    }
                }
                b'[' if !linked && styled && !closed.link => match link(rest) {
                    Some(link) => {
                        let inner = at + link.text.start..at + link.text.end;
                        style!(
                            Tag::Link(&rest[link.address.clone()]),
                            inner,
                            at + link.length,
                            true
                        );
                    }
                    None => {
                        closed.link = !rest.contains("](");
                        at += 1;
                    }
                },
                // A blank to fill in or a word starred out shows as typed.
                mark @ (b'*' | b'_' | b'~') if run(rest, mark) > 3 => at += run(rest, mark),
                b'*' if styled => {
                    let italic = star(rest);
                    let bold = if rest.starts_with("**") && !closed.bold {
                        let bold = pair(rest, b'*', b'*');
                        closed.bold = bold.is_none();
                        bold
                    } else {
                        None
                    };
                    // The longer wins, the italic when they're as long.
                    if let Some(length) = italic.filter(|&length| length >= bold.unwrap_or(0)) {
                        style!(Tag::Italic, at + 1..at + length - 1, at + length, linked);
                    } else if let Some(length) = bold {
                        style!(Tag::Bold, at + 2..at + length - 2, at + length, linked);
                    } else {
                        at += 1;
                    }
                }
                b'_' if styled => {
                    let italic = underscore(rest);
                    let line = if rest.starts_with("__") && !closed.underline {
                        let line = pair(rest, b'_', b'_');
                        closed.underline = line.is_none();
                        line
                    } else {
                        None
                    };
                    if let Some(length) = italic.filter(|&length| length >= line.unwrap_or(0)) {
                        style!(Tag::Italic, at + 1..at + length - 1, at + length, linked);
                    } else if let Some(length) = line {
                        style!(Tag::Underline, at + 2..at + length - 2, at + length, linked);
                    } else {
                        at += 1;
                    }
                }
                b'~' if styled && !closed.strike && rest.starts_with("~~") => {
                    match pair(rest, b'~', b'_') {
                        Some(length) => {
                            style!(Tag::Strike, at + 2..at + length - 2, at + length, linked);
                        }
                        None => {
                            closed.strike = true;
                            at += 2;
                        }
                    }
                }
                _ => at += rest.chars().next().map_or(1, char::len_utf8),
            }
        }
        self.words(from.min(end)..end);
    }
}

/// How many of `mark` `text` starts with.
fn run(text: &str, mark: u8) -> usize {
    text.bytes().take_while(|&byte| byte == mark).count()
}

struct Item {
    indent: usize,
    number: Option<u64>,
    /// Its text: to the next line that isn't indented under it.
    content: Range<usize>,
}

/// A list's item on the line at `at`: `- `, `* ` or `1. ` and some text.
fn item(text: &str, at: usize) -> Option<Item> {
    let marker = |at: usize| -> Option<(usize, Option<u64>, usize)> {
        let line = &text[at..];
        let line = &line[..line.find('\n').unwrap_or(line.len())];
        let marked = line.trim_start_matches(' ');
        let indent = line.len() - marked.len();
        let (number, after) = if let Some(after) = marked.strip_prefix(['-', '*']) {
            (None, after)
        } else {
            let digits = marked.bytes().take_while(u8::is_ascii_digit).count();
            let after = marked[digits..].strip_prefix('.')?;
            (Some(marked[..digits].parse().ok()?), after)
        };
        let words = after.trim_start_matches(' ');
        (words.len() < after.len() && !words.trim().is_empty())
            .then(|| (indent, number, at + line.len() - words.len()))
    };
    let (indent, number, start) = marker(at)?;
    let mut end = start;
    loop {
        end += text[end..].find('\n').unwrap_or(text.len() - end);
        let next = end + 1;
        if next >= text.len() || !text[next..].starts_with(' ') || marker(next).is_some() {
            break;
        }
        end = next;
    }
    Some(Item {
        indent,
        number,
        content: start..end,
    })
}

/// Code with the space Discord drops beside a backtick at either end.
fn tick_spaces(code: &str) -> &str {
    let mut code = code;
    if code.starts_with(' ') && code.trim_start_matches(' ').starts_with('`') {
        code = &code[1..];
    }
    if code.ends_with(' ') && code.trim_end_matches(' ').ends_with('`') {
        code = &code[..code.len() - 1];
    }
    code
}

/// Kairo's own colour tag `text` starts with, by its length.
fn font(text: &str) -> Option<usize> {
    const END: &str = "</font>";
    const START: &str = "<font color=\"#";
    if text.starts_with(END) {
        return Some(END.len());
    }
    let rest = text.strip_prefix(START)?;
    let colour = rest.get(..6)?;
    (colour.bytes().all(|byte| byte.is_ascii_hexdigit()) && rest[6..].starts_with("\">"))
        .then_some(START.len() + 8)
}

/// `<scheme://address>` at `text`'s start, by its length.
fn address(text: &str) -> Option<usize> {
    let end = text.find(['>', ' ', '\n'])?;
    let inside = &text[1..end];
    let (scheme, rest) = inside.split_once(":/")?;
    (text[end..].starts_with('>')
        && !rest.is_empty()
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"+.-".contains(&byte)))
    .then_some(end + 1)
}

/// `:name:` at `text`'s start, by its length.
fn emoji(text: &str) -> Option<usize> {
    let name = text[1..]
        .bytes()
        .take_while(|byte| byte.is_ascii_alphanumeric() || b"_~+-".contains(byte))
        .count();
    (name >= 2 && text[1 + name..].starts_with(':')).then_some(name + 2)
}

/// `length` of the text between a pair of doubled `mark`s, marks and all:
/// at least a character, up to the first pair without `not` after it.
fn pair(text: &str, mark: u8, not: u8) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut at = 2;
    // Strikethrough doesn't read escapes.
    let escapes = mark != b'~';
    let step = |at: usize| {
        if escapes && bytes[at] == b'\\' {
            1 + text[at + 1..].chars().next().map_or(0, char::len_utf8)
        } else {
            text[at..].chars().next().map_or(1, char::len_utf8)
        }
    };
    if at >= bytes.len() {
        return None;
    }
    at += step(at);
    while at + 1 < bytes.len() {
        if bytes[at] == mark && bytes[at + 1] == mark && bytes.get(at + 2) != Some(&not) {
            return Some(at + 2);
        }
        at += step(at);
    }
    None
}

/// `*italic*` at `text`'s start, by its length: no space inside either end,
/// and `**` inside it is bold's.
fn star(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    if text[1..].chars().next()?.is_whitespace() {
        return None;
    }
    let mut at = 1;
    while at < bytes.len() {
        match bytes[at] {
            b'*' if bytes.get(at + 1) == Some(&b'*') => at += 2,
            b'*' => return (at > 1 && !ends_in_space(&text[1..at])).then_some(at + 1),
            b'\\' => at += 1 + text[at + 1..].chars().next()?.len_utf8(),
            _ => at += text[at..].chars().next()?.len_utf8(),
        }
    }
    None
}

fn ends_in_space(text: &str) -> bool {
    text.ends_with(char::is_whitespace)
}

/// `_italic_` at `text`'s start, by its length: it doesn't end inside a word.
fn underscore(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut at = 1;
    while at < bytes.len() {
        match bytes[at] {
            b'_' => {
                let in_word = bytes
                    .get(at + 1)
                    .is_some_and(|&next| next.is_ascii_alphanumeric() || next == b'_');
                if at > 1 && !in_word {
                    return Some(at + 1);
                }
                if bytes.get(at + 1) != Some(&b'_') {
                    return None;
                }
                at += 2;
            }
            b'\\' => at += 1 + text[at + 1..].chars().next()?.len_utf8(),
            _ => at += text[at..].chars().next()?.len_utf8(),
        }
    }
    None
}

struct Link {
    text: Range<usize>,
    address: Range<usize>,
    length: usize,
}

/// `[text](address)` at `text`'s start; the address may be in `<>`, and may
/// have a title after it. It needs a scheme, or it's only brackets.
fn link(text: &str) -> Option<Link> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut at = 0;
    let close = loop {
        match *bytes.get(at)? {
            b'\\' => at += 1,
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    break at;
                }
            }
            _ => {}
        }
        at += text.get(at..)?.chars().next()?.len_utf8();
    };
    if text[1..close].trim().is_empty() || !text[close + 1..].starts_with('(') {
        return None;
    }
    let blank = |at: usize| at + text[at..].len() - text[at..].trim_start().len();
    let open = blank(close + 2);
    let (address, after) = if text[open..].starts_with('<') {
        let length = text[open + 1..].find(['>', '\n'])?;
        if !text[open + 1 + length..].starts_with('>') {
            return None;
        }
        (open + 1..open + 1 + length, open + length + 2)
    } else {
        let mut brackets = 0usize;
        let length = text[open..].find(|c: char| match c {
            '(' => {
                brackets += 1;
                false
            }
            ')' if brackets == 0 => true,
            ')' => {
                brackets -= 1;
                false
            }
            c => c.is_whitespace(),
        })?;
        (open..open + length, open + length)
    };
    let mut after = blank(after);
    if let Some(quote) = text[after..].chars().next().filter(|c| "\"'".contains(*c)) {
        after = blank(after + 2 + text[after + 1..].find(quote)?);
    }
    let inside = &text[address.clone()];
    let scheme = inside.find(':').is_some_and(|colon| {
        colon > 0
            && inside[..colon]
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric())
    });
    (scheme && text[after..].starts_with(')')).then_some(Link {
        text: 1..close,
        address,
        length: after + 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `text` as read, each style in its own brackets.
    fn read(text: &str) -> String {
        let mut out: Vec<String> = Vec::new();
        for (event, _) in parse(text) {
            match event {
                Event::Start(Tag::Bold) => out.push("b(".into()),
                Event::Start(Tag::Italic) => out.push("i(".into()),
                Event::Start(Tag::Underline) => out.push("u(".into()),
                Event::Start(Tag::Strike) => out.push("s(".into()),
                Event::Start(Tag::Link(to)) => out.push(format!("l{to}(")),
                Event::End => out.push(")".into()),
                Event::Text(text) | Event::Picture(text) => out.push(text.into()),
                Event::Code(code) => out.push(format!("`{code}`")),
                Event::Address(to) => out.push(format!("<{to}>")),
                Event::Font(_) => out.push("%".into()),
                Event::Item(depth, number) => out.push(match number {
                    Some(number) => format!("{depth}:{number} "),
                    None => format!("{depth}:- "),
                }),
            }
        }
        out.concat()
    }

    #[test]
    fn styles_follow_discords_rules() {
        for (typed, shown) in [
            ("** spaced **", "b( spaced )"),
            ("**\"q\"**after", "b(\"q\")after"),
            ("a__b__c", "au(b)c"),
            ("~~ gone ~~", "s( gone )"),
            ("**a\n\nb**", "b(a\n\nb)"),
            ("***both***", "i(b(both))"),
            ("*a **b** c*", "i(a b(b) c)"),
            ("___it___", "i(u(it))"),
            ("__**x**__", "u(b(x))"),
            ("snake_case_name", "snake_case_name"),
            ("2 * 3 * 4", "2 * 3 * 4"),
            ("*a *", "*a *"),
            ("~one~", "~one~"),
            ("**open", "**open"),
            ("f****ing _____ day", "f****ing _____ day"),
            (":cat_a: and cat_ :x_y:", ":cat_a: and cat_ :x_y:"),
            ("> \\*cackling\\*", "> *cackling*"),
            ("\\• \\a \\\n", "• \\a \\\n"),
            ("¯\\_(ツ)_/¯", "¯\\_(ツ)_/¯"),
        ] {
            assert_eq!(read(typed), shown, "{typed:?}");
        }
    }

    #[test]
    fn what_discord_hasnt_shows_as_typed() {
        for typed in [
            "&amp; &lt;3",
            "    four spaces",
            "+ plus",
            "1) one",
            "[ref]: https",
            "<me@a.example>",
            "<b>no</b>",
            "- ",
            "[x](nowhere)",
            "a [b",
        ] {
            assert_eq!(read(typed), typed);
        }
        assert_eq!(read("| **a** |\n|---|"), "| b(a) |\n|---|");
        assert_eq!(read("#### **four**"), "#### b(four)");
    }

    #[test]
    fn code_links_and_addresses() {
        for (typed, shown) in [
            ("`**a**`", "`**a**`"),
            ("`` a`b ``", "` a`b `"),
            ("`` `a` ``", "``a``"),
            (
                "[**s** [x]](https://a.b/c_(d))",
                "lhttps://a.b/c_(d)(b(s) [x])",
            ),
            ("[s](<yapfast:user/1>)", "lyapfast:user/1(s)"),
            ("[s](https://a.b \"title\")!", "lhttps://a.b(s)!"),
            ("<https://a.b/x_y_z>", "<https://a.b/x_y_z>"),
            ("<font color=\"#a1b2c3\">x</font>", "%x%"),
            ("![x](https://a.b)", "![x](https://a.b)"),
        ] {
            assert_eq!(read(typed), shown, "{typed:?}");
        }
    }

    #[test]
    fn lists_nest_and_count() {
        assert_eq!(
            read("- **a**\n  more\n  - in\n- c"),
            "0:- b(a)\n  more\n1:- in\n0:- c"
        );
        assert_eq!(read("3. x\n3. y\ntext\n1. z"), "0:3 x\n0:4 y\ntext\n0:1 z");
        assert_eq!(read("**Buy:\n- milk**"), "b(Buy:\n0:- milk)");
        assert_eq!(read("- a **b\n- c** d"), "0:- a **b\n0:- c** d");
    }

    /// Whatever is typed is read quickly, and every character of it is
    /// somewhere.
    #[test]
    fn anything_typed_is_read() {
        for piece in [
            "*", "_", "**a", "[", "[x](", "`", "``", "~~a", "||", "\\", "- ", "*_~~**__", "<",
            ":a", "é*", "\n- *",
        ] {
            let text: String = piece.repeat(4000 / piece.len());
            let start = std::time::Instant::now();
            let events = parse(&text);
            assert!(start.elapsed().as_millis() < 1500, "{piece:?}");
            assert!(
                events
                    .iter()
                    .all(|(_, range)| text.get(range.clone()).is_some())
            );
        }
    }
}
