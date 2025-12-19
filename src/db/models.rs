use diesel::{Insertable, Queryable, Selectable, prelude::AsChangeset};

use crate::fs;

use super::types::{SqlPath, SqlUuid, SqlUuidVec};

#[derive(Insertable)]
#[diesel(table_name = super::schema::users)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
pub struct NewUser<'s> {
    pub username: &'s str,
}

#[derive(Queryable, Selectable, Insertable)]
#[diesel(table_name = super::schema::folders)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
pub struct Folder {
    pub id: SqlUuid,
    pub owner: String,
    pub parent: Option<SqlUuid>,
    pub name: String,
    pub meta_id: i64,
    pub items: SqlUuidVec,
}

#[derive(Debug, Clone, Default, AsChangeset)]
#[diesel(table_name = super::schema::folders)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
pub struct EditFolder {
    pub parent: Option<Option<SqlUuid>>,
    pub name: Option<String>,
}

pub struct IntermediateFolder {
    pub owner: String,
    pub folder: fs::Folder,
    pub name: fs::FolderName,
    pub parent: Option<uuid::Uuid>,
    pub meta_id: i64,
}

impl From<IntermediateFolder> for Folder {
    fn from(
        IntermediateFolder {
            owner,
            folder,
            name,
            parent,
            meta_id,
        }: IntermediateFolder,
    ) -> Self {
        Self {
            id: folder.id.into(),
            owner,
            parent: parent.map(|p| p.into()),
            name: name.name().to_owned(),
            meta_id,
            items: folder.items.into(),
        }
    }
}

#[derive(Queryable, Selectable, Insertable)]
#[diesel(table_name = super::schema::files)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
pub struct File {
    pub id: SqlUuid,
    pub owner: String,
    pub parent: Option<SqlUuid>,
    pub name: String,
    pub type_: String,
    pub meta_id: i64,
    pub data: String,
}

#[derive(Debug, Clone, Default, AsChangeset)]
#[diesel(table_name = super::schema::files)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
pub struct EditFile {
    pub name: Option<String>,
    pub type_: Option<String>,
    pub data: Option<String>,
}

pub struct IntermediateFile {
    pub owner: String,
    pub file: fs::File,
    pub name: fs::FileName,
    pub parent: Option<uuid::Uuid>,
    pub meta_id: i64,
}

impl From<IntermediateFile> for File {
    fn from(
        IntermediateFile {
            owner,
            file,
            name,
            parent,
            meta_id,
        }: IntermediateFile,
    ) -> Self {
        Self {
            id: file.id.into(),
            owner,
            parent: parent.map(|p| p.into()),
            name: name.name().to_owned(),
            type_: name.extention().to_owned(),
            meta_id,
            data: file.data,
        }
    }
}

#[derive(Queryable, Selectable)]
#[diesel(table_name = super::schema::metas)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
pub struct Meta {
    pub path: SqlPath,
    pub id: i64,
    pub icon: String,
    pub created: f64,
    pub edited: f64,
    pub permissions: String,
    pub desktop_pos_x: i64,
    pub desktop_pos_y: i64,
}

#[derive(Debug, Clone, Default, AsChangeset)]
#[diesel(table_name = super::schema::metas)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
pub struct EditMeta {
    pub icon: Option<String>,
    pub permissions: Option<String>,
    pub desktop_pos_x: Option<i64>,
    pub desktop_pos_y: Option<i64>,
}

#[derive(Insertable)]
#[diesel(table_name = super::schema::metas)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
pub struct NewMeta {
    pub path: SqlPath,
    pub icon: String,
    pub created: f64,
    pub edited: f64,
    pub permissions: String,
    pub desktop_pos_x: i64,
    pub desktop_pos_y: i64,
}

impl From<(fs::Meta, fs::path::Path)> for NewMeta {
    fn from((m, p): (fs::Meta, fs::path::Path)) -> Self {
        Self {
            path: p.into(),
            icon: m.icon,
            created: m.created as f64 / 1000.0,
            edited: m.edited as f64 / 1000.0,
            permissions: m.permissions,
            desktop_pos_x: m.desktop_pos_x,
            desktop_pos_y: m.desktop_pos_y,
        }
    }
}
