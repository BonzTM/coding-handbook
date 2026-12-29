//! Events as `CloudEvents` 1.0 in structured JSON mode.

use exampleworker_core::{
    Announcement, EventKey, InvalidEvent, Version, WidgetChange, WidgetEvent, WidgetKey, WidgetName,
};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::error::Category;
use uuid::Uuid;

use super::{broker::Message, relay::OutboxMessage};

const SOURCE: &str = "/catalog";
const CREATED: &str = "widgets.widget.created.v1";
const DELETED: &str = "widgets.widget.deleted.v1";
const ADDED: &str = "catalog.entry.added.v1";
const REMOVED: &str = "catalog.entry.removed.v1";

/// Event types that this service consumes.
pub const CONSUMED: [&str; 2] = [CREATED, DELETED];

/// Unknown attributes are ignored, so a producer can add one first.
#[derive(Debug, Serialize, Deserialize)]
struct Envelope<D> {
    specversion: String,
    id: String,
    source: String,
    #[serde(rename = "type")]
    kind: String,
    subject: String,
    time: Timestamp,
    datacontenttype: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    traceparent: Option<String>,
    tenantid: String,
    data: D,
}

/// Payload of both consumed types. A deletion has no name.
#[derive(Debug, Deserialize)]
struct WidgetData {
    version: i64,
    #[serde(default)]
    name: Option<String>,
}

/// Payload of both published types. A removal has no name.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct EntryData<'a> {
    widget_id: &'a str,
    version: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
}

/// Decodes and validates one event. The second value is the caller's
/// `traceparent`, if there is one.
///
/// # Errors
///
/// Returns [`InvalidEvent`] with a reason that contains no value.
pub fn decode(body: &[u8]) -> Result<(WidgetEvent, Option<String>), InvalidEvent> {
    let envelope: Envelope<WidgetData> =
        serde_json::from_slice(body).map_err(|error| describe(&error))?;
    if envelope.specversion != "1.0" {
        return Err(InvalidEvent::new("specversion is not 1.0"));
    }
    let change = match (envelope.kind.as_str(), envelope.data.name) {
        (CREATED, name) => {
            WidgetChange::Created(WidgetName::parse(name.as_deref().unwrap_or_default())?)
        }
        (DELETED, _) => WidgetChange::Deleted,
        _ => return Err(InvalidEvent::new("type is not one that this service reads")),
    };
    let event = WidgetEvent {
        key: EventKey::parse(&envelope.source, &envelope.id)?,
        widget: WidgetKey::parse(&envelope.tenantid, &envelope.subject)?,
        version: Version::parse(envelope.data.version)?,
        change,
    };
    Ok((event, envelope.traceparent))
}

/// `serde_json` quotes the wrong value in its message, and that value can be
/// personal data.
fn describe(error: &serde_json::Error) -> InvalidEvent {
    let problem = match error.classify() {
        Category::Data => "an attribute is missing or has the wrong type",
        Category::Syntax | Category::Eof | Category::Io => "the body is not JSON",
    };
    InvalidEvent::new(format!("{problem}, near column {}", error.column()))
}

/// Encodes what the catalog announces about a widget.
///
/// # Errors
///
/// Fails when the payload cannot be written as JSON.
pub fn encode(
    announcement: &Announcement,
    event: &WidgetEvent,
    traceparent: Option<String>,
    now: Timestamp,
) -> serde_json::Result<OutboxMessage> {
    let (kind, name) = match announcement {
        Announcement::Added(name) => (ADDED, Some(name.as_str())),
        Announcement::Removed => (REMOVED, None),
    };
    let id = Uuid::now_v7().to_string();
    let body = serde_json::to_vec(&Envelope {
        specversion: "1.0".to_owned(),
        id: id.clone(),
        source: SOURCE.to_owned(),
        kind: kind.to_owned(),
        subject: event.widget.widget().to_owned(),
        time: now,
        datacontenttype: "application/json".to_owned(),
        traceparent,
        tenantid: event.widget.tenant().to_owned(),
        data: EntryData {
            widget_id: event.widget.widget(),
            version: event.version.get(),
            name,
        },
    })?;
    let topic = kind.to_owned();
    Ok(OutboxMessage {
        id,
        subject: event.widget.widget().to_owned(),
        message: Message { topic, body },
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn created() -> Value {
        json!({
            "specversion": "1.0",
            "id": "e1",
            "source": "/widgets",
            "type": CREATED,
            "subject": "w1",
            "time": "2026-12-29T18:00:00Z",
            "datacontenttype": "application/json",
            "traceparent": "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
            "tenantid": "t1",
            "data": { "version": 1, "name": "One" },
            "later": true,
        })
    }

    fn reason(event: &Value) -> String {
        decode(event.to_string().as_bytes())
            .unwrap_err()
            .to_string()
    }

    #[test]
    fn decodes_the_contract_and_ignores_new_attributes() {
        let (event, trace) = decode(created().to_string().as_bytes()).unwrap();
        assert_eq!(event.key, EventKey::parse("/widgets", "e1").unwrap());
        assert_eq!(event.widget, WidgetKey::parse("t1", "w1").unwrap());
        assert_eq!(event.version.get(), 1);
        assert!(trace.unwrap().starts_with("00-4bf9"));
    }

    fn fixture(name: &str) -> Value {
        let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let file = format!("{folder}/tests/platform-fixtures/{name}");
        serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
    }

    /// The members of an envelope and their JSON types. `data` belongs to the
    /// service.
    fn envelope_shape(event: &Value) -> Vec<(String, std::mem::Discriminant<Value>)> {
        let members = event.as_object().unwrap().iter();
        members
            .filter(|(name, _)| *name != "data")
            .map(|(name, value)| (name.clone(), std::mem::discriminant(value)))
            .collect()
    }

    #[test]
    fn published_events_have_the_envelope_of_the_platform() {
        let (event, _) = decode(created().to_string().as_bytes()).unwrap();
        let trace = Some("00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01".to_owned());
        let sent = encode(&Announcement::Removed, &event, trace, Timestamp::UNIX_EPOCH).unwrap();
        let sent: Value = serde_json::from_slice(&sent.message.body).unwrap();
        assert_eq!(
            envelope_shape(&sent),
            envelope_shape(&fixture("event.json"))
        );
    }

    /// Another service can add an attribute at any time.
    #[test]
    fn the_envelope_of_the_platform_is_read_with_an_unknown_attribute() {
        let mut event = fixture("event.json");
        event["type"] = json!(CREATED);
        event["data"] = json!({ "version": 1, "name": "One", "extra": 1 });
        event["extra"] = json!("new");
        let (read, trace) = decode(event.to_string().as_bytes()).unwrap();
        assert_eq!(read.key.id(), event["id"]);
        assert_eq!(read.widget.tenant(), event["tenantid"]);
        assert_eq!(trace.as_deref(), event["traceparent"].as_str());
    }

    /// The schema files are the published contract.
    #[test]
    fn announcements_have_the_members_of_their_schemas() {
        let (event, _) = decode(created().to_string().as_bytes()).unwrap();
        let name = WidgetName::parse("One").unwrap();
        for announcement in [Announcement::Added(name), Announcement::Removed] {
            let sent = encode(&announcement, &event, None, Timestamp::UNIX_EPOCH).unwrap();
            // `env!` would keep the folder of the first build when several checkouts
            // share one target folder.
            let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap();
            let file = format!(
                "{folder}/../../api/events/{}.schema.json",
                sent.message.topic
            );
            let schema: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
            let body: Value = serde_json::from_slice(&sent.message.body).unwrap();
            let members = |value: &Value| -> Vec<String> {
                value.as_object().unwrap().keys().cloned().collect()
            };
            assert_eq!(members(&body["data"]), members(&schema["properties"]));
            assert_eq!(
                schema["required"].as_array().unwrap().len(),
                members(&body["data"]).len()
            );
        }
    }

    #[test]
    fn an_invalid_event_names_the_rule_and_never_the_value() {
        for (pointer, value, expected) in [
            ("/specversion", json!("0.3"), "specversion"),
            ("/type", json!("widgets.widget.renamed.v1"), "type is not"),
            ("/tenantid", json!(""), "tenantid must have"),
            ("/data/version", json!(0), "version is below 1"),
            ("/data/version", json!("secret-7"), "wrong type"),
            ("/data/name", json!("secret-7\n"), "not plain text"),
        ] {
            let mut event = created();
            *event.pointer_mut(pointer).unwrap() = value;
            let reason = reason(&event);
            assert!(reason.contains(expected), "{reason}");
            assert!(!reason.contains("secret-7"), "{reason}");
        }
        assert!(decode(b"\xff").unwrap_err().to_string().contains("JSON"));
    }
}
