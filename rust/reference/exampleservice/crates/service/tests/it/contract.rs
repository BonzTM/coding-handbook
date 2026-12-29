//! The published contract, and the shapes that the platform fixes.

use std::{env, fs, path::PathBuf};

use serde_json::{Value, json};

use crate::support::App;

/// Returns a path in the crate. `env!` would keep the folder of the first build
/// when several checkouts share one target folder.
fn in_crate(path: &str) -> PathBuf {
    PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join(path)
}

/// Reads a fixture of the platform.
pub(crate) fn fixture(name: &str) -> Value {
    let folder = in_crate("tests/platform-fixtures");
    serde_json::from_slice(&fs::read(folder.join(name)).unwrap()).unwrap()
}

/// Describes a value by the names and JSON types of its members.
pub(crate) fn shape(value: &Value) -> Value {
    match value {
        Value::Null => json!("null"),
        Value::Bool(_) => json!("boolean"),
        Value::Number(_) => json!("number"),
        Value::String(_) => json!("string"),
        Value::Array(items) => items.first().map_or(json!([]), |item| json!([shape(item)])),
        Value::Object(members) => {
            let shapes = members.iter();
            shapes
                .map(|(name, value)| (name.clone(), shape(value)))
                .collect()
        }
    }
}

#[tokio::test]
async fn problems_and_pages_have_the_shape_of_the_platform() {
    let app = App::in_memory();
    let missing = app.get("/widgets/absent").await.json();
    assert_eq!(shape(&missing), shape(&fixture("problem.json")));
    assert_eq!(missing["type"], "/problems/not-found");
    assert_eq!(missing["title"], "Not found");
    let invalid = app.create("k1", "{}").await.json();
    assert_eq!(shape(&invalid), shape(&fixture("problem-validation.json")));

    app.create("k1", r#"{"name":"One"}"#).await;
    let page = app.get("/widgets").await.json();
    let members =
        |page: &Value| -> Vec<String> { page.as_object().unwrap().keys().cloned().collect() };
    assert_eq!(members(&page), members(&fixture("page.json")));
}

/// Run `make openapi` after a change of the contract, and review the result.
#[test]
fn the_openapi_document_is_current() {
    let document = in_crate("../../api/openapi.json");
    let current = exampleservice::http::openapi().unwrap() + "\n";
    if env::var_os("UPDATE_OPENAPI").is_some() {
        fs::write(&document, &current).unwrap();
    }
    let committed = fs::read_to_string(&document).unwrap_or_default();
    assert!(committed == current, "run `make openapi`");
}

/// Compares real answers with the published schemas.
#[tokio::test]
async fn answers_have_the_properties_of_the_document() {
    let document: Value = serde_json::from_str(&exampleservice::http::openapi().unwrap()).unwrap();
    let schemas = &document["components"]["schemas"];
    let app = App::in_memory();
    let created = app.create("k1", r#"{"name":"One"}"#).await.json();
    let page = app.get("/widgets").await.json();
    let invalid = app.create("k2", "{}").await.json();
    for (name, answer) in [
        ("Widget", &created),
        ("WidgetPage", &page),
        ("Problem", &invalid),
        ("FieldError", &invalid["errors"][0]),
    ] {
        let known = schemas[name]["properties"].as_object().unwrap();
        let sent = answer.as_object().unwrap();
        let difference = known.keys().filter(|key| !sent.contains_key(*key));
        assert_eq!(
            difference.collect::<Vec<_>>(),
            Vec::<&String>::new(),
            "{name}"
        );
        assert_eq!(known.len(), sent.len(), "{name}");
    }
    assert_eq!(schemas["CreateWidget"]["additionalProperties"], false);
    assert_eq!(schemas["CreateWidget"]["required"], json!(["name"]));
}
