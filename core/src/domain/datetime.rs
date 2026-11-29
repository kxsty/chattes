use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Sqlite;
use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::sqlite::SqliteArgumentsBuffer;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DateTimeModel(pub DateTime<Utc>);

impl From<String> for DateTimeModel {
    fn from(value: String) -> Self {
        Self(DateTime::<Utc>::from_str(&value).unwrap_or_default())
    }
}

impl sqlx::Type<Sqlite> for DateTimeModel {
    fn type_info() -> <Sqlite as sqlx::Database>::TypeInfo {
        <DateTime<Utc> as sqlx::Type<Sqlite>>::type_info()
    }
}

impl sqlx::Encode<'_, Sqlite> for DateTimeModel {
    fn encode_by_ref(&self, buf: &mut SqliteArgumentsBuffer) -> Result<IsNull, BoxDynError> {
        <DateTime<Utc> as sqlx::Encode<Sqlite>>::encode_by_ref(&self.0, buf)
    }
}
