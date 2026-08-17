use crate::import::xml::expand_predefined;

pub fn condense(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut pending_space = false;

    for character in raw.chars() {
        if character.is_whitespace() || character == '\u{a0}' {
            pending_space = !out.is_empty();
            continue;
        }

        if pending_space {
            out.push(' ');
            pending_space = false;
        }

        out.push(character);
    }

    out
}

const NAMED: [(&str, char); 10] = [
    ("nbsp", ' '),
    ("ndash", '\u{2013}'),
    ("mdash", '\u{2014}'),
    ("hellip", '\u{2026}'),
    ("lsquo", '\u{2018}'),
    ("rsquo", '\u{2019}'),
    ("ldquo", '\u{201c}'),
    ("rdquo", '\u{201d}'),
    ("middot", '\u{b7}'),
    ("times", '\u{d7}'),
];

fn resolve(name: &str) -> Option<char> {
    if let Some(digits) = name.strip_prefix('#') {
        let code = match digits.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => digits.parse::<u32>().ok()?,
        };

        return char::from_u32(code);
    }

    expand_predefined(name).or_else(|| {
        NAMED
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, glyph)| *glyph)
    })
}

pub fn unescape(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_string();
    }

    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;

    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at + 1..];

        match tail.find(';').filter(|end| *end <= 10) {
            Some(end) => match resolve(&tail[..end]) {
                Some(glyph) => {
                    out.push(glyph);
                    rest = &tail[end + 1..];
                }
                None => {
                    out.push('&');
                    rest = tail;
                }
            },
            None => {
                out.push('&');
                rest = tail;
            }
        }
    }

    out.push_str(rest);
    out
}

pub fn push_reference(text: &mut String, name: &str, resolved: Option<char>) {
    if let Some(character) = resolved {
        text.push(character);
    } else if let Some(character) = expand_predefined(name) {
        text.push(character);
    } else if name == "nbsp" {
        text.push(' ');
    }
}
