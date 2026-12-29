//! Readings of one's own: whatever a file, an address or a command says, as a number or a few words.
//!
//! The shape is the same as the AI limits from anywhere, plus plain words:
//! `{"name": "Budget", "value": 42, "unit": "°C", "of": 100, "text": "half full"}`. What a number has
//! no `of` is shown as the number itself; `used` is read as `value` with `of` beside it, for the
//! limits shape. A bare number or a line of text is a reading too.
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub name: String,
    /// The number, when the source gives one.
    pub value: Option<f64>,
    /// What the number is out of, when it stands for a share of something.
    pub of: Option<f64>,
    pub unit: String,
    /// Words beside the number, or instead of it.
    pub text: String,
}

impl Reading {
    /// The share of the whole, 0–1, when this reading stands for one.
    pub fn share(&self) -> Option<f32> {
        match (self.value, self.of) {
            (Some(v), Some(of)) if of > 0.0 && v.is_finite() => Some(((v / of) as f32).clamp(0.0, 1.0)),
            _ => None,
        }
    }
}

fn short(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

fn fields(v: &Value, fallback: &str) -> Reading {
    let name = ["name", "label", "title"].iter().find_map(|k| v.get(*k).and_then(Value::as_str)).unwrap_or(fallback);
    let number = |keys: &[&str]| keys.iter().find_map(|k| v.get(*k).and_then(Value::as_f64)).filter(|n| n.is_finite());
    let (value, of) = match (number(&["value"]), number(&["used"])) {
        (Some(value), _) => (Some(value), number(&["of"])),
        (None, Some(used)) => (Some(used), number(&["of"]).or(Some(100.0))),
        _ => (None, None),
    };
    Reading {
        name: short(name.trim(), 48),
        value,
        of,
        unit: short(v.get("unit").and_then(Value::as_str).unwrap_or("").trim(), 12),
        text: short(v.get("text").and_then(Value::as_str).unwrap_or("").trim(), 80),
    }
}

/// What a source said. `fallback` names a reading that says nothing of its own.
pub fn parse(text: &str, fallback: &str) -> Vec<Reading> {
    let text = text.trim();
    if text.is_empty() {
        return vec![];
    }
    fn from_value(v: &Value, fallback: &str) -> Vec<Reading> {
        let many = v.as_array().cloned().unwrap_or_else(|| ["accounts", "sources", "readings", "items"].iter().find_map(|k| v.get(*k).and_then(Value::as_array).cloned()).unwrap_or_default());
        if !many.is_empty() {
            return many.iter().map(|one| fields(one, fallback)).filter(|r| !r.name.is_empty() || r.value.is_some() || !r.text.is_empty()).collect();
        }
        if v.is_object() {
            let known = ["name", "label", "title", "value", "used", "of", "unit", "text"];
            if !v.as_object().is_some_and(|o| o.keys().any(|k| known.contains(&k.as_str()))) {
                return vec![];
            }
            let r = fields(v, fallback);
            return (r.value.is_some() || !r.text.is_empty() || known.iter().any(|k| v.get(*k).is_some())).then_some(r).into_iter().collect();
        }
        if v.is_number() {
            return vec![Reading { name: fallback.into(), value: v.as_f64(), ..Default::default() }];
        }
        if v.is_string() {
            return vec![Reading { name: fallback.into(), text: short(v.as_str().unwrap_or("").trim(), 80), ..Default::default() }];
        }
        vec![]
    }
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        return from_value(&v, fallback);
    }
    // A command may say more than the reading; a JSON text in it wins over the words around it.
    // (A shell fed on stdin puts its prompt in front of the answer, so look inside each line.
    // Parsed directly, never by recursing: a suffix that is not JSON would find itself again.)
    for line in text.lines() {
        for i in line.char_indices().filter_map(|(i, c)| (c == '{' || c == '[').then_some(i)) {
            if let Ok(v) = serde_json::from_str::<Value>(&line[i..]) {
                let got = from_value(&v, fallback);
                if got.iter().any(|r| r.value.is_some()) {
                    return got;
                }
            }
        }
    }
    // Not JSON: the first line that says something, as a number when it is one, as words
    // otherwise. Shell banners and prompts do not count.
    let is_noise = |l: &str| {
        let l = l.trim();
        l.is_empty() || l.starts_with("Microsoft Windows [Version") || l.starts_with("(c) Microsoft") || l.ends_with('>') || l.contains("Microsoft Corporation. All rights reserved")
    };
    let first = text.lines().map(str::trim).find(|l| !is_noise(l)).unwrap_or("");
    if let Ok(n) = first.parse::<f64>() {
        if n.is_finite() {
            return vec![Reading { name: fallback.into(), value: Some(n), ..Default::default() }];
        }
    }
    first.is_empty().then(Vec::new).unwrap_or_else(|| vec![Reading { name: fallback.into(), text: short(first, 80), ..Default::default() }])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_with_a_whole() {
        let r = parse(r#"{"name":"Tank","value":40,"of":80,"unit":"l"}"#, "x");
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].name.as_str(), r[0].value, r[0].of, r[0].unit.as_str()), ("Tank", Some(40.0), Some(80.0), "l"));
        assert_eq!(r[0].share(), Some(0.5));
    }
    #[test]
    fn used_is_read_as_value() {
        let r = parse(r#"{"label":"Tokens","used":25}"#, "x");
        assert_eq!((r[0].name.as_str(), r[0].value, r[0].of), ("Tokens", Some(25.0), Some(100.0)));
    }
    #[test]
    fn a_list_of_accounts() {
        let r = parse(r#"{"accounts":[{"name":"A","text":"fine"},{"name":"B","value":3}]}"#, "x");
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].text, "fine");
        assert_eq!(r[1].value, Some(3.0));
    }
    #[test]
    fn a_json_line_in_command_output_wins() {
        let r = parse("Microsoft Windows [Version 10.0]\n(c) Microsoft Corporation. All rights reserved.\n\nC:\\work>{\"name\":\"Test\",\"value\":42,\"of\":100}\nC:\\work>", "echo");
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].name.as_str(), r[0].value), ("Test", Some(42.0)));
    }
    #[test]
    fn braces_that_are_not_json_do_not_recurse_forever() {
        assert_eq!(parse("echo {pending} and [draft]", "cmd").first().unwrap().text, "echo {pending} and [draft]");
    }
    #[test]
    fn plain_words_and_numbers() {
        assert_eq!(parse(" 42 \nmore", "Room").first().unwrap().value, Some(42.0));
        assert_eq!(parse("half full", "Tank").first().unwrap().text, "half full");
        assert!(parse("  ", "x").is_empty());
        assert!(parse("{}", "x").is_empty());
    }
}
