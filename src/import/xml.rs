use std::collections::HashMap;

pub fn expand_predefined(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => None,
    }
}

pub fn parse_doctype_entities(doctype: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for chunk in doctype.split("<!ENTITY").skip(1) {
        let Some((name, rest)) = chunk.trim_start().split_once(char::is_whitespace) else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix('"') else {
            continue;
        };
        if let Some((description, _)) = rest.split_once('"') {
            out.insert(name.to_string(), description.to_string());
        }
    }
    out
}
