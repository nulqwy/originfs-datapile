use either::Either;
use serde::{Deserialize, Serialize, ser::SerializeSeq};
use serde_tuple::Deserialize_tuple;

use crate::fs::{
    File, FileEditField, FileName, Folder, FolderEditField, FolderName, FsBundle, ItemAddResult,
    Meta, MetaEditField, Path,
};

// WARN when changing, make sure to update FsItem::FIELD_COUNT and impl Serialize of FsState accordingly!!!!!! also update if necessary update_fs handler in src/app/update.rs
#[derive(Debug, Clone, Deserialize_tuple)]
pub(super) struct FsItem {
    #[serde(rename = "type")]
    pub type_: String,
    pub name: String,
    pub location: Path,
    #[serde(with = "either::serde_untagged")]
    pub data: Either<String, Vec<uuid::Uuid>>,
    #[serde(with = "either::serde_untagged")]
    pub _padding_1: Either<(), i64>, // docs say it should be null... yet origin sends int
    pub desktop_pos_x: i64,
    pub desktop_pos_y: i64,
    #[serde(with = "either::serde_untagged")]
    pub _padding_2: Either<(), i64>,
    pub created: u64,
    pub edited: u64,
    pub icon: String,
    pub size: usize,
    pub permissions: String,
    pub uuid: uuid::Uuid,
}

impl FsItem {
    pub(super) const FIELD_COUNT: usize = 14;
    pub(super) const FOLDER_TYPE: &str = ".folder";
}

impl From<File> for FsItem {
    fn from(f: File) -> Self {
        let size = f.data.len();

        Self {
            type_: f.name.extention_with_dot(),
            name: f.name.name().to_owned(),
            location: f.meta.path,
            data: Either::Left(f.data),
            _padding_1: Either::Left(()),
            desktop_pos_x: f.meta.desktop_pos_x,
            desktop_pos_y: f.meta.desktop_pos_y,
            _padding_2: Either::Left(()),
            created: f.meta.created,
            edited: f.meta.edited,
            icon: f.meta.icon,
            size,
            permissions: f.meta.permissions,
            uuid: f.id,
        }
    }
}

impl From<Folder> for FsItem {
    fn from(f: Folder) -> Self {
        let size = f.items.len();

        Self {
            type_: Self::FOLDER_TYPE.to_owned(),
            name: f.name.name().to_owned(),
            location: f.meta.path,
            data: Either::Right(f.items),
            _padding_1: Either::Left(()),
            desktop_pos_x: f.meta.desktop_pos_x,
            desktop_pos_y: f.meta.desktop_pos_y,
            _padding_2: Either::Left(()),
            created: f.meta.created,
            edited: f.meta.edited,
            icon: f.meta.icon,
            size,
            permissions: f.meta.permissions,
            uuid: f.id,
        }
    }
}

impl TryFrom<FsItem> for File {
    type Error = (FsItem, FsItemInterpretationError);

    fn try_from(item: FsItem) -> Result<Self, Self::Error> {
        if item.type_ == FsItem::FOLDER_TYPE {
            return Err((item, FsItemInterpretationError::WrongType));
        }

        let Some(extention) = item
            .type_
            .strip_prefix(crate::fs::path::EXTENTION_SEPARATOR)
        else {
            return Err((item, FsItemInterpretationError::WrongType));
        };

        let Either::Left(data) = item.data else {
            return Err((item, FsItemInterpretationError::WrongData));
        };

        Ok(Self {
            id: item.uuid,
            name: FileName::new(item.name, extention.to_owned())
                .expect("there should be enough validation already"),
            meta: Meta {
                path: item.location,
                icon: item.icon,
                created: item.created,
                edited: item.edited,
                permissions: item.permissions,
                desktop_pos_x: item.desktop_pos_x,
                desktop_pos_y: item.desktop_pos_y,
            },
            data,
        })
    }
}

impl TryFrom<FsItem> for Folder {
    type Error = (FsItem, FsItemInterpretationError);

    fn try_from(item: FsItem) -> Result<Self, Self::Error> {
        if item.type_ != FsItem::FOLDER_TYPE {
            return Err((item, FsItemInterpretationError::WrongType));
        }

        let Either::Right(items) = item.data else {
            return Err((item, FsItemInterpretationError::WrongData));
        };

        Ok(Self {
            id: item.uuid,
            name: FolderName::new(item.name).expect("there should have been enough validation"),
            meta: Meta {
                path: item.location,
                icon: item.icon,
                created: item.created,
                edited: item.edited,
                permissions: item.permissions,
                desktop_pos_x: item.desktop_pos_x,
                desktop_pos_y: item.desktop_pos_y,
            },
            items,
        })
    }
}

pub(super) enum FsItemInterpretationError {
    WrongType,
    WrongData,
}

#[derive(Debug, Clone)]
pub(super) struct FsState {
    items: Vec<FsItem>,
}

impl Serialize for FsState {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut seq = serializer.serialize_seq(Some(self.items.len() * FsItem::FIELD_COUNT))?;

        for item in &self.items {
            seq.serialize_element(&item.type_)?;
            seq.serialize_element(&item.name)?;
            seq.serialize_element(&item.location)?;
            match &item.data {
                Either::Left(file_data) => seq.serialize_element(file_data)?,
                Either::Right(folder_data) => seq.serialize_element(folder_data)?,
            }
            seq.serialize_element(&())?; // padding 1
            seq.serialize_element(&item.desktop_pos_x)?;
            seq.serialize_element(&item.desktop_pos_y)?;
            seq.serialize_element(&())?; // padding 2
            seq.serialize_element(&item.created)?;
            seq.serialize_element(&item.edited)?;
            seq.serialize_element(&item.icon)?;
            seq.serialize_element(&item.size)?;
            seq.serialize_element(&item.permissions)?;
            seq.serialize_element(&item.uuid)?;
        }

        seq.end()
    }
}

impl From<FsBundle> for FsState {
    fn from(b: FsBundle) -> Self {
        Self {
            items: [
                b.folders.into_iter().map(<_>::from).collect::<Vec<_>>(),
                b.files.into_iter().map(<_>::from).collect(),
            ]
            .concat(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "command")]
pub(super) enum FsUpdateRequest {
    #[serde(rename = "UUIDa")]
    Add {
        #[serde(rename = "uuid")]
        _uuid: uuid::Uuid,
        dta: Box<FsItem>,
    },
    #[serde(rename = "UUIDr")]
    Replace {
        uuid: uuid::Uuid,
        idx: usize,
        dta: NewReplacedData,
    },
    #[serde(rename = "UUIDd")]
    Delete { uuid: uuid::Uuid },
}

impl TryFrom<(usize, NewReplacedData)> for FileEditField {
    type Error = ();

    fn try_from((i, value): (usize, NewReplacedData)) -> Result<Self, Self::Error> {
        match i {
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
            i @ (3 | 6 | 7 | 11 | 13) => Ok(FileEditField::Meta(<_>::try_from((i, value))?)),
            _ => Err(()),
        }
    }
}

impl TryFrom<(usize, NewReplacedData)> for FolderEditField {
    type Error = ();

    fn try_from((i, value): (usize, NewReplacedData)) -> Result<Self, Self::Error> {
        match i {
            2 => {
                if let NewReplacedData::Str(value) = value {
                    Ok(FolderEditField::Name(value))
                } else {
                    Err(())
                }
            }
            i @ (3 | 6 | 7 | 11 | 13) => Ok(FolderEditField::Meta(<_>::try_from((i, value))?)),
            _ => Err(()),
        }
    }
}

impl TryFrom<(usize, NewReplacedData)> for MetaEditField {
    type Error = ();

    fn try_from((i, value): (usize, NewReplacedData)) -> Result<Self, Self::Error> {
        match i {
            3 => {
                if let NewReplacedData::Str(value) = value {
                    Ok(Self::Path(value.parse().map_err(|_| ())?))
                } else {
                    Err(())?
                }
            }
            6 => {
                if let NewReplacedData::Int(value) = value {
                    Ok(Self::DesktopPosX(value))
                } else {
                    Err(())?
                }
            }
            7 => {
                if let NewReplacedData::Int(value) = value {
                    Ok(Self::DesktopPosY(value))
                } else {
                    Err(())?
                }
            }
            11 => {
                if let NewReplacedData::Str(value) = value {
                    Ok(Self::Icon(value))
                } else {
                    Err(())?
                }
            }
            13 => {
                if let NewReplacedData::Str(value) = value {
                    Ok(Self::Permissions(value))
                } else {
                    Err(())?
                }
            }
            _ => Err(())?,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub(super) enum NewReplacedData {
    Int(i64),
    Str(String),
    #[allow(dead_code)]
    Uuids(Vec<uuid::Uuid>),
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct FsUpdateResponse {
    pub details: Vec<FsUpdateDetails>,
    pub message: String,
    pub operations_completed: usize,
    pub operations_failed: usize,
    pub status: FsUpdateStatus,
    pub user: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum FsUpdateStatus {
    Success,
    PartialSuccess,
    Error,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "operation")]
#[serde(rename_all = "lowercase")]
pub(super) enum FsUpdateDetails {
    Add(FsAddDetails),
    Replace(FsReplaceDetails),
    Delete(FsDeleteDetails),
}

impl FsUpdateDetails {
    pub(super) fn status(&self) -> FsOperationStatus {
        match self {
            Self::Add(FsAddDetails { status, .. }) => *status,
            Self::Replace(FsReplaceDetails { status, .. }) => *status,
            Self::Delete(FsDeleteDetails { status, .. }) => *status,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct FsAddDetails {
    pub uuid: uuid::Uuid,
    #[serde(with = "either::serde_untagged")]
    pub actual_name: Either<FileName, FolderName>,
    pub actual_path: Path,
    pub status: FsOperationStatus,
}

impl From<ItemAddResult> for FsAddDetails {
    fn from(res: ItemAddResult) -> Self {
        Self {
            uuid: res.id,
            actual_name: res.unique_name,
            actual_path: res.resolved_path,
            status: FsOperationStatus::Success,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct FsReplaceDetails {
    pub uuid: uuid::Uuid,
    pub chunk_index: usize,
    pub status: FsOperationStatus,
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct FsDeleteDetails {
    pub uuid: uuid::Uuid,
    pub status: FsOperationStatus,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum FsOperationStatus {
    Success,
    Failed,
}
