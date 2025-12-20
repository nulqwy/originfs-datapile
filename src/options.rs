use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

pub const DEFAULT_CONFIG_PATH: &str = "config.toml"; // WARN keep up-to-date with respective help message in options

#[derive(Debug, Clone, gumdrop::Options)]
pub struct Options {
    #[options(help = "print the help message (this)")]
    pub help: bool,

    #[options(
        meta = "PATH",
        help = "path to the used config file (default: config.toml)"
    )]
    config: Option<PathBuf>,

    #[options(
        no_short,
        help = "create default config at the path if it's not found (default: set if path is default)"
    )]
    create_default_config: bool,
}

impl Options {
    pub fn parse_or_exit() -> Self {
        <Self as gumdrop::Options>::parse_args_default_or_exit()
    }

    pub fn config(&self) -> &Path {
        self.config
            .as_deref()
            .unwrap_or_else(|| <_ as AsRef<OsStr>>::as_ref(DEFAULT_CONFIG_PATH).as_ref())
    }

    pub fn create_default_config(&self) -> bool {
        self.config.is_none() || self.create_default_config
    }
}
