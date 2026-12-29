//! The event contract as JSON.

use exampleworker_core::{EventId, InvalidEvent, WidgetChange, WidgetEvent, WidgetKey};
use serde::Deserialize;

/// Unknown fields are ignored, so producers can add fields first.
#[derive(Debug, Deserialize)]
struct Envelope {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    tenant_id: String,
    widget_id: String,
    #[serde(default)]
    name: String,
}

/// Decodes and validates one event.
pub(super) fn decode(body: &str) -> Result<WidgetEvent, InvalidEvent> {
    let envelope: Envelope =
        serde_json::from_str(body).map_err(|error| InvalidEvent::new(error.to_string()))?;
    let change = match envelope.kind.as_str() {
        "widget.created" => WidgetChange::created(&envelope.name)?,
        "widget.deleted" => WidgetChange::Deleted,
        other => return Err(InvalidEvent::new(format!("unknown type {other:?}"))),
    };
    Ok(WidgetEvent {
        id: EventId::parse(&envelope.id)?,
        key: WidgetKey::parse(&envelope.tenant_id, &envelope.widget_id)?,
        change,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CREATED: &str = r#"{"id":"e1","type":"widget.created","tenant_id":"t1","widget_id":"w1","name":"One","later_field":1}"#;

    #[test]
    fn decodes_the_documented_shape_and_ignores_new_fields() {
        let event = decode(CREATED).unwrap();
        assert_eq!(event.id.as_str(), "e1");
        assert_eq!(event.key, WidgetKey::parse("t1", "w1").unwrap());
        assert_eq!(event.change, WidgetChange::created("One").unwrap());
    }

    #[test]
    fn rejects_events_that_can_never_succeed() {
        for body in [
            "not json",
            r#"{"id":"e1"}"#,
            &CREATED.replace("widget.created", "widget.renamed"),
            &CREATED.replace("\"One\"", "\"\""),
            &CREATED.replace("\"t1\"", "\"\""),
        ] {
            assert!(decode(body).is_err(), "{body}");
        }
    }
}
