//! Interface text. Kairo is in English only: Yapfast's translations are left
//! out of the program, and these hand every text back as it is. They stay so
//! that Yapfast's code, which marks its texts with them, works unchanged.

use std::fmt::{Display, Write};

/// Marks a constant as interface text.
pub const fn later(text: &'static str) -> &'static str {
    text
}

/// Marks `text` as interface text.
pub const fn tr(text: &'static str) -> &'static str {
    text
}

/// `text`, as `context` tells it apart from the same words elsewhere.
pub const fn tr_ctx(_context: &'static str, text: &'static str) -> &'static str {
    text
}

/// `text` with its `{}` filled in order, and `{0}`, `{1}` by place, from
/// `values`; so a language can put them in the order its sentence needs.
pub fn fill(text: &str, values: &[&dyn Display]) -> String {
    let mut next = values.iter().copied();
    render(text, |field| {
        if field.is_empty() {
            next.next()
        } else {
            values.get(field.parse::<usize>().ok()?).copied()
        }
    })
}

pub(crate) fn named(text: &str, values: &[(&str, &dyn Display)]) -> String {
    render(text, |field| {
        values
            .iter()
            .find(|(key, _)| *key == field)
            .map(|(_, value)| *value)
    })
}

/// Write values directly into one buffer. Never interpret braces in a value.
fn render<'a>(mut text: &str, mut value: impl FnMut(&str) -> Option<&'a dyn Display>) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    while let Some((before, after)) = text.split_once('{') {
        let Some((field, rest)) = after.split_once('}') else {
            break;
        };
        out.push_str(before);
        match value(field) {
            Some(value) => write!(out, "{value}").unwrap(),
            None => write!(out, "{{{field}}}").unwrap(),
        }
        text = rest;
    }
    out.push_str(text);
    out
}

/// A counted text, `one` for 1 and `other` for the rest, with `{n}` replaced
/// by the count.
pub fn trn(one: &'static str, other: &'static str, n: usize) -> String {
    named(if n == 1 { one } else { other }, &[("n", &n)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_puts_values_in_by_order_or_place() {
        assert_eq!(fill("Kick {}", &[&"Sam"]), "Kick Sam");
        assert_eq!(fill("{} of {}", &[&2, &5]), "2 of 5");
        assert_eq!(fill("{1} von {0}", &[&5, &2]), "2 von 5");
        assert_eq!(fill("{name} stays", &[&1]), "{name} stays");
        assert_eq!(fill("open {", &[&1]), "open {");
        assert_eq!(
            named("{name}: {count}", &[("name", &"{count}"), ("count", &4)]),
            "{count}: 4"
        );
    }
}
