use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use either::Either;

use crate::{
    app::schema::{FsOperationStatus, FsUpdateDetail, FsUpdateStatus, NewReplacedData},
    fs::{File, FileEditField, FileName, Folder, FolderEditField, FolderName, MetaEditField},
    json::{AppError, AppJson, AppResult},
};

use super::{
    AppState,
    schema::{FsUpdateRequest, FsUpdateResponse},
};

const UPDATE_MESSAGE: &str = "File system updated successfully";

pub(super) async fn update_fs(
    State(app): State<AppState>,
    Path(username): Path<String>,
    AppJson(updates): AppJson<Vec<FsUpdateRequest>>,
) -> AppResult<FsUpdateResponse, UpdateError> {
    if updates.is_empty() {
        return Err(UpdateError::NoRequests).into();
    }

    let mut db_conn = app.db_conn.lock_arc();

    let (details, operations_failed) = updates
        .into_iter()
        .map(|update| match update {
            FsUpdateRequest::Add {
                _uuid: _,
                dta: item,
            } => match File::try_from(*item) {
                Ok(file) => {
                    crate::fs::add_item(&mut db_conn, &username, Either::Left(file.clone()))
                        .unwrap_or_else(|err| panic!("a db error occured: {err}"))
                        .map_err(|_| file.into())
                }
                Err((item, _)) => Folder::try_from(item)
                    .map(|folder| {
                        crate::fs::add_item(&mut db_conn, &username, Either::Right(folder.clone()))
                            .unwrap_or_else(|err| panic!("a db error occured: {err}"))
                            .map_err(|_| folder.into())
                    })
                    .map_err(|(item, _)| item)
                    .flatten(),
            }
            .map_or_else(
                |item| FsUpdateDetail::Add {
                    uuid: item.uuid,
                    // FIXME come up with a better idea about this whole thing
                    actual_name: if item.type_ == ".folder" {
                        Either::Right(
                            FolderName::new(item.name).unwrap_or_else(|_| {
                                FolderName::new("malformed".to_owned()).unwrap()
                            }),
                        )
                    } else {
                        Either::Left(FileName::new(item.name, item.type_).unwrap_or_else(|_| {
                            FileName::new("malformed".to_owned(), "err".to_owned()).unwrap()
                        }))
                    },
                    actual_path: item.location,
                    status: FsOperationStatus::Failed,
                },
                <_>::from,
            ),
            FsUpdateRequest::Replace {
                uuid: id,
                idx: field_i,
                dta: value,
            } => {
                // WARN remember to keep up-to-date w/ schema!!
                fn get_meta_edit_field(
                    field_i: usize,
                    value: NewReplacedData,
                ) -> Result<MetaEditField, ()> {
                    // TODO rework once if_let_guard gets stabilised

                    Ok(match field_i {
                        3 => {
                            if let NewReplacedData::Str(value) = value {
                                MetaEditField::Path(value.parse().map_err(|_| ())?)
                            } else {
                                Err(())?
                            }
                        }
                        6 => {
                            if let NewReplacedData::Int(value) = value {
                                MetaEditField::DesktopPosX(value)
                            } else {
                                Err(())?
                            }
                        }
                        7 => {
                            if let NewReplacedData::Int(value) = value {
                                MetaEditField::DesktopPosY(value)
                            } else {
                                Err(())?
                            }
                        }
                        11 => {
                            if let NewReplacedData::Str(value) = value {
                                MetaEditField::Icon(value)
                            } else {
                                Err(())?
                            }
                        }
                        13 => {
                            if let NewReplacedData::Str(value) = value {
                                MetaEditField::Permissions(value)
                            } else {
                                Err(())?
                            }
                        }
                        _ => Err(())?,
                    })
                }

                let item_kind = crate::fs::get_item_kind(&mut db_conn, &username, id)
                    .unwrap_or_else(|err| panic!("a db error occured: {err}"));
                match item_kind {
                    Some(crate::fs::ItemKind::File) => {
                        let edit = match field_i {
                            1 => {
                                if let NewReplacedData::Str(value) = value {
                                    Ok(FileEditField::Type(value))
                                } else {
                                    Err(())
                                }
                            }
                            2 => {
                                if let NewReplacedData::Str(value) = value {
                                    Ok(FileEditField::Name(value))
                                } else {
                                    Err(())
                                }
                            }
                            4 => {
                                if let NewReplacedData::Str(value) = value {
                                    Ok(FileEditField::Data(value))
                                } else {
                                    Err(())
                                }
                            }
                            3 | 6 | 7 | 11 | 13 => {
                                get_meta_edit_field(field_i, value).map(FileEditField::Meta)
                            }
                            _ => Err(()),
                        };

                        match edit {
                            Err(_) => FsUpdateDetail::Replace {
                                uuid: id,
                                chunk_index: field_i,
                                status: FsOperationStatus::Failed,
                            },
                            Ok(edit) => {
                                let res = crate::fs::edit_file(&mut db_conn, &username, id, edit);

                                FsUpdateDetail::Replace {
                                    uuid: id,
                                    chunk_index: field_i,
                                    status: res.map_or(FsOperationStatus::Failed, |_| {
                                        FsOperationStatus::Success
                                    }),
                                }
                            }
                        }
                    }
                    Some(crate::fs::ItemKind::Folder) => {
                        let edit = match field_i {
                            2 => {
                                if let NewReplacedData::Str(value) = value {
                                    Ok(FolderEditField::Name(value))
                                } else {
                                    Err(())
                                }
                            }

                            3 | 6 | 7 | 11 | 13 => {
                                get_meta_edit_field(field_i, value).map(FolderEditField::Meta)
                            }
                            _ => Err(()),
                        };

                        match edit {
                            Err(_) => FsUpdateDetail::Replace {
                                uuid: id,
                                chunk_index: field_i,
                                status: FsOperationStatus::Failed,
                            },
                            Ok(edit) => {
                                let res = crate::fs::edit_folder(&mut db_conn, &username, id, edit);

                                FsUpdateDetail::Replace {
                                    uuid: id,
                                    chunk_index: field_i,
                                    status: res.map_or(FsOperationStatus::Failed, |_| {
                                        FsOperationStatus::Success
                                    }),
                                }
                            }
                        }
                    }
                    None => FsUpdateDetail::Replace {
                        uuid: id,
                        chunk_index: field_i,
                        status: FsOperationStatus::Failed,
                    },
                }
            }
            FsUpdateRequest::Delete { uuid: id } => {
                let res = crate::fs::delete_item(&mut db_conn, &username, id);

                FsUpdateDetail::Delete {
                    uuid: id,
                    status: res.map_or(FsOperationStatus::Failed, |_| FsOperationStatus::Success),
                }
            }
        })
        .fold((Vec::new(), 0), |(mut ops, mut failed), detail| {
            if matches!(detail.status(), FsOperationStatus::Failed) {
                failed += 1;
            }
            ops.push(detail);
            (ops, failed)
        });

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
