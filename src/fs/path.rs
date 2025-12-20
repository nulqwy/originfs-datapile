use std::{fmt, str::FromStr};

use either::Either;
use serde::{Deserialize, Serialize, de::Visitor};

pub const PATH_SEPARATOR: char = '/';
pub const EXTENTION_SEPARATOR: char = '.';
pub const FOLDER_EXTENTION: &str = "folder";
pub const PARENT_FOLDER: &str = "..";
pub const CURRENT_FOLDER: &str = ".";

#[derive(Clone, Default)]
pub struct Path {
    comps: Vec<PathComponent>,
    file: Option<FileName>,
}

#[derive(Debug, Clone)]
pub enum PathComponent {
    Parent,
    Current,
    Child(FolderName),
}

impl Path {
    pub fn normalise(self) -> Option<Self> {
        let mut normalised = Vec::new();

        for comp in self.comps.into_iter() {
            match comp {
                PathComponent::Parent => {
                    let succ = normalised.pop().is_some();

                    if !succ {
                        return None;
                    }
                }
                PathComponent::Current => {}
                PathComponent::Child(folder) => {
                    normalised.push(PathComponent::Child(folder.normalise()))
                }
            }
        }

        Some(Self {
            comps: normalised,
            file: self.file.map(|f| f.normalise()),
        })
    }

    pub fn is_normal_partial(&self) -> bool {
        self.comps
            .iter()
            .all(|c| matches!(c, PathComponent::Child(_)))
    }

    pub fn is_normal(&self) -> bool {
        self.comps.iter().all(|comp| match comp {
            PathComponent::Child(folder) => folder.is_normal(),
            _ => false,
        }) && self.file.as_ref().is_none_or(|file| file.is_normal())
    }

    pub fn is_empty(&self) -> bool {
        self.comps.is_empty() && self.file.is_none()
    }

    pub fn comps_except_last(&self) -> &[PathComponent] {
        if self.file.is_some() {
            &self.comps
        } else {
            &self.comps[..self.comps.len() - 1]
        }
    }

    pub fn last(&self) -> Option<Either<&FileName, &PathComponent>> {
        if let Some(file) = self.file.as_ref() {
            Some(Either::Left(file))
        } else if let Some(path_comp) = self.comps.last() {
            Some(Either::Right(path_comp))
        } else {
            None
        }
    }
}

impl FromStr for Path {
    type Err = PathParseError;

    fn from_str(mut s: &str) -> Result<Self, Self::Err> {
        if s.is_empty() {
            return Ok(Default::default());
        }

        if let Some(ss) = s.strip_prefix(PATH_SEPARATOR) {
            s = ss;
        }

        let mut comps = Vec::new();
        let mut file = None;
        for comp in s.split(PATH_SEPARATOR) {
            if file.is_some() {
                return Err(PathParseError::ComponentsAfterFile);
            }

            match comp {
                CURRENT_FOLDER => comps.push(PathComponent::Current),
                PARENT_FOLDER => comps.push(PathComponent::Parent),
                file_s if comp.contains(EXTENTION_SEPARATOR) => {
                    file = Some(file_s.parse().map_err(PathParseError::InvalidName)?);
                }
                folder_s => {
                    comps.push(PathComponent::Child(
                        folder_s.parse().map_err(PathParseError::InvalidName)?,
                    ));
                }
            }
        }

        Ok(Self { comps, file })
    }
}

impl fmt::Debug for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{self}\"")
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, comp) in self.comps.iter().enumerate() {
            if i != 0 {
                write!(f, "{PATH_SEPARATOR}")?;
            }

            write!(f, "{comp}")?;
        }

        if let Some(file) = self.file.as_ref() {
            write!(f, "{file}")?;
        }

        Ok(())
    }
}

impl Serialize for Path {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.to_string().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Path {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct PathVisitor;

        impl<'de> Visitor<'de> for PathVisitor {
            type Value = Path;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                write!(f, "OriginPath-like string")
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                v.parse().map_err(|err| E::custom(err))
            }
        }

        deserializer.deserialize_str(PathVisitor)
    }
}

impl fmt::Display for PathComponent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parent => write!(f, "{PARENT_FOLDER}"),
            Self::Current => write!(f, "{CURRENT_FOLDER}"),
            Self::Child(folder) => write!(f, "{folder}"),
        }
    }
}

#[derive(Debug, Clone)]
pub enum PathParseError {
    InvalidName(NameParseError),
    ComponentsAfterFile,
}

impl fmt::Display for PathParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName(err) => write!(f, "a component has malformed name: {err}"),
            Self::ComponentsAfterFile => {
                write!(f, "components cannot follow after the file component")
            }
        }
    }
}

#[derive(Clone)]
pub struct FileName {
    name: String,
    extention: String,
}

impl FileName {
    pub fn new(name: String, extention: String) -> Result<Self, NameParseError> {
        if name.is_empty() || extention.is_empty() {
            return Err(NameParseError::HasEmptyPart);
        }

        if extention.contains(EXTENTION_SEPARATOR) || extention == FOLDER_EXTENTION {
            return Err(NameParseError::ExtentionNotCompatible);
        }

        if name.contains(PATH_SEPARATOR) || extention.contains(PATH_SEPARATOR) {
            return Err(NameParseError::ContainsPathSep);
        }

        if name.trim() != name || extention.trim() != extention {
            return Err(NameParseError::HasSurroundingWhitespace);
        }

        Ok(Self { name, extention })
    }

    pub fn into_inner(self) -> (String, String) {
        (self.name, self.extention)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn extention(&self) -> &str {
        &self.extention
    }

    pub fn extention_with_dot(&self) -> String {
        format!("{}{}", EXTENTION_SEPARATOR, &self.extention)
    }

    pub fn normalise(mut self) -> Self {
        if self.name.is_ascii() {
            self.name.make_ascii_lowercase();
        } else {
            self.name = self.name.to_lowercase();
        }

        if self.extention.is_ascii() {
            self.extention.make_ascii_lowercase();
        } else {
            self.extention = self.extention.to_lowercase();
        }

        self
    }

    pub fn is_normal(&self) -> bool {
        self.name.chars().all(|c| !c.is_uppercase())
            && self.extention.chars().all(|c| !c.is_uppercase())
    }
}

impl FromStr for FileName {
    type Err = NameParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let Some((name, extention)) = s.rsplit_once(EXTENTION_SEPARATOR) else {
            return Err(NameParseError::HasEmptyPart);
        };

        Self::new(name.to_owned(), extention.to_owned())
    }
}

impl fmt::Debug for FileName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{self}\"")
    }
}

impl fmt::Display for FileName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{}{}",
            &self.name, EXTENTION_SEPARATOR, &self.extention,
        )
    }
}

impl Serialize for FileName {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.to_string().serialize(serializer)
    }
}

#[derive(Debug, Clone)]
pub enum NameParseError {
    HasEmptyPart,
    ContainsPathSep,
    ExtentionNotCompatible,
    HasSurroundingWhitespace,
}

impl fmt::Display for NameParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HasEmptyPart => write!(f, "item name lacks name itself or extention"),
            Self::ContainsPathSep => {
                write!(f, "item names cannot have path separators within them")
            }
            Self::ExtentionNotCompatible => write!(
                f,
                "item names has (or not) an extention incompatible the item kind's name"
            ),
            Self::HasSurroundingWhitespace => {
                write!(f, "item names cannot have whitespace around their parts")
            }
        }
    }
}

#[derive(Clone)]
pub struct FolderName {
    name: String,
}

impl FolderName {
    pub fn new(name: String) -> Result<Self, NameParseError> {
        if name.is_empty() {
            return Err(NameParseError::HasEmptyPart);
        }

        if name.contains(EXTENTION_SEPARATOR) {
            return Err(NameParseError::ExtentionNotCompatible);
        }

        if name.contains(PATH_SEPARATOR) {
            return Err(NameParseError::ContainsPathSep);
        }

        if name.trim() != name {
            return Err(NameParseError::HasSurroundingWhitespace);
        }

        Ok(Self { name })
    }

    pub fn into_inner(self) -> String {
        self.name
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn normalise(mut self) -> Self {
        if self.name.is_ascii() {
            self.name.make_ascii_lowercase();
        } else {
            self.name = self.name.to_lowercase();
        }

        self
    }

    pub fn is_normal(&self) -> bool {
        self.name.chars().all(|c| !c.is_uppercase())
    }
}

impl FromStr for FolderName {
    type Err = NameParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s.to_owned())
    }
}

impl fmt::Debug for FolderName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{self}\"")
    }
}

impl fmt::Display for FolderName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", &self.name)
    }
}

impl Serialize for FolderName {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.to_string().serialize(serializer)
    }
}

// #[derive(Debug, Clone)]
// pub enum ItemName {
//     File(FileName),
//     Folder(FolderName),
// }

// impl FromStr for ItemName {
//     type Err = NameParseError;

//     fn from_str(s: &str) -> Result<Self, Self::Err> {
//         Ok(if s.contains(EXTENTION_SEPARATOR) {
//             Self::File(s.parse()?)
//         } else {
//             Self::Folder(s.parse()?)
//         })
//     }
// }
