//! The fixture of a template: the view variables and the records its model finders return.

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::error::{Error, Result};

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Fixture {
    pub variables: Value,
    pub models: Value,
    /// Overrides the language from the settings for this template.
    pub language: Option<String>,
}

pub fn parse_fixture(text: &str) -> Result<Fixture> {
    let fixture: Fixture = serde_json::from_str(text).map_err(|source| Error::InvalidJson {
        what: "the fixture",
        source,
    })?;
    if !matches!(fixture.variables, Value::Object(_) | Value::Null) {
        return Err(Error::InvalidFixture("\"variables\" must be an object"));
    }
    if !matches!(fixture.models, Value::Object(_) | Value::Null) {
        return Err(Error::InvalidFixture(
            "\"models\" must be an object of class name to record list",
        ));
    }
    Ok(fixture)
}

/// A starting fixture for a template: one variable per `@var` annotation and an
/// empty record list per `SomeModel::model()` call.
pub fn fixture_skeleton(template_source: &str) -> String {
    let mut variables = Map::new();
    for (name, type_name) in var_annotations(template_source) {
        variables
            .entry(name)
            .or_insert_with(|| placeholder(&type_name));
    }
    let mut models = Map::new();
    for class in model_classes(template_source) {
        models.entry(class).or_insert_with(|| json!([]));
    }
    let skeleton = json!({ "variables": variables, "models": models });
    serde_json::to_string_pretty(&skeleton).expect("a JSON value always serializes") + "\n"
}

/// `@var $name type` as Yii's views write it, and `@var type $name` in PHPDoc order.
fn var_annotations(source: &str) -> Vec<(String, String)> {
    let mut annotations = Vec::new();
    for (index, _) in source.match_indices("@var") {
        let mut words = source[index + "@var".len()..].split_whitespace();
        let first = words.next().unwrap_or("");
        let second = words.next().unwrap_or("");
        let (name, type_name) = match (first.strip_prefix('$'), second.strip_prefix('$')) {
            (Some(name), _) => (name, second),
            (None, Some(name)) => (name, first),
            (None, None) => continue,
        };
        let name: String = name
            .chars()
            .take_while(|character| character.is_alphanumeric() || *character == '_')
            .collect();
        if !name.is_empty() && name != "this" {
            annotations.push((name, type_name.to_owned()));
        }
    }
    annotations
}

fn placeholder(type_name: &str) -> Value {
    let type_name = type_name.trim_start_matches('?').to_ascii_lowercase();
    match type_name.as_str() {
        "string" => json!(""),
        "int" | "integer" | "float" | "double" => json!(0),
        "bool" | "boolean" => json!(false),
        "array" | "list" => json!([]),
        "" | "mixed" => Value::Null,
        _ if type_name.starts_with('*') => Value::Null,
        _ if type_name.ends_with("[]") || type_name.starts_with("array<") => json!([]),
        _ => json!({}),
    }
}

fn model_classes(source: &str) -> Vec<String> {
    source
        .match_indices("::model(")
        .filter_map(|(index, _)| {
            let before = &source[..index];
            let start = before
                .char_indices()
                .rev()
                .find(|(_, character)| !(character.is_ascii_alphanumeric() || *character == '_'))
                .map_or(0, |(position, character)| position + character.len_utf8());
            let class = &before[start..];
            class
                .starts_with(|character: char| character.is_ascii_uppercase())
                .then(|| class.to_owned())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skeleton_has_annotated_variables_and_models() {
        let source = "<?php\n/* @var $theatre string */\n/* @var array $downloads */\n/* @var $trailer Trailer */\n/* @var $this CController */\n?>\n<?php $entry = LogEntry::model()->findByAttributes([]); ?>";
        let skeleton: Value = serde_json::from_str(&fixture_skeleton(source)).unwrap();
        assert_eq!(
            skeleton,
            json!({
                "variables": { "theatre": "", "downloads": [], "trailer": {} },
                "models": { "LogEntry": [] }
            })
        );
    }

    #[test]
    fn untyped_annotation_becomes_null() {
        let skeleton: Value = serde_json::from_str(&fixture_skeleton("/* @var $name */")).unwrap();
        assert_eq!(skeleton["variables"]["name"], Value::Null);
    }

    #[test]
    fn rejects_variables_that_are_not_an_object() {
        assert!(matches!(
            parse_fixture(r#"{"variables": []}"#),
            Err(Error::InvalidFixture(_))
        ));
        assert!(parse_fixture(r#"{"variables": {"a": 1}, "note": "ignored"}"#).is_ok());
    }
}
