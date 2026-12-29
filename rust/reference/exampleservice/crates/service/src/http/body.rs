//! JSON bodies that report every failure in the shape of the service.

use std::{collections::BTreeMap, error::Error};

use axum::{
    Json,
    extract::{FromRequest, rejection::JsonRejection},
    http::StatusCode,
};
use exampleservice_core::{FieldViolation, ValidationError, ViolationCode};
use serde::{Deserialize, de::IgnoredAny};
use serde_path_to_error::Segment;

use super::error::ApiError;

/// A response names at most this many unknown properties.
const MAX_REPORTED: usize = 10;

/// `axum::Json` with the failures of this service.
#[derive(Debug, FromRequest)]
#[from_request(via(Json), rejection(ApiError))]
pub(crate) struct ApiJson<T>(pub(crate) T);

impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        match rejection {
            JsonRejection::JsonDataError(error) => {
                let message = "has the wrong type";
                let code = ViolationCode::InvalidType;
                ValidationError::from(FieldViolation::new(path(&error), code, message)).into()
            }
            JsonRejection::JsonSyntaxError(_) => Self::from_status(StatusCode::BAD_REQUEST),
            other => Self::from_status(other.status()),
        }
    }
}

/// Returns the path of the value that did not fit, such as `items.0.quantity`.
/// The text of the error is not used, because it quotes the value.
fn path(error: &(dyn Error + 'static)) -> String {
    let mut cause = Some(error);
    while let Some(current) = cause {
        if let Some(found) = current.downcast_ref::<serde_path_to_error::Error<serde_json::Error>>()
        {
            let segments = found.path().iter().map(|segment| match segment {
                Segment::Seq { index } => index.to_string(),
                Segment::Map { key } => key.clone(),
                Segment::Enum { variant } => variant.clone(),
                Segment::Unknown => "?".to_owned(),
            });
            return segments.collect::<Vec<_>>().join(".");
        }
        cause = current.source();
    }
    String::new()
}

/// Properties that an operation does not know. Flatten it into the body type, so
/// that they are reported together with the other invalid fields.
#[derive(Debug, Default, Deserialize)]
#[serde(transparent)]
#[expect(
    clippy::zero_sized_map_values,
    reason = "a set cannot read a JSON object"
)]
pub(crate) struct Unknown(BTreeMap<String, IgnoredAny>);

impl Unknown {
    pub(crate) fn violations(self) -> impl Iterator<Item = FieldViolation> {
        self.0.into_keys().take(MAX_REPORTED).map(|name| {
            let message = "is not a property of this request";
            FieldViolation::new(name, ViolationCode::UnknownField, message)
        })
    }
}
