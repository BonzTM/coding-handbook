//! Widget methods and their mapping to wire types.

use examplegrpc_api::widget_v1::{
    self as v1, widget_service_server::WidgetService as WidgetServiceApi,
};
use examplegrpc_core::{
    CreateWidget, Cursor, PageSize, Principal, Role, ValidationError, Widget, WidgetId,
    WidgetService, WidgetStore,
};
use jiff::Timestamp;
use tonic::{Extensions, Request, Response, Status};

use super::{
    audit::Changed,
    error::{from_cursor, from_validation, from_widget},
};

#[derive(Debug)]
pub(super) struct WidgetGrpc<S> {
    widgets: WidgetService<S>,
}

impl<S> WidgetGrpc<S> {
    pub(super) fn new(widgets: WidgetService<S>) -> Self {
        Self { widgets }
    }
}

#[tonic::async_trait]
impl<S: WidgetStore> WidgetServiceApi for WidgetGrpc<S> {
    async fn create_widget(
        &self,
        request: Request<v1::CreateWidgetRequest>,
    ) -> Result<Response<v1::CreateWidgetResponse>, Status> {
        let caller = permitted(request.extensions(), Role::Writer)?;
        let body = request.get_ref();
        let command =
            CreateWidget::parse(&body.id, &body.name).map_err(|error| from_validation(&error))?;
        let widget = self
            .widgets
            .create(caller, command)
            .await
            .map_err(|error| from_widget(&error))?;
        let mut response = Response::new(v1::CreateWidgetResponse {
            widget: Some(to_wire(&widget)),
        });
        let changed = Changed(widget.id.as_str().to_owned());
        response.extensions_mut().insert(changed);
        Ok(response)
    }

    async fn get_widget(
        &self,
        request: Request<v1::GetWidgetRequest>,
    ) -> Result<Response<v1::GetWidgetResponse>, Status> {
        let caller = permitted(request.extensions(), Role::Reader)?;
        let id = WidgetId::parse(&request.get_ref().id)
            .map_err(|violation| from_validation(&ValidationError::from(violation)))?;
        let widget = self
            .widgets
            .get(caller, &id)
            .await
            .map_err(|error| from_widget(&error))?;
        Ok(Response::new(v1::GetWidgetResponse {
            widget: Some(to_wire(&widget)),
        }))
    }

    async fn list_widgets(
        &self,
        request: Request<v1::ListWidgetsRequest>,
    ) -> Result<Response<v1::ListWidgetsResponse>, Status> {
        let caller = permitted(request.extensions(), Role::Reader)?;
        let body = request.get_ref();
        let after = (!body.page_token.is_empty())
            .then(|| Cursor::decode(&body.page_token))
            .transpose()
            .map_err(from_cursor)?;
        let size = PageSize::parse(body.page_size)
            .map_err(|violation| from_validation(&ValidationError::from(violation)))?;
        let page = self
            .widgets
            .list(caller, after.as_ref(), size)
            .await
            .map_err(|error| from_widget(&error))?;
        Ok(Response::new(v1::ListWidgetsResponse {
            widgets: page.widgets.iter().map(to_wire).collect(),
            next_page_token: page.next.as_ref().map_or_default(Cursor::encode),
        }))
    }
}

/// Returns the caller if it has the role. Each method starts with this, so a
/// caller without the role does not learn whether its request is valid. The use
/// case checks the role again.
///
/// Fails closed if the authentication layer is ever removed.
fn permitted(extensions: &Extensions, role: Role) -> Result<&Principal, Status> {
    let caller = extensions.get::<Principal>();
    let caller = caller.ok_or_else(|| Status::unauthenticated("no caller"))?;
    caller.require(role).map_err(|error| from_widget(&error))?;
    Ok(caller)
}

/// Protobuf cannot tell an unset number from zero, so zero means the default.
fn to_wire(widget: &Widget) -> v1::Widget {
    v1::Widget {
        id: widget.id.as_str().to_owned(),
        name: widget.name.as_str().to_owned(),
        created_at: Some(timestamp(widget.created_at)),
    }
}

fn timestamp(instant: Timestamp) -> prost_types::Timestamp {
    prost_types::Timestamp {
        seconds: instant.as_second(),
        nanos: instant.subsec_nanosecond(),
    }
}
