//! Widget routes and their wire types.

use axum::{
    Extension, Json,
    extract::{FromRequest, FromRequestParts, Path, Query, State, rejection::JsonRejection},
    http::{HeaderName, HeaderValue, StatusCode, header::LOCATION, request::Parts},
    response::{IntoResponse, Response},
};
use exampleservice_core::{
    CreateOutcome, CreateWidget, Cursor, IdempotencyKey, PageSize, Principal, ValidationError,
    Widget, WidgetId, WidgetStore,
};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::{AppState, error::ApiError};

const REPLAYED: HeaderName = HeaderName::from_static("idempotency-replayed");

/// Body of a create request. Unknown fields are ignored so clients can send
/// fields that a later version adds.
#[derive(Debug, Deserialize)]
pub(crate) struct CreateWidgetRequest {
    // A missing field becomes empty, so the domain reports it with the others.
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ListWidgetsQuery {
    page_size: Option<u16>,
    cursor: Option<String>,
}

/// A widget as clients see it. The tenant is implied by the token.
#[derive(Debug, Serialize)]
pub(crate) struct WidgetResponse {
    id: String,
    name: String,
    created_at: Timestamp,
}

#[derive(Debug, Serialize)]
pub(crate) struct WidgetListResponse {
    items: Vec<WidgetResponse>,
    /// Absent on the last page.
    #[serde(skip_serializing_if = "Option::is_none")]
    next_cursor: Option<String>,
}

impl From<Widget> for WidgetResponse {
    fn from(widget: Widget) -> Self {
        Self {
            id: widget.id.as_str().to_owned(),
            name: widget.name.as_str().to_owned(),
            created_at: widget.created_at,
        }
    }
}

/// `axum::Json` with failures reported in the service's error envelope.
#[derive(Debug, FromRequest)]
#[from_request(via(Json), rejection(ApiError))]
pub(crate) struct ApiJson<T>(T);

impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        match rejection {
            JsonRejection::JsonDataError(_) | JsonRejection::JsonSyntaxError(_) => {
                Self::invalid_argument("the body is not valid JSON for this route")
            }
            other => Self::from_status(other.status()),
        }
    }
}

/// The required `Idempotency-Key` header.
#[derive(Debug)]
pub(crate) struct RequiredKey(IdempotencyKey);

impl<S: Sync> FromRequestParts<S> for RequiredKey {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, ApiError> {
        let raw = parts
            .headers
            .get("idempotency-key")
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default();
        let key = IdempotencyKey::parse(raw).map_err(ValidationError::from)?;
        Ok(Self(key))
    }
}

pub(crate) async fn create<S: WidgetStore>(
    State(state): State<AppState<S>>,
    Extension(caller): Extension<Principal>,
    RequiredKey(key): RequiredKey,
    ApiJson(body): ApiJson<CreateWidgetRequest>,
) -> Result<Response, ApiError> {
    let command = CreateWidget::parse(&body.id, &body.name)?;
    let outcome = state.widgets.create(&caller, command, key).await?;
    let (widget, replayed) = match outcome {
        CreateOutcome::Created(widget) => (widget, false),
        CreateOutcome::Replayed(widget) => (widget, true),
    };
    let location = format!("/widgets/{}", widget.id.as_str());
    let body = Json(WidgetResponse::from(widget));
    let mut response = (StatusCode::CREATED, [(LOCATION, location)], body).into_response();
    if replayed {
        response
            .headers_mut()
            .insert(REPLAYED, HeaderValue::from_static("true"));
    }
    Ok(response)
}

pub(crate) async fn get_one<S: WidgetStore>(
    State(state): State<AppState<S>>,
    Extension(caller): Extension<Principal>,
    Path(id): Path<String>,
) -> Result<Json<WidgetResponse>, ApiError> {
    let id = WidgetId::parse(&id).map_err(ValidationError::from)?;
    let widget = state.widgets.get(&caller, &id).await?;
    Ok(Json(widget.into()))
}

pub(crate) async fn list<S: WidgetStore>(
    State(state): State<AppState<S>>,
    Extension(caller): Extension<Principal>,
    query: Result<Query<ListWidgetsQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<WidgetListResponse>, ApiError> {
    let Ok(Query(query)) = query else {
        return Err(ApiError::invalid_argument("page_size must be a number"));
    };
    let after = query.cursor.as_deref().map(Cursor::decode).transpose()?;
    let size = PageSize::from_request(query.page_size);
    let page = state.widgets.list(&caller, after.as_ref(), size).await?;
    Ok(Json(WidgetListResponse {
        items: page.widgets.into_iter().map(Into::into).collect(),
        next_cursor: page.next.as_ref().map(Cursor::encode),
    }))
}
