use diesel::{query_builder::QueryId, sql_types::SqlType};

#[derive(SqlType, QueryId)]
#[diesel(sqlite_type(name = "Text"))]
pub struct Uuid;

#[derive(SqlType, QueryId)]
#[diesel(sqlite_type(name = "Text"))]
pub struct UuidArray;

#[derive(SqlType, QueryId)]
#[diesel(sqlite_type(name = "Text"))]
pub struct Path;
