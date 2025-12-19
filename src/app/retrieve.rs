use axum::extract::{Path, State};

use crate::json::AppJson;

use super::{AppState, schema::FsState};

pub(super) async fn retrieve_fs(
    State(app): State<AppState>,
    Path(username): Path<String>,
) -> AppJson<FsState> {
    let mut db_conn = app.db_conn.lock_arc();
    AppJson(
        crate::fs::get_fs_root(&mut db_conn, &username)
            .unwrap_or_else(|err| panic!("a db error occured: {err}"))
            .into(),
    )
}
