use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use diesel::SqliteConnection;
use either::Either;
use tracing::info;
use uuid::Uuid;

use crate::{
    app::schema::{
        FsAddDetails, FsDeleteDetails, FsItem, FsOperationStatus, FsReplaceDetails,
        FsUpdateDetails, FsUpdateStatus, NewReplacedData,
    },
    fs::{File, FileEditField, FileName, Folder, FolderEditField},
    json::{AppError, AppJson, AppResult},
};

use super::{
    AppState,
    schema::{FsUpdateRequest, FsUpdateResponse},
};

const UPDATE_MESSAGE: &str = "File system updated successfully";

#[tracing::instrument(
    skip(app, updates),
    fields(
        updates = updates.len()
    )
)]
pub(super) async fn update_fs(
    State(app): State<AppState>,
    Path(username): Path<String>,
    AppJson(updates): AppJson<Vec<FsUpdateRequest>>,
) -> AppResult<FsUpdateResponse, UpdateError> {
    info!("executing update operations");

    if updates.is_empty() {
        info!("no commands");
        return Err(UpdateError::NoRequests).into();
    }

    let mut db_conn = app.db_conn.lock_arc();

    let (details, operations_failed) = updates
        .into_iter()
        .enumerate()
        .map(|(i, update)| match update {
            FsUpdateRequest::Add {
                _uuid: _,
                dta: item,
            } => {
                info!(order = ?i, "adding an item");

                FsUpdateDetails::Add(add_item(&mut db_conn, &username, *item))
            }
            FsUpdateRequest::Replace {
                uuid: id,
                idx: field_i,
                dta: value,
            } => {
                info!(order = ?i, "updating an item");

                FsUpdateDetails::Replace(update_item(&mut db_conn, &username, id, field_i, value))
            }
            FsUpdateRequest::Delete { uuid: id } => {
                info!(order = ?i, "deleteing an item");

                FsUpdateDetails::Delete(delete_item(&mut db_conn, &username, id))
            }
        })
        .fold((Vec::new(), 0), |(mut ops, mut failed), detail| {
            if matches!(detail.status(), FsOperationStatus::Failed) {
                failed += 1;
            }
            ops.push(detail);
            (ops, failed)
        });

    info!("finished");

    Ok(FsUpdateResponse {
        operations_completed: details.len(),
        operations_failed,
        status: if operations_failed == 0 {
            FsUpdateStatus::Success
        } else if operations_failed < details.len() {
            FsUpdateStatus::PartialSuccess
        } else {
            FsUpdateStatus::Error
        },
        details,
        message: UPDATE_MESSAGE.to_owned(),
        user: username,
    })
    .into()
}

pub enum UpdateError {
    NoRequests,
}

impl From<UpdateError> for AppError {
    fn from(err: UpdateError) -> Self {
        match err {
            UpdateError::NoRequests => AppError {
                code: StatusCode::BAD_REQUEST,
                error: "Error processing request".to_owned(),
                message: None,
            },
        }
    }
}

fn add_item(conn: &mut SqliteConnection, username: &str, item: FsItem) -> FsAddDetails {
    if item.type_ == FsItem::FOLDER_TYPE {
        match Folder::try_from(item) {
            Ok(folder) => crate::fs::add_item(conn, username, Either::Right(folder))
                .unwrap_or_else(|err| panic!("a db error occured: {err}"))
                .map_err(|_| ()),
            Err(_) => Err(()),
        }
    } else {
        match File::try_from(item) {
            Ok(file) => crate::fs::add_item(conn, username, Either::Left(file))
                .unwrap_or_else(|err| panic!("a db error occured: {err}"))
                .map_err(|_| ()),
            Err(_) => Err(()),
        }
    }
    .map_or_else(
        |()| FsAddDetails {
            uuid: Uuid::default(),
            actual_name: Either::Left(FileName::new("error".to_owned(), "err".to_owned()).unwrap()),
            actual_path: crate::fs::Path::default(),
            status: FsOperationStatus::Failed,
        },
        <_>::from,
    )
}

fn update_item(
    conn: &mut SqliteConnection,
    username: &str,
    id: Uuid,
    field_i: usize,
    value: NewReplacedData,
) -> FsReplaceDetails {
    let item_kind = crate::fs::get_item_kind(conn, username, id)
        .unwrap_or_else(|err| panic!("a db error occured: {err}"));

    match item_kind {
        Some(crate::fs::ItemKind::File) => match FileEditField::try_from((field_i, value)) {
            Ok(edit) => {
                let res = crate::fs::edit_file(conn, username, id, edit);

                FsReplaceDetails {
                    uuid: id,
                    chunk_index: field_i,
                    status: res.map_or(FsOperationStatus::Failed, |_| FsOperationStatus::Success),
                }
            }
            Err(()) => FsReplaceDetails {
                uuid: id,
                chunk_index: field_i,
                status: FsOperationStatus::Failed,
            },
        },
        Some(crate::fs::ItemKind::Folder) => match FolderEditField::try_from((field_i, value)) {
            Ok(edit) => {
                let res = crate::fs::edit_folder(conn, username, id, edit);

                FsReplaceDetails {
                    uuid: id,
                    chunk_index: field_i,
                    status: res.map_or(FsOperationStatus::Failed, |_| FsOperationStatus::Success),
                }
            }
            Err(()) => FsReplaceDetails {
                uuid: id,
                chunk_index: field_i,
                status: FsOperationStatus::Failed,
            },
        },
        None => FsReplaceDetails {
            uuid: id,
            chunk_index: field_i,
            status: FsOperationStatus::Failed,
        },
    }
}

fn delete_item(conn: &mut SqliteConnection, username: &str, id: Uuid) -> FsDeleteDetails {
    let res = crate::fs::delete_item(conn, username, id);

    FsDeleteDetails {
        uuid: id,
        status: res.map_or(FsOperationStatus::Failed, |_| FsOperationStatus::Success),
    }
}
