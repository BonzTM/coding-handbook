//! What the published contract says about a method.

use std::collections::HashMap;

use anyhow::Context;
use examplegrpc_api::DESCRIPTORS;
use prost::Message;
use prost_types::{FileDescriptorSet, MethodDescriptorProto, method_options::IdempotencyLevel};

/// Method that a client has called.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Method {
    /// `package.Service/Method`, or `unknown` for a method that does not exist.
    pub(super) name: String,
    /// Whether the contract says that the method changes nothing.
    pub(super) reads: bool,
}

/// Methods by the path of their requests.
///
/// Clients can call any path. A label per path would let one client create
/// time series without limit.
#[derive(Debug)]
pub(super) struct Contract(HashMap<String, Method>);

impl Contract {
    /// Reads the descriptors that the build has embedded.
    pub(super) fn load() -> anyhow::Result<Self> {
        let files = FileDescriptorSet::decode(DESCRIPTORS).context("decode the descriptors")?;
        let mut methods = HashMap::new();
        for file in &files.file {
            for service in &file.service {
                let service_name = format!("{}.{}", file.package(), service.name());
                for method in &service.method {
                    let name = format!("{service_name}/{}", method.name());
                    let reads = is_read(method);
                    methods.insert(format!("/{name}"), Method { name, reads });
                }
            }
        }
        Ok(Self(methods))
    }

    pub(super) fn find(&self, path: &str) -> Method {
        let known = self.0.get(path).cloned();
        known.unwrap_or_else(|| Method {
            name: "unknown".to_owned(),
            reads: true,
        })
    }
}

fn is_read(method: &MethodDescriptorProto) -> bool {
    let options = method.options.as_ref();
    let level = options.map(prost_types::MethodOptions::idempotency_level);
    level == Some(IdempotencyLevel::NoSideEffects)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A method without the option is audited, so a new write cannot be missed.
    #[test]
    fn only_methods_that_declare_it_are_reads() {
        let contract = Contract::load().unwrap();
        for (path, name, reads) in [
            (
                "CreateWidget",
                "widget.v1.WidgetService/CreateWidget",
                false,
            ),
            ("GetWidget", "widget.v1.WidgetService/GetWidget", true),
            ("ListWidgets", "widget.v1.WidgetService/ListWidgets", true),
            ("Junk", "unknown", true),
        ] {
            let method = contract.find(&format!("/widget.v1.WidgetService/{path}"));
            assert_eq!((method.name.as_str(), method.reads), (name, reads));
        }
    }
}
