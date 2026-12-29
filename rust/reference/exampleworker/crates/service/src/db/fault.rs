//! Database failures without the data that the driver quotes.

use sqlx::{Error, migrate::MigrateError};

/// What failed, without the text of the server.
///
/// `PostgreSQL` quotes the refused value in that text, such as `invalid input
/// syntax for type date: "…"`. The code and the constraint are enough to find
/// the cause.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct DbFault(String);

impl From<Error> for DbFault {
    fn from(error: Error) -> Self {
        Self(match &error {
            Error::Database(refused) => {
                let code = refused.code().unwrap_or("unknown".into());
                match refused.constraint() {
                    Some(constraint) => format!("SQLSTATE {code}, constraint {constraint}"),
                    None => format!("SQLSTATE {code}"),
                }
            }
            // These come from the network or the TLS library, not from a row.
            Error::Io(_) | Error::Tls(_) | Error::PoolTimedOut | Error::PoolClosed => {
                error.to_string()
            }
            Error::ColumnDecode { index, .. } => format!("cannot decode column {index}"),
            Error::RowNotFound => "no row".to_owned(),
            _ => "the driver failed".to_owned(),
        })
    }
}

impl From<MigrateError> for DbFault {
    fn from(error: MigrateError) -> Self {
        match error {
            MigrateError::ExecuteMigration(cause, version) => {
                Self(format!("migration {version}: {}", Self::from(cause)))
            }
            MigrateError::Execute(cause) => Self::from(cause),
            // The others describe the migration files.
            other => Self(other.to_string()),
        }
    }
}
