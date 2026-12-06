//! Error messages are markdown, rendered with termimad by [`DdError::report`]

use {
    crate::*,
    std::{
        io::{
            self,
            Write,
        },
        path::PathBuf,
        process::ExitCode,
    },
    termimad::{
        CompoundStyle,
        MadSkin,
        crossterm::style::{
            Attribute,
            Color,
        },
    },
};

#[derive(thiserror::Error, Debug)]
// Note: the error messages are markdown, rendered with termimad by [`DdError::report`]
pub enum DdError {
    #[error("Absolute paths are not supported: `{}`", .path.display())]
    AbsolutePath { path: PathBuf },
    #[error(
        "**Error:** Can't empty the site directory `{}`: files were added during the removal.",
        .path.display()
    )]
    BuildDirBusy { path: PathBuf },
    #[error("Config file not found")]
    ConfigNotFound,
    #[error(
        "**Error:** This site requires ddoc version `{required}` or newer (current version is `{DDOC_VERSION}`)"
    )]
    DdocTooOld { required: String },
    #[error("Invalid config")]
    InvalidConfig,
    #[error("Fmt Error: {0}")]
    Fmt(#[from] std::fmt::Error),
    #[error("Hjson Error: {0}")]
    Hjson(#[from] deser_hjson::Error),
    #[error("**Cannot initialize ddoc project:**\n{0}")]
    InitNotPossible(String),
    #[error("Internal error: {0}")]
    Internal(String),
    #[error("Invalid page path: `{path}`")]
    InvalidPagePath { path: String },
    #[error("IO Error: {0}")]
    Io(#[from] io::Error),
    #[error("JSON Error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{}", no_config_message(.subproject.as_deref()))]
    NoConfig { subproject: Option<PathBuf> },
    #[error("Path `{}` is not a directory.\nPlease check that the path is correct.", .path.display())]
    NotADirectory { path: PathBuf },
    #[error(
        "Error accessing path `{}`.\nPlease check that the path is correct and that you have the necessary permissions.",
        .path.display()
    )]
    PathNotAccessible { path: PathBuf },
    #[error(
        "Path `{}` does not exist.\nUse `ddoc --init` to initialize a new ddoc project at this location.",
        .path.display()
    )]
    PathNotFound { path: PathBuf },
    #[error("**Error:** No plugin named `{name}` found")]
    PluginNotFound { name: String },
    #[error(
        "**Error:** Directory `{}` does not exist.\nPlease check that the project exists and is valid.",
        .path.display()
    )]
    PluginsDirNotFound { path: PathBuf },
    #[error("Plugin not in site: `{name}`")]
    PluginMissing { name: String },
    #[error("Failed to read `{}`: {error}", .path.display())]
    Read { path: PathBuf, error: io::Error },
    #[error("Server error: {0}")]
    Server(String),
    #[error("TOML Error: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("Unsupported file format: `{}`", .0.display())]
    UnsupportedFileFormat(PathBuf),
    #[error("Invalid UTF-8: {0}")]
    Utf8(#[from] std::str::Utf8Error),
}

pub type DdResult<T> = Result<T, DdError>;

fn no_config_message(subproject: Option<&std::path::Path>) -> String {
    match subproject {
        Some(subdir) => {
            let name = subdir
                .file_name()
                .map_or("that dir".to_string(), |s| s.to_string_lossy().to_string());
            format!(
                "**No ddoc.hjson found in current directory**\n\
                But `{}` looks like a ddoc project\n\
                So maybe do `cd {name}` then run ddoc there?",
                subdir.display(),
            )
        }
        None => "**No ddoc.hjson found**\nYou can initialize ddoc with `ddoc --init`".to_string(),
    }
}

impl DdError {
    pub fn internal<S: Into<String>>(msg: S) -> Self {
        DdError::Internal(msg.into())
    }
    /// Whether the error comes from writing to a closed pipe
    pub fn is_broken_pipe(&self) -> bool {
        matches!(self, Self::Io(e) if e.kind() == io::ErrorKind::BrokenPipe)
    }
    /// Print the error on stderr (unless it's a broken pipe)
    /// and return the matching exit code
    pub fn report(&self) -> ExitCode {
        if self.is_broken_pipe() {
            return ExitCode::from(141);
        }
        let skin = MadSkin {
            bold: CompoundStyle::new(Some(Color::Red), None, Attribute::Bold.into()),
            inline_code: CompoundStyle::with_fg(Color::Yellow),
            ..Default::default()
        };
        let mut stderr = io::stderr();
        for line in self.to_string().lines() {
            let _ = writeln!(stderr, "{}", skin.inline(line));
        }
        ExitCode::FAILURE
    }
}
