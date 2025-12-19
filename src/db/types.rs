use diesel::{
    backend::Backend,
    deserialize::{FromSql, FromSqlRow},
    expression::AsExpression,
    serialize::{IsNull, ToSql},
    sql_types::Text,
    sqlite::Sqlite,
};

use crate::fs::path::Path as FsPath;

use super::sql_types::{Path, Uuid, UuidArray};

#[derive(Debug, Clone, Copy, FromSqlRow, AsExpression)]
#[diesel(sql_type = Uuid)]
pub struct SqlUuid(pub uuid::Uuid);

impl ToSql<Uuid, Sqlite> for SqlUuid {
    fn to_sql<'b>(
        &'b self,
        out: &mut diesel::serialize::Output<'b, '_, Sqlite>,
    ) -> diesel::serialize::Result {
        out.set_value(self.0.to_string());
        Ok(IsNull::No)
    }
}

impl FromSql<Uuid, Sqlite> for SqlUuid {
    fn from_sql(bytes: <Sqlite as Backend>::RawValue<'_>) -> diesel::deserialize::Result<Self> {
        Ok(SqlUuid(
            uuid::Uuid::try_parse(
                <String as FromSql<Text, _>>::from_sql(bytes)
                    .expect("only text will be stored")
                    .as_str(),
            )
            .expect("only uuid should be written there"),
        ))
    }
}

impl From<uuid::Uuid> for SqlUuid {
    fn from(value: uuid::Uuid) -> Self {
        Self(value)
    }
}

impl From<SqlUuid> for uuid::Uuid {
    fn from(value: SqlUuid) -> Self {
        value.0
    }
}

#[derive(Debug, Clone, FromSqlRow, AsExpression)]
#[diesel(sql_type = UuidArray)]
pub struct SqlUuidVec(pub Vec<uuid::Uuid>);

impl ToSql<UuidArray, Sqlite> for SqlUuidVec {
    fn to_sql<'b>(
        &'b self,
        out: &mut diesel::serialize::Output<'b, '_, Sqlite>,
    ) -> diesel::serialize::Result {
        if self.0.is_empty() {
            out.set_value("");
        } else {
            let last_i = self.0.len() - 1;
            out.set_value(self.0.iter().map(ToString::to_string).enumerate().fold(
                String::new(),
                |mut r, (i, id)| {
                    r.push_str(&id);
                    if i != last_i {
                        r.push(' ');
                    }
                    r
                },
            ));
        }

        Ok(IsNull::No)
    }
}

impl FromSql<UuidArray, Sqlite> for SqlUuidVec {
    fn from_sql(bytes: <Sqlite as Backend>::RawValue<'_>) -> diesel::deserialize::Result<Self> {
        let raw = <String as FromSql<Text, _>>::from_sql(bytes).expect("only text will be stored");
        if raw.is_empty() {
            Ok(SqlUuidVec(vec![]))
        } else {
            Ok(SqlUuidVec(
                raw.split(" ")
                    .map(|id_s| {
                        uuid::Uuid::try_parse(id_s).expect("only uuid should be written there")
                    })
                    .collect(),
            ))
        }
    }
}

impl From<Vec<uuid::Uuid>> for SqlUuidVec {
    fn from(value: Vec<uuid::Uuid>) -> Self {
        Self(value)
    }
}

impl From<SqlUuidVec> for Vec<uuid::Uuid> {
    fn from(value: SqlUuidVec) -> Self {
        value.0
    }
}

#[derive(Debug, Clone, FromSqlRow, AsExpression)]
#[diesel(sql_type = Path)]
pub struct SqlPath(pub FsPath);

impl ToSql<Path, Sqlite> for SqlPath {
    fn to_sql<'b>(
        &'b self,
        out: &mut diesel::serialize::Output<'b, '_, Sqlite>,
    ) -> diesel::serialize::Result {
        out.set_value(self.0.to_string());
        Ok(IsNull::No)
    }
}

impl FromSql<Path, Sqlite> for SqlPath {
    fn from_sql(bytes: <Sqlite as Backend>::RawValue<'_>) -> diesel::deserialize::Result<Self> {
        let raw =
            <String as FromSql<Text, _>>::from_sql(bytes).expect("only text should be stored");
        Ok(Self(raw.parse().expect("only path should be stored")))
    }
}

impl From<FsPath> for SqlPath {
    fn from(p: FsPath) -> Self {
        Self(p)
    }
}

impl From<SqlPath> for FsPath {
    fn from(p: SqlPath) -> Self {
        p.0
    }
}
