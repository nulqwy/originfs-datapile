use diesel::SqliteConnection;
use diesel::prelude::*;
use either::Either;
use tracing::{debug, info, trace, warn};

use crate::db::schema::{files, folders, metas};
use crate::db::types::SqlPath;
use crate::db::{self, DbError, DbRes, models as dbm};

use crate::db::types::{SqlUuid, SqlUuidVec};
use crate::users;

pub use path::{FileName, FolderName, Path, PathComponent};

pub mod path;

#[tracing::instrument(skip(conn))]
pub fn get_fs_root(conn: &mut SqliteConnection, username: &str) -> DbRes<FsBundle> {
    info!("getting fs root");

    if !users::ensure_user(conn, username)? {
        info!("user didn't exist, shortcutting");

        return Ok(FsBundle {
            folders: vec![],
            files: vec![],
        });
    }

    conn.transaction::<_, DbError, _>(|conn| {
        debug!("getting folders");
        let folders_ = folders::table
            .inner_join(metas::table)
            .filter(folders::owner.eq(username))
            .select((dbm::Folder::as_select(), dbm::Meta::as_select()))
            .load::<(dbm::Folder, dbm::Meta)>(conn)?;

        debug!("getting files");
        let files_ = files::table
            .inner_join(metas::table)
            .filter(files::owner.eq(username))
            .select((dbm::File::as_select(), dbm::Meta::as_select()))
            .load::<(dbm::File, dbm::Meta)>(conn)?;

        info!(n = folders_.len() + files_.len(), "got all items");

        Ok(FsBundle {
            folders: folders_.into_iter().map(<_>::from).collect(),
            files: files_.into_iter().map(<_>::from).collect(),
        })
    })
}

#[tracing::instrument(level = "debug", skip(conn), ret)]
pub fn get_item_kind(
    conn: &mut SqliteConnection,
    username: &str,
    id: uuid::Uuid,
) -> DbRes<Option<ItemKind>> {
    debug!("getting item kind");

    if !users::ensure_user(conn, username)? {
        info!("user didn't exist, shortcutting");

        return Ok(None);
    }

    conn.transaction::<_, DbError, _>(|conn| {
        let is_file = diesel::select(diesel::dsl::exists(
            files::table
                .filter(files::owner.eq(username))
                .filter(files::id.eq(SqlUuid(id))),
        ))
        .get_result(conn)?;

        if is_file {
            Ok(Some(ItemKind::File))
        } else {
            let is_folder = diesel::select(diesel::dsl::exists(
                folders::table
                    .filter(folders::owner.eq(username))
                    .filter(folders::id.eq(SqlUuid(id))),
            ))
            .get_result::<bool>(conn)?;

            Ok(is_folder.then_some(ItemKind::Folder))
        }
    })
}

#[tracing::instrument(level = "debug", skip(conn), ret)]
fn get_item_parent_id(
    conn: &mut SqliteConnection,
    (id, kind): (uuid::Uuid, ItemKind),
) -> DbRes<Option<uuid::Uuid>> {
    debug!("getting item's parent");

    match kind {
        ItemKind::Folder => files::table
            .filter(files::id.eq(SqlUuid(id)))
            .select(files::parent)
            .get_result::<Option<SqlUuid>>(conn)
            .map(|p| p.map(|id| id.into())),
        ItemKind::File => folders::table
            .filter(folders::id.eq(SqlUuid(id)))
            .select(folders::parent)
            .get_result::<Option<SqlUuid>>(conn)
            .map(|p| p.map(|id| id.into())),
    }
}

/// None - not found / path not normal
/// Some(None) - it's root
/// Some(Some(...)) - the found item
///
/// to be called only on normal paths
#[tracing::instrument(skip(conn), ret)]
pub fn find_item_id_by_path(
    conn: &mut SqliteConnection,
    username: &str,
    path: &Path,
) -> DbRes<Option<Option<(uuid::Uuid, ItemKind)>>> {
    info!("searching for an item");

    debug_assert!(path.is_normal());

    if path.is_empty() {
        trace!("path is empty, returning root");

        return Ok(Some(None));
    }

    if !users::ensure_user(conn, username)? {
        info!("user didn't exist, shortcutting");

        return Ok(None);
    }

    conn.transaction::<_, DbError, _>(|conn| {
        let parent_id = {
            let mut parent_id = None;

            for comp in path.comps_except_last() {
                match comp {
                    PathComponent::Child(folder) => {
                        debug!(?folder, "started search for next parent");

                        let Some(folder_id) = find_folder_id(conn, username, parent_id, folder)?
                        else {
                            debug!("not found");
                            return Ok(None);
                        };

                        debug!(?folder_id, "found next parent");

                        parent_id = Some(folder_id);
                    }
                    _ => unreachable!("path should be normal"),
                }
            }

            parent_id
        };

        debug!(?parent_id, "searching for end item");
        Ok(match path.last().expect("empty path is handled above") {
            Either::Left(file) => {
                let Some(res) =
                    find_file_id(conn, username, parent_id, file)?.map(|f| (f, ItemKind::File))
                else {
                    debug!("not found");
                    return Ok(None);
                };

                debug!(?res, "found");

                Some(Some(res))
            }
            Either::Right(PathComponent::Child(folder)) => {
                let Some(res) = find_folder_id(conn, username, parent_id, folder)?
                    .map(|f| (f, ItemKind::Folder))
                else {
                    debug!("not found");
                    return Ok(None);
                };

                debug!(?res, "found");

                Some(Some(res))
            }
            Either::Right(_) => unreachable!("path should be normal"),
        })
    })
}

#[tracing::instrument(level = "debug", skip(conn, username))]
fn find_item_id(
    conn: &mut SqliteConnection,
    username: &str,
    parent: Option<uuid::Uuid>,
    name: Either<&FileName, &FolderName>,
) -> DbRes<Option<uuid::Uuid>> {
    debug!("searching for an item");

    match name {
        Either::Left(file) => find_file_id(conn, username, parent, file),
        Either::Right(folder) => find_folder_id(conn, username, parent, folder),
    }
}

#[tracing::instrument(level = "debug", skip(conn, username))]
fn find_file_id(
    conn: &mut SqliteConnection,
    username: &str,
    parent: Option<uuid::Uuid>,
    name: &FileName,
) -> DbRes<Option<uuid::Uuid>> {
    debug!("searching for a file");

    debug_assert!(name.is_normal());

    let file_id = {
        let q = files::table
            .filter(files::owner.eq(username))
            .filter(files::name.eq(name.name()))
            .filter(files::type_.eq(name.extention()))
            .select(files::id);

        if let Some(parent) = parent {
            q.filter(files::parent.eq(SqlUuid(parent)))
                .get_result::<SqlUuid>(conn)
                .optional()?
        } else {
            q.filter(files::parent.is_null())
                .get_result::<SqlUuid>(conn)
                .optional()?
        }
    };

    Ok(file_id.map(|id| id.into()))
}

#[tracing::instrument(level = "debug", skip(conn, username))]
fn find_folder_id(
    conn: &mut SqliteConnection,
    username: &str,
    parent: Option<uuid::Uuid>,
    name: &FolderName,
) -> DbRes<Option<uuid::Uuid>> {
    debug!("searching for a folder");

    debug_assert!(name.is_normal());

    let folder_id = {
        let q = folders::table
            .filter(folders::owner.eq(username))
            .filter(folders::name.eq(name.name()))
            .select(folders::id);

        if let Some(parent) = parent {
            q.filter(folders::parent.eq(SqlUuid(parent)))
                .first::<SqlUuid>(conn)
                .optional()?
        } else {
            q.filter(folders::parent.is_null())
                .first::<SqlUuid>(conn)
                .optional()?
        }
    };

    Ok(folder_id.map(|id| id.into()))
}

#[tracing::instrument(skip(conn, item), fields(item_is_file = ?item.is_left()))]
pub fn add_item(
    conn: &mut SqliteConnection,
    username: &str,
    item: Either<File, Folder>,
) -> DbRes<Result<ItemAddResult, ItemAddError>> {
    info!("adding an item");

    if !users::ensure_user(conn, username)? {
        info!("user didn't exist, shortcutting");

        return Ok(Err(ItemAddError::ParentNotFound));
    }

    let item_meta = item
        .as_ref()
        .either(|file| &file.meta, |folder| &folder.meta)
        .clone();

    debug!("normalising path");

    let Some(path) = item_meta.path.clone().normalise() else {
        return Ok(Err(ItemAddError::PathBreaksOut));
    };

    debug!(?path, "normalised");

    conn.transaction::<_, DbError, _>(|conn| {
        debug!("searching for a parent");

        let Some(parent) = find_item_id_by_path(conn, username, &path)? else {
            return Ok(Err(ItemAddError::ParentNotFound));
        };

        let parent_id = if let Some((parent_id, parent_kind)) = parent {
            if !matches!(parent_kind, ItemKind::Folder) {
                debug!(?parent_id, "parent is not a folder");

                return Ok(Err(ItemAddError::ParentNotFolder));
            }

            Some(parent_id)
        } else {
            None
        };

        debug!("generating name");

        let Some(generated_name) = generate_item_name(
            conn,
            username,
            parent_id,
            item.as_ref()
                .map_either(|f| f.name.clone(), |f| f.name.clone()),
        )?
        else {
            return Ok(Err(ItemAddError::RanOutOfSuffixes));
        };

        debug!(?generated_name, "generated");

        debug!("creating meta");

        let meta_id = diesel::insert_into(metas::table)
            .values(dbm::NewMeta::from((item_meta.clone(), path.clone())))
            .returning(metas::id)
            .get_result(conn)?;

        debug!(?meta_id, "created");

        let item_id = item.as_ref().either(|file| file.id, |folder| folder.id);

        debug!(is_file = ?item.is_left(), "adding item itself");

        match item {
            Either::Left(file) => diesel::insert_into(files::table)
                .values(dbm::File::from(dbm::IntermediateFile {
                    owner: username.to_owned(),
                    file,
                    name: generated_name
                        .clone()
                        .left()
                        .expect("either should match with initial name"),
                    parent: parent_id,
                    meta_id,
                }))
                .execute(conn)?,
            Either::Right(folder) => diesel::insert_into(folders::table)
                .values(dbm::Folder::from(dbm::IntermediateFolder {
                    owner: username.to_owned(),
                    folder,
                    name: generated_name
                        .clone()
                        .right()
                        .expect("either should match with initial name"),
                    parent: parent_id,
                    meta_id,
                }))
                .execute(conn)?,
        };

        if let Some(parent_id) = parent_id {
            debug!("updating parent's folder");

            update_parent_folder_add(conn, parent_id, item_id)?;
        }

        Ok(Ok(ItemAddResult {
            id: item_id,
            unique_name: generated_name,
            resolved_path: path,
        }))
    })
}

#[tracing::instrument(level = "debug", skip(conn, username))]
fn generate_item_name(
    conn: &mut SqliteConnection,
    username: &str,
    parent_id: Option<uuid::Uuid>,
    current_name: Either<FileName, FolderName>,
) -> DbRes<Option<Either<FileName, FolderName>>> {
    debug!("generating an item name");

    if find_item_id(conn, username, parent_id, current_name.as_ref())?.is_none() {
        debug!("current name is already available");

        Ok(Some(current_name))
    } else {
        let mut suffix = 1u64;
        loop {
            debug!(?suffix, "attempting with a suffix");

            let gen_name = current_name.as_ref().map_either(
                |file| {
                    FileName::new(
                        format!("{} ({})", file.name(), suffix),
                        file.extention().to_owned(),
                    )
                    .expect("was valid, should stay valid")
                },
                |folder| {
                    FolderName::new(format!("{} ({})", folder.name(), suffix))
                        .expect("was valid, should stay valid")
                },
            );

            if find_item_id(conn, username, parent_id, gen_name.as_ref())?.is_none() {
                debug!("found available");

                break Ok(Some(gen_name));
            } else {
                debug!("trying next suffix");

                let Some(new_suffix) = suffix.checked_add(1) else {
                    warn!("ran out of suffixes");

                    return Ok(None);
                };

                suffix = new_suffix;
            }
        }
    }
}

#[tracing::instrument(level = "debug", skip(conn))]
fn update_parent_folder_add(
    conn: &mut SqliteConnection,
    parent_id: uuid::Uuid,
    added_item_id: uuid::Uuid,
) -> DbRes<()> {
    debug!("updating parent with a new item");

    conn.transaction::<_, DbError, _>(|conn| {
        let (mut parent_items, meta_id) = folders::table
            .filter(folders::id.eq(SqlUuid(parent_id)))
            .select((folders::items, folders::meta_id))
            .get_result::<(SqlUuidVec, i64)>(conn)?;

        parent_items.0.push(added_item_id);

        diesel::update(folders::table.filter(folders::id.eq(SqlUuid(parent_id))))
            .set(folders::items.eq(parent_items))
            .execute(conn)?;

        update_meta_edited_field(conn, meta_id)?;

        Ok(())
    })
}

#[tracing::instrument(level = "debug", skip(conn))]
fn update_parent_folder_remove(
    conn: &mut SqliteConnection,
    parent_id: uuid::Uuid,
    removed_item_id: uuid::Uuid,
) -> DbRes<Option<()>> {
    debug!("updating parent with now-gone item");

    conn.transaction::<_, DbError, _>(|conn| {
        let (mut parent_items, meta_id) = folders::table
            .filter(folders::id.eq(SqlUuid(parent_id)))
            .select((folders::items, folders::meta_id))
            .get_result::<(SqlUuidVec, i64)>(conn)?;

        if let Some(i) = parent_items
            .0
            .iter()
            .position(|&item| item == removed_item_id)
        {
            parent_items.0.swap_remove(i);
        } else {
            return Ok(None);
        }

        diesel::update(folders::table.filter(folders::id.eq(SqlUuid(parent_id))))
            .set(folders::items.eq(parent_items))
            .execute(conn)?;

        update_meta_edited_field(conn, meta_id)?;

        Ok(Some(()))
    })
}

#[tracing::instrument(level = "debug", skip(conn))]
fn update_meta_edited_field(conn: &mut SqliteConnection, id: i64) -> DbRes<()> {
    debug!("updating meta's 'edited' field");

    diesel::update(metas::table.filter(metas::id.eq(id)))
        .set(metas::edited.eq(db::funcs::unixepoch("now", "subsec")))
        .execute(conn)?;

    Ok(())
}

pub struct ItemAddResult {
    pub id: uuid::Uuid,
    pub unique_name: Either<FileName, FolderName>,
    pub resolved_path: Path,
}

pub enum ItemAddError {
    RanOutOfSuffixes,
    PathBreaksOut,
    ParentNotFound,
    ParentNotFolder,
}

#[tracing::instrument(skip(conn))]
pub fn edit_file(
    conn: &mut SqliteConnection,
    username: &str,
    id: uuid::Uuid,
    field: FileEditField,
) -> DbRes<Result<(), ItemEditError>> {
    info!("editing a file");

    if !users::ensure_user(conn, username)? {
        info!("user didn't exist, shortcutting");

        return Ok(Err(ItemEditError::ItemDoesNotExist));
    }

    if let FileEditField::Meta(meta_edit) = field {
        conn.transaction::<_, DbError, _>(|conn| {
            let Some(meta_id) = files::table
                .filter(files::owner.eq(username))
                .filter(files::id.eq(SqlUuid(id)))
                .select(files::meta_id)
                .get_result::<i64>(conn)
                .optional()?
            else {
                return Ok(Err(ItemEditError::ItemDoesNotExist));
            };

            edit_meta(conn, username, meta_id, (id, ItemKind::File), meta_edit)
        })
    } else {
        conn.transaction::<_, DbError, _>(|conn| {
            let Some(meta_id) = diesel::update(
                files::table
                    .filter(files::owner.eq(username))
                    .filter(files::id.eq(SqlUuid(id))),
            )
            .set(match field {
                FileEditField::Name(new_name) => dbm::EditFile {
                    name: Some(new_name),
                    ..Default::default()
                },
                FileEditField::Type(new_type) => dbm::EditFile {
                    type_: Some(new_type),
                    ..Default::default()
                },
                FileEditField::Data(new_data) => dbm::EditFile {
                    data: Some(new_data),
                    ..Default::default()
                },
                FileEditField::Meta(..) => unreachable!("meta edit is handled above"),
            })
            .returning(files::meta_id)
            .get_result::<i64>(conn)
            .optional()?
            else {
                return Ok(Err(ItemEditError::ItemDoesNotExist));
            };

            update_meta_edited_field(conn, meta_id)?;

            Ok(Ok(()))
        })
    }
}

#[tracing::instrument(skip(conn))]
pub fn edit_folder(
    conn: &mut SqliteConnection,
    username: &str,
    id: uuid::Uuid,
    field: FolderEditField,
) -> DbRes<Result<(), ItemEditError>> {
    info!("editing a folder");

    if !users::ensure_user(conn, username)? {
        info!("user didn't exist, shortcutting");

        return Ok(Err(ItemEditError::ItemDoesNotExist));
    }

    if let FolderEditField::Meta(meta_edit) = field {
        conn.transaction::<_, DbError, _>(|conn| {
            let Some(meta_id) = folders::table
                .filter(folders::owner.eq(username))
                .filter(folders::id.eq(SqlUuid(id)))
                .select(folders::meta_id)
                .get_result::<i64>(conn)
                .optional()?
            else {
                return Ok(Err(ItemEditError::ItemDoesNotExist));
            };

            edit_meta(conn, username, meta_id, (id, ItemKind::Folder), meta_edit)
        })
    } else {
        conn.transaction::<_, DbError, _>(|conn| {
            let Some(meta_id) = diesel::update(
                folders::table
                    .filter(folders::owner.eq(username))
                    .filter(folders::id.eq(SqlUuid(id))),
            )
            .set(match field {
                FolderEditField::Name(new_name) => dbm::EditFolder {
                    name: Some(new_name),
                    ..Default::default()
                },
                FolderEditField::Meta(..) => unreachable!("meta edit is handled above"),
            })
            .returning(folders::meta_id)
            .get_result::<i64>(conn)
            .optional()?
            else {
                return Ok(Err(ItemEditError::ItemDoesNotExist));
            };

            update_meta_edited_field(conn, meta_id)?;

            Ok(Ok(()))
        })
    }
}

#[tracing::instrument(level = "debug", skip(conn, username, item_id, item_kind, meta_edit))]
fn edit_meta(
    conn: &mut SqliteConnection,
    username: &str,
    meta_id: i64,
    (item_id, item_kind): (uuid::Uuid, ItemKind),
    meta_edit: MetaEditField,
) -> DbRes<Result<(), ItemEditError>> {
    debug!("editing meta");

    if let MetaEditField::Path(new_parent) = meta_edit {
        debug!("moving an item");

        debug!("normalising new path");

        let Some(new_path) = new_parent.normalise() else {
            return Ok(Err(ItemEditError::NewParentPathBreaksOut));
        };

        debug!(?new_path, "normalised");

        let mut err = None;
        let db_res = conn.transaction::<_, DbError, _>(|conn| {
            let parent_item_id = get_item_parent_id(conn, (item_id, item_kind))?;

            if let Some(parent_id) = parent_item_id {
                update_parent_folder_remove(conn, parent_id, item_id)?;
            }

            let Some(new_parent) = find_item_id_by_path(conn, username, &new_path)? else {
                err = Some(ItemEditError::NewParentDoesNotExist);
                return Err(DbError::RollbackTransaction);
            };

            let new_parent_id = {
                if let Some((id, kind)) = new_parent {
                    if !matches!(kind, ItemKind::Folder) {
                        err = Some(ItemEditError::NewParentNotFolder);
                        return Err(DbError::RollbackTransaction);
                    }

                    Some(id)
                } else {
                    None
                }
            };

            debug!("updating associated item");

            match item_kind {
                ItemKind::Folder => diesel::update(
                    folders::table
                        .filter(folders::owner.eq(username))
                        .filter(folders::id.eq(SqlUuid(item_id))),
                )
                .set(folders::parent.eq(new_parent_id.map(SqlUuid)))
                .execute(conn)?,
                ItemKind::File => diesel::update(
                    files::table
                        .filter(files::owner.eq(username))
                        .filter(files::id.eq(SqlUuid(item_id))),
                )
                .set(files::parent.eq(new_parent_id.map(SqlUuid)))
                .execute(conn)?,
            };

            if let Some(parent_id) = new_parent_id {
                update_parent_folder_add(conn, parent_id, item_id)?;
            };

            diesel::update(metas::table.filter(metas::id.eq(meta_id)))
                .set(metas::path.eq(SqlPath(new_path)))
                .execute(conn)?;

            // XXX i don't think move should count as editing of the item

            Ok(Ok(()))
        });

        match db_res {
            Err(DbError::RollbackTransaction) => Ok(Err(
                err.expect("db error rollback is only thrown by failing cases")
            )),
            r => r,
        }
    } else {
        conn.transaction(|conn| {
            diesel::update(metas::table.filter(metas::id.eq(meta_id)))
                .set(match meta_edit {
                    MetaEditField::Path(..) => unreachable!("path edit is handled above"),
                    MetaEditField::Icon(new_icon) => dbm::EditMeta {
                        icon: Some(new_icon),
                        ..Default::default()
                    },
                    MetaEditField::Permissions(new_perms) => dbm::EditMeta {
                        permissions: Some(new_perms),
                        ..Default::default()
                    },
                    MetaEditField::DesktopPosX(new_pos) => dbm::EditMeta {
                        desktop_pos_x: Some(new_pos),
                        ..Default::default()
                    },
                    MetaEditField::DesktopPosY(new_pos) => dbm::EditMeta {
                        desktop_pos_y: Some(new_pos),
                        ..Default::default()
                    },
                })
                .execute(conn)?;

            update_meta_edited_field(conn, meta_id)?;

            Ok(Ok(()))
        })
    }
}

#[derive(Clone)]
pub enum FileEditField {
    Name(String),
    Type(String),
    Data(String),
    Meta(MetaEditField),
}

impl std::fmt::Debug for FileEditField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Name(s) => f.debug_tuple("Name").field(s).finish(),
            Self::Type(s) => f.debug_tuple("Type").field(s).finish(),
            Self::Data(_) => f.debug_tuple("Data").finish_non_exhaustive(),
            Self::Meta(m) => f.debug_tuple("Meta").field(m).finish(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum FolderEditField {
    Name(String),
    Meta(MetaEditField),
}

#[derive(Clone)]
pub enum MetaEditField {
    Path(Path),
    Icon(String),
    Permissions(String),
    DesktopPosX(i64),
    DesktopPosY(i64),
}

impl std::fmt::Debug for MetaEditField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Path(s) => f.debug_tuple("Path").field(s).finish(),
            Self::Icon(_) => f.debug_tuple("Icon").finish_non_exhaustive(),
            Self::Permissions(s) => f.debug_tuple("Permissions").field(s).finish(),
            Self::DesktopPosX(n) => f.debug_tuple("DesktopPosX").field(n).finish(),
            Self::DesktopPosY(n) => f.debug_tuple("DesktopPosY").field(n).finish(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum ItemEditError {
    ItemDoesNotExist,
    NewParentDoesNotExist,
    NewParentNotFolder,
    NewParentPathBreaksOut,
}

#[tracing::instrument(skip(conn))]
pub fn delete_item(
    conn: &mut SqliteConnection,
    username: &str,
    id: uuid::Uuid,
) -> DbRes<Result<(), ItemDeleteError>> {
    info!("deleting an item");

    if !users::ensure_user(conn, username)? {
        info!("user didn't exist, shortcutting");

        return Ok(Err(ItemDeleteError::ItemNotFound));
    }

    conn.transaction::<_, DbError, _>(|conn| {
        let (meta_id, parent_id) = {
            debug!("trying to delete as a file");

            let mut meta_and_parent_id = diesel::delete(
                files::table
                    .filter(files::owner.eq(username))
                    .filter(files::id.eq(SqlUuid(id))),
            )
            .returning((files::meta_id, files::parent))
            .get_result::<(i64, Option<SqlUuid>)>(conn)
            .optional()?;

            if meta_and_parent_id.is_none() {
                debug!("trying to delete as a folder");

                meta_and_parent_id = diesel::delete(
                    folders::table
                        .filter(folders::owner.eq(username))
                        .filter(folders::id.eq(SqlUuid(id))),
                )
                .returning((folders::meta_id, folders::parent))
                .get_result::<(i64, Option<SqlUuid>)>(conn)
                .optional()?;
            }

            if meta_and_parent_id.is_none() {
                return Ok(Err(ItemDeleteError::ItemNotFound));
            }

            match meta_and_parent_id {
                Some(id) => id,
                None => return Ok(Err(ItemDeleteError::ItemNotFound)),
            }
        };

        debug!("deleting associated meta");

        diesel::delete(metas::table.filter(metas::id.eq(meta_id))).execute(conn)?;

        if let Some(parent_id) = parent_id {
            update_parent_folder_remove(conn, parent_id.0, id)?;
        }

        Ok(Ok(()))
    })
}

pub enum ItemDeleteError {
    ItemNotFound,
}

pub struct FsBundle {
    pub folders: Vec<Folder>,
    pub files: Vec<File>,
}

#[derive(Debug, Clone)]
pub struct Folder {
    pub id: uuid::Uuid,
    pub name: FolderName,
    pub meta: Meta,
    pub items: Vec<uuid::Uuid>,
}

impl From<(dbm::Folder, dbm::Meta)> for Folder {
    fn from((f, m): (dbm::Folder, dbm::Meta)) -> Self {
        Self {
            id: f.id.0,
            name: FolderName::new(f.name).expect("db should have only valid name"),
            meta: m.into(),
            items: f.items.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct File {
    pub id: uuid::Uuid,
    pub name: FileName,
    pub meta: Meta,
    pub data: String,
}

impl From<(dbm::File, dbm::Meta)> for File {
    fn from((f, m): (dbm::File, dbm::Meta)) -> Self {
        Self {
            id: f.id.0,
            name: FileName::new(f.name, f.type_).expect("db should have only valid name"),
            meta: m.into(),
            data: f.data,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Meta {
    pub path: Path,
    pub icon: String,
    pub created: u64,
    pub edited: u64,
    pub permissions: String,
    pub desktop_pos_x: i64,
    pub desktop_pos_y: i64,
}

impl From<dbm::Meta> for Meta {
    fn from(m: dbm::Meta) -> Self {
        Self {
            path: m.path.0,
            icon: m.icon,
            created: (m.created * 1000.0) as _,
            edited: (m.edited * 1000.0) as _,
            permissions: m.permissions,
            desktop_pos_x: m.desktop_pos_x,
            desktop_pos_y: m.desktop_pos_y,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ItemKind {
    Folder,
    File,
}
