use serde_json::{Value, json};

pub fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |key| {
        pairs
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| (*value).to_string())
    }
}

pub fn chat_messages() -> Vec<Value> {
    vec![
        json!({"role": "system", "content": "sys"}),
        json!({"role": "user", "content": "user"}),
    ]
}
