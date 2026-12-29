//! Widget routes and their wire types.

use axum::{
    Extension, Json,
    extract::{FromRequestParts, Path, Query, State, rejection::QueryRejection},
    http::{
        HeaderName, HeaderValue, StatusCode,
        header::{CONTENT_TYPE, LOCATION},
        request::Parts,
    },
    response::{IntoResponse, Response},
};
use exampleservice_core::{
    CreateOutcome, CreateWidget, Cursor, IdempotencyKey, PageSize, Principal, Reply,
    ValidationError, Widget, WidgetError, WidgetId, WidgetName, WidgetStore,
};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::{
    AppState,
    body::{ApiJson, Unknown},
    error::{ApiError, Problem},
};

const REPLAYED: HeaderName = HeaderName::from_static("idempotency-replayed");

/// Body of a create request.
#[derive(Debug, Deserialize, ToSchema)]
#[schema(as = CreateWidget)]
pub(crate) struct CreateWidgetRequest {
    /// Unique within the tenant.
    #[schema(required, nullable = false, min_length = 1, max_length = 128)]
    name: Option<String>,
    #[serde(flatten)]
    #[schema(ignore)]
    unknown: Unknown,
}

impl TryFrom<CreateWidgetRequest> for CreateWidget {
    type Error = ValidationError;

    /// Reports all invalid fields together.
    fn try_from(body: CreateWidgetRequest) -> Result<Self, ValidationError> {
        // A missing name becomes empty, and the domain reports both as required.
        let name = WidgetName::parse(&body.name.unwrap_or_default());
        let mut violations: Vec<_> = body.unknown.violations().collect();
        match name {
            Ok(name) if violations.is_empty() => Ok(Self::new(name)),
            rejected => {
                violations.splice(0..0, rejected.err());
                Err(ValidationError::from_violations(violations))
            }
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListWidgetsQuery {
    // As text, so that a value of the wrong type is reported like other fields.
    page_size: Option<String>,
    cursor: Option<String>,
}

/// A widget as clients see it. The tenant is implied by the token.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = Widget)]
pub(crate) struct WidgetResponse {
    #[schema(format = "uuid")]
    id: String,
    name: String,
    #[schema(value_type = String, format = "date-time")]
    created_at: Timestamp,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = WidgetPage)]
pub(crate) struct WidgetListResponse {
    items: Vec<WidgetResponse>,
    /// `null` on the last page.
    #[schema(required)]
    next_cursor: Option<String>,
}

impl From<&Widget> for WidgetResponse {
    fn from(widget: &Widget) -> Self {
        Self {
            id: widget.id.as_uuid().to_string(),
            name: widget.name.as_str().to_owned(),
            created_at: widget.created_at,
        }
    }
}

/// The required `Idempotency-Key` header.
#[derive(Debug)]
pub(crate) struct RequiredKey(IdempotencyKey);

impl<S: Sync> FromRequestParts<S> for RequiredKey {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, ApiError> {
        let header = parts.headers.get("idempotency-key");
        let raw = header.and_then(|value| value.to_str().ok());
        Ok(Self(IdempotencyKey::parse(raw.unwrap_or_default())?))
    }
}

/// Create a widget. Requires the role `widgets.writer`.
#[utoipa::path(
    post,
    path = "/widgets",
    operation_id = "createWidget",
    params(("Idempotency-Key" = String, Header, pattern = "^[A-Za-z0-9._:-]{1,128}$",
        description = "A retry with the same key and body returns the first response for 24 hours.")),
    request_body = CreateWidgetRequest,
    responses(
        (status = 201, description = "Created now, or by an earlier request with the same key.",
            body = WidgetResponse),
        (status = "default", description = "Any failure.", body = Problem,
            content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create<S: WidgetStore>(
    State(state): State<AppState<S>>,
    Extension(caller): Extension<Principal>,
    RequiredKey(key): RequiredKey,
    ApiJson(body): ApiJson<CreateWidgetRequest>,
) -> Result<Response, ApiError> {
    let command = CreateWidget::try_from(body)?;
    let created = state.widgets.create(&caller, command, key, |widget| {
        Ok(Reply {
            status: StatusCode::CREATED.as_u16(),
            location: format!("/widgets/{}", widget.id.as_uuid()),
            body: serde_json::to_vec(&WidgetResponse::from(widget))?,
        })
    });
    match created.await? {
        CreateOutcome::Created(reply) => respond(reply),
        CreateOutcome::Replayed(reply) => {
            let mut response = respond(reply)?;
            let replayed = HeaderValue::from_static("true");
            response.headers_mut().insert(REPLAYED, replayed);
            Ok(response)
        }
    }
}

/// Sends the stored reply, so that a retry gets the same bytes.
fn respond(reply: Reply) -> Result<Response, ApiError> {
    let status = StatusCode::from_u16(reply.status);
    let status = status.map_err(|error| WidgetError::Encoding(error.into()))?;
    let headers = [
        (LOCATION, reply.location),
        (CONTENT_TYPE, "application/json".to_owned()),
    ];
    Ok((status, headers, reply.body).into_response())
}

/// Get one widget. Requires the role `widgets.reader`.
#[utoipa::path(
    get,
    path = "/widgets/{id}",
    operation_id = "getWidget",
    params(("id" = String, Path)),
    responses(
        (status = 200, description = "The widget.", body = WidgetResponse),
        (status = "default", description = "Any failure.", body = Problem,
            content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get_one<S: WidgetStore>(
    State(state): State<AppState<S>>,
    Extension(caller): Extension<Principal>,
    Path(id): Path<String>,
) -> Result<Json<WidgetResponse>, ApiError> {
    // No widget has a malformed id.
    let id = WidgetId::parse(&id).ok_or(WidgetError::NotFound)?;
    let widget = state.widgets.get(&caller, id).await?;
    Ok(Json(WidgetResponse::from(&widget)))
}

/// List the widgets of the tenant. Requires the role `widgets.reader`.
#[utoipa::path(
    get,
    path = "/widgets",
    operation_id = "listWidgets",
    params(
        ("pageSize" = Option<u32>, Query, minimum = 1, description = "Default 20. The server clamps a value above 100."),
        ("cursor" = Option<String>, Query, description = "The nextCursor of the previous page."),
    ),
    responses(
        (status = 200, description = "One page, ordered by creation time.", body = WidgetListResponse),
        (status = "default", description = "Any failure.", body = Problem,
            content_type = "application/problem+json"),
    )
)]
pub(crate) async fn list<S: WidgetStore>(
    State(state): State<AppState<S>>,
    Extension(caller): Extension<Principal>,
    query: Result<Query<ListWidgetsQuery>, QueryRejection>,
) -> Result<Json<WidgetListResponse>, ApiError> {
    let Ok(Query(query)) = query else {
        return Err(ApiError::from_status(StatusCode::BAD_REQUEST));
    };
    let size = PageSize::parse(query.page_size.as_deref());
    let after = query.cursor.as_deref().map(Cursor::decode).transpose();
    let (size, after) = match (size, after) {
        (Ok(size), Ok(after)) => (size, after),
        (size, after) => {
            let violations = size.err().into_iter().chain(after.err()).collect();
            return Err(ValidationError::from_violations(violations).into());
        }
    };
    let page = state.widgets.list(&caller, after.as_ref(), size).await?;
    Ok(Json(WidgetListResponse {
        items: page.widgets.iter().map(WidgetResponse::from).collect(),
        next_cursor: page.next.as_ref().map(Cursor::encode),
    }))
}
