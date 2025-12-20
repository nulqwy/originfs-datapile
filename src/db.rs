use std::path::Path;

use diesel::{Connection, SqliteConnection, connection::SimpleConnection};

pub mod funcs;
pub mod migration;
pub mod models;
pub mod schema;
mod sql_types;
pub mod types;

pub use diesel::result::Error as DbError;
pub type DbRes<T> = Result<T, DbError>;

pub fn establish_connection(database_path: &Path) -> SqliteConnection {
    let mut conn = SqliteConnection::establish(
        database_path
            .as_os_str()
            .to_str()
            .expect("should be unicode"),
    )
    .unwrap_or_else(|err| panic!("failed to establish connection to a database: {err}"));

    conn.batch_execute(
        r#"
        pragma busy_timeout = 5000;
        pragma journal_mode = wal;
        pragma synchronous = normal;
        pragma journal_size_limit = 1048576;  -- 1 MiB
        pragma mmap_size = 8388608;  -- 8 MiB
        pragma cache_size = 512;  -- w/ 4KiB pages = 2 MiB
        pragma temp_store = memory;
        pragma wal_autocheckpoint = 256; -- w/ 4KiB pages = 1 MiB
        pragma wal_checkpoint(truncate);
        pragma foreign_keys = on;
        "#,
    )
    .unwrap_or_else(|err| panic!("failed to configure database connection: {err}"));

    conn
}
