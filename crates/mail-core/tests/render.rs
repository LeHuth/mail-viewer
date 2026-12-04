//! Renders the example template with the example workspace in `examples/workspace`,
//! which the app never uses, so choosing a templates folder in the app can't break them.
//! Needs a `php` binary; the tests are skipped without one.

use std::path::Path;
use std::process::Command;

use mail_core::{Session, Workspace};
use serde_json::{Value, json};

fn php_available() -> bool {
    let available = Command::new("php").arg("-v").output().is_ok();
    if !available {
        eprintln!("php not found; skipping");
    }
    available
}

fn example_session() -> Option<Session> {
    if !php_available() {
        return None;
    }
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/workspace");
    Some(Session::open(Workspace::open(&workspace).unwrap()).unwrap())
}

#[test]
fn renders_the_example_template_inside_the_builtin_layout() {
    let Some(session) = example_session() else { return };
    let output = session
        .handle("render", json!({ "template": "trailerAboReport.php" }))
        .unwrap();
    assert!(output["error"].is_null(), "{}", output["error"]);
    assert_eq!(output["warnings"], json!([]));
    let html = output["html"].as_str().unwrap();
    for title in ["Noite Azul Trailer 2", "Cidade de Vidro Trailer 1", "O Último Farol Teaser"] {
        assert!(html.contains(title), "missing {title}");
    }
    assert!(html.contains("SHARC_download_header.png"), "the built-in layout is missing");
}

#[test]
fn reports_fields_missing_from_the_fixture() {
    let Some(session) = example_session() else { return };
    let fixture = json!({
        "variables": {
            "theatre": "Cine",
            "trailerDownloads": [
                { "dcpfile_type": 1, "finished_day": "2026-01-01", "trailerVersion": { "trailer": { "name": "X" } } }
            ]
        }
    });
    let output = session
        .handle(
            "render",
            json!({ "template": "trailerAboReport.php", "fixture": fixture.to_string() }),
        )
        .unwrap();
    let messages: Vec<&str> = output["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|warning| warning["level"] == "stub")
        .filter_map(|warning| warning["message"].as_str())
        .collect();
    assert!(
        messages.iter().any(|message| message.contains("getTrailerName()")),
        "{messages:?}"
    );
    assert!(
        messages.iter().any(|message| message.contains("duration_m")),
        "{messages:?}"
    );
    assert_eq!(output["error"], Value::Null);
    let duration_fix = output["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|warning| warning["message"].as_str().is_some_and(|message| message.contains("duration_m")))
        .map(|warning| warning["fix"].clone());
    assert_eq!(
        duration_fix,
        Some(json!({
            "target": "fixture",
            "path": ["variables", "trailerDownloads", 0, "trailerVersion", "trailer", "duration_m"],
            "value": "duration_m"
        }))
    );
}

/// Renders `source` as the only template of a fresh workspace in the temp folder.
fn render_source(name: &str, source: &str) -> Value {
    let dir = std::env::temp_dir().join(format!("mail-viewer-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("template.php"), source).unwrap();
    let session = Session::open(Workspace::open(&dir.join("workspace")).unwrap()).unwrap();
    session
        .handle("setTemplatesDir", json!({ "path": dir }))
        .unwrap();
    let output = session
        .handle("render", json!({ "template": "template.php" }))
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    output
}

#[test]
fn offers_to_add_an_undefined_constant_to_the_settings() {
    if !php_available() {
        return;
    }
    let output = render_source("constant-test", "<?php echo MISSING_CONSTANT;");
    assert_eq!(
        output["error"]["fix"],
        json!({ "target": "settings", "path": ["constants", "MISSING_CONSTANT"], "value": "MISSING_CONSTANT" })
    );
}

#[test]
fn yii_import_and_unknown_yii_methods_do_not_stop_rendering() {
    if !php_available() {
        return;
    }
    let output = render_source(
        "yii-test",
        "<?php Yii::import('application.models.Newsletter'); Yii::log('x'); Yii::getPathOfAlias('webroot'); ?>rendered",
    );
    assert!(output["error"].is_null(), "{}", output["error"]);
    assert!(output["html"].as_str().unwrap().contains("rendered"));
    let messages: Vec<&str> = output["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|warning| warning["message"].as_str())
        .collect();
    assert_eq!(messages, ["Yii::getPathOfAlias() is not stubbed; it returned null"]);
}

#[test]
fn renders_a_view_file_found_through_a_path_alias() {
    if !php_available() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("mail-viewer-alias-test-{}", std::process::id()));
    let mail_dir = dir.join("protected/views/mail");
    std::fs::create_dir_all(&mail_dir).unwrap();
    std::fs::create_dir_all(dir.join("protected/views/parts")).unwrap();
    std::fs::write(
        mail_dir.join("template.php"),
        "<?php $controller = new CController('mail'); echo $controller->renderInternal(Yii::getPathOfAlias('application.views.parts.footer') . '.php', ['name' => 'Cine'], true);",
    )
    .unwrap();
    std::fs::write(dir.join("protected/views/parts/footer.php"), "<p>Footer for <?php echo $name; ?></p>").unwrap();
    let session = Session::open(Workspace::open(&dir.join("workspace")).unwrap()).unwrap();
    session
        .handle("setTemplatesDir", json!({ "path": mail_dir }))
        .unwrap();
    let output = session
        .handle("render", json!({ "template": "template.php" }))
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(output["error"].is_null(), "{}", output["error"]);
    assert_eq!(output["warnings"], json!([]));
    assert!(output["html"].as_str().unwrap().contains("<p>Footer for Cine</p>"));
}

#[test]
fn looks_up_a_missing_view_file_in_the_next_alias_folder() {
    if !php_available() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("mail-viewer-overwrite-test-{}", std::process::id()));
    let overwrite_mail = dir.join("overwrite/protected/views/mail");
    let base_parts = dir.join("base/protected/views/parts");
    std::fs::create_dir_all(&overwrite_mail).unwrap();
    std::fs::create_dir_all(&base_parts).unwrap();
    std::fs::write(
        overwrite_mail.join("template.php"),
        "<?php $controller = new CController('mail'); echo $controller->renderInternal(Yii::getPathOfAlias('application.views.parts.footer') . '.php', [], true);",
    )
    .unwrap();
    std::fs::write(base_parts.join("footer.php"), "<p>Base footer</p>").unwrap();
    let session = Session::open(Workspace::open(&dir.join("workspace")).unwrap()).unwrap();
    session
        .handle("setTemplatesDir", json!({ "path": overwrite_mail }))
        .unwrap();
    let folders = json!([dir.join("overwrite/protected"), dir.join("base/protected")]);
    session
        .handle("setSetting", json!({ "path": ["aliases", "application"], "value": folders }))
        .unwrap();
    let output = session
        .handle("render", json!({ "template": "template.php" }))
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(output["warnings"], json!([]));
    assert!(output["html"].as_str().unwrap().contains("<p>Base footer</p>"));
}

#[test]
fn language_placeholder_picks_the_template_of_the_language() {
    if !php_available() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("mail-viewer-language-test-{}", std::process::id()));
    for language in ["en", "pt"] {
        let mail_dir = dir.join(format!("messages/{language}/mail"));
        std::fs::create_dir_all(&mail_dir).unwrap();
        std::fs::write(mail_dir.join("template.php"), format!("{language} template")).unwrap();
    }
    let session = Session::open(Workspace::open(&dir.join("workspace")).unwrap()).unwrap();
    let templates_dir = format!("{}/messages/{{language}}/mail", dir.display());
    for (key, value) in [("templatesDir", json!(templates_dir)), ("language", json!("pt")), ("layout", json!("none"))] {
        session
            .handle("setSetting", json!({ "path": [key], "value": value }))
            .unwrap();
    }
    let render = |language: Value| {
        session
            .handle("render", json!({ "template": "template.php", "language": language }))
            .unwrap()["html"]
            .clone()
    };
    let default_html = render(Value::Null);
    let english_html = render(json!("en"));
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(default_html, json!("pt template"));
    assert_eq!(english_html, json!("en template"));
}

#[test]
fn static_calls_return_their_value_from_the_settings() {
    if !php_available() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("mail-viewer-static-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("template.php"), "<?php echo Trailer::fsk2String(12);").unwrap();
    let session = Session::open(Workspace::open(&dir.join("workspace")).unwrap()).unwrap();
    session.handle("setTemplatesDir", json!({ "path": dir })).unwrap();
    session.handle("setSetting", json!({ "path": ["layout"], "value": "none" })).unwrap();
    let render = || session.handle("render", json!({ "template": "template.php" })).unwrap();

    let unstubbed = render();
    session
        .handle("setSetting", json!({ "path": ["staticMethods", "Trailer", "fsk2String"], "value": "12 anos" }))
        .unwrap();
    let stubbed = render();
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(
        unstubbed["warnings"][0]["fix"],
        json!({ "target": "settings", "path": ["staticMethods", "Trailer", "fsk2String"], "value": "fsk2String" })
    );
    assert_eq!(stubbed["warnings"], json!([]));
    assert_eq!(stubbed["html"], json!("12 anos"));
}
