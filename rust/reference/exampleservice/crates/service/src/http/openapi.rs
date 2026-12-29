//! The published contract, derived from the wire types.

use utoipa::{
    Modify, OpenApi,
    openapi::{
        RefOr, Schema,
        schema::AdditionalProperties,
        security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
    },
};

use super::widgets;

#[derive(OpenApi)]
#[openapi(
    info(title = "exampleservice", version = "1.0.0", description = "Widgets of a tenant."),
    paths(widgets::list, widgets::create, widgets::get_one),
    modifiers(&Shared),
    security(("bearer" = []))
)]
struct Document;

/// Rules that the derive macros cannot express.
struct Shared;

impl Modify for Shared {
    fn modify(&self, document: &mut utoipa::openapi::OpenApi) {
        let Some(components) = document.components.as_mut() else {
            return;
        };
        let bearer = HttpBuilder::new().scheme(HttpAuthScheme::Bearer);
        let bearer = bearer.bearer_format("JWT").build();
        components.add_security_scheme("bearer", SecurityScheme::Http(bearer));
        // A request with an unknown property is rejected.
        if let Some(RefOr::T(Schema::Object(body))) = components.schemas.get_mut("CreateWidget") {
            body.additional_properties = Some(Box::new(AdditionalProperties::FreeForm(false)));
        }
    }
}

/// Returns the `OpenAPI` document as JSON.
///
/// # Errors
///
/// Fails when the document cannot be encoded.
pub fn openapi() -> serde_json::Result<String> {
    Document::openapi().to_pretty_json()
}
