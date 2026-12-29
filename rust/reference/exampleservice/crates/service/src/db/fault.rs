//! Database failures without the data that the driver quotes.

use sqlx::{Error, migrate::MigrateError};

/// SQLSTATE classes of a server that cannot work at the moment: connection,
/// resources, shutdown or cancelled statement, and a transaction to repeat.
const OUTAGES: [&str; 4] = ["08", "53", "57", "40"];
const LOCK_NOT_AVAILABLE: &str = "55P03";

/// What failed, without the text of the server.
///
/// `PostgreSQL` quotes the refused value in that text, such as `invalid input
/// syntax for type date: "…"`. The code and the constraint are enough to find
/// the cause.
#[derive(Debug, thiserror::Error)]
#[error("{text}")]
pub struct DbFault {
    text: String,
    outage: bool,
}

impl DbFault {
    /// Reports whether the server is down or too busy. Otherwise the statement
    /// or the data has a defect, and trying again does not help.
    #[must_use]
    pub fn is_outage(&self) -> bool {
        self.outage
    }

    fn refused(code: Option<&str>, constraint: Option<&str>) -> Self {
        let code = code.unwrap_or("unknown");
        let class = code.get(..2).unwrap_or_default();
        Self {
            text: match constraint {
                Some(constraint) => format!("SQLSTATE {code}, constraint {constraint}"),
                None => format!("SQLSTATE {code}"),
            },
            outage: OUTAGES.contains(&class) || code == LOCK_NOT_AVAILABLE,
        }
    }

    fn defect(text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            text,
            outage: false,
        }
    }
}

impl From<Error> for DbFault {
    fn from(error: Error) -> Self {
        match &error {
            Error::Database(refused) => {
                Self::refused(refused.code().as_deref(), refused.constraint())
            }
            // These come from the network or the TLS library, not from a row.
            Error::Io(_) | Error::Tls(_) | Error::PoolTimedOut | Error::PoolClosed => Self {
                text: error.to_string(),
                outage: true,
            },
            Error::ColumnDecode { index, .. } => {
                Self::defect(format!("cannot decode column {index}"))
            }
            Error::RowNotFound => Self::defect("no row"),
            _ => Self::defect("the driver failed"),
        }
    }
}

impl From<MigrateError> for DbFault {
    fn from(error: MigrateError) -> Self {
        match error {
            MigrateError::ExecuteMigration(cause, version) => {
                let cause = Self::from(cause);
                Self {
                    text: format!("migration {version}: {cause}"),
                    ..cause
                }
            }
            MigrateError::Execute(cause) => Self::from(cause),
            // The others describe the migration files.
            other => Self::defect(other.to_string()),
        }
    }
}
