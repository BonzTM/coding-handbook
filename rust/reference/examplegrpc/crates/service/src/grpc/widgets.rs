//! Widget methods and their mapping to wire types.

use examplegrpc_api::widget_v1::{
    self as v1, widget_service_server::WidgetService as WidgetServiceApi,
};
use examplegrpc_core::{
    CreateWidget, Cursor, PageSize, Principal, ValidationError, Widget, WidgetId, WidgetService,
    WidgetStore,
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
        let caller = caller(request.extensions())?;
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
        let caller = caller(request.extensions())?;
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
        let caller = caller(request.extensions())?;
        let body = request.get_ref();
        let after = (!body.page_token.is_empty())
            .then(|| Cursor::decode(&body.page_token))
            .transpose()
            .map_err(from_cursor)?;
        let page = self
            .widgets
            .list(caller, after.as_ref(), page_size(body.page_size))
            .await
            .map_err(|error| from_widget(&error))?;
        Ok(Response::new(v1::ListWidgetsResponse {
            widgets: page.widgets.iter().map(to_wire).collect(),
            next_page_token: page.next.as_ref().map_or_default(Cursor::encode),
        }))
    }
}

/// Fails closed if the authentication layer is ever removed.
fn caller(extensions: &Extensions) -> Result<&Principal, Status> {
    extensions
        .get()
        .ok_or_else(|| Status::unauthenticated("no caller"))
}

/// Protobuf cannot tell an unset number from zero, so zero means the default.
fn page_size(requested: i32) -> PageSize {
    let requested = match requested {
        0 => None,
        size => Some(u16::try_from(size.max(1)).unwrap_or(u16::MAX)),
    };
    PageSize::from_request(requested)
}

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
