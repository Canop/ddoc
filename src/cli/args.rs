use {
    crate::*,
    clap::{
        CommandFactory,
        Parser,
    },
    std::{
        io::{
            self,
            Write,
        },
        path::{
            Path,
            PathBuf,
        },
    },
};

static INTRO: &str = "
ddoc is a markdown based static site generator.

Documentation at https://dystroy.org/ddoc

";

/// Launch arguments
#[derive(Debug, Parser)]
#[command(
    author,
    about,
    version,
    disable_version_flag = true,
    disable_help_flag = true
)]
pub struct Args {
    /// Print help information
    #[arg(long)]
    pub help: bool,

    /// Print the version
    #[arg(long)]
    pub version: bool,

    /// Initialize a ddoc project in the specified directory
    #[arg(long)]
    pub init: bool,

    /// Gives the list of known plugins, which can then be reset with `--reset-plugin`
    #[arg(long)]
    pub list_plugins: bool,

    /// Init or update the specified plugin in the project
    /// (will ask for confirmation if the plugin already exists in the project)
    #[arg(long)]
    pub init_plugin: Option<String>,

    /// Serve files (for local development)
    #[arg(long)]
    pub serve: bool,

    /// Port to use when serving files (default: 8004)
    #[arg(long)]
    pub port: Option<u16>,

    pub path: Option<PathBuf>,
}

impl Args {
    pub fn write_help(
        &self,
        w: &mut impl Write,
    ) -> io::Result<()> {
        let printer = clap_help::Printer::new(Args::command())
            .with("introduction", INTRO)
            .with("options", clap_help::TEMPLATE_OPTIONS_MERGED_VALUE)
            .without("author");
        printer.write_help(w)
    }
    /// Return a verified path to a ddoc project (which may not
    /// exist yet if the --init flag is set)
    pub fn project_path(&self) -> DdResult<PathBuf> {
        let project_path = self.path.as_deref().unwrap_or(Path::new("."));
        if !project_path.exists() {
            if self.init {
                // If the path doesn't exist but the user wants to initialize
                // a project there, we will create it later
                return Ok(project_path.to_owned());
            }
            return Err(DdError::PathNotFound {
                path: project_path.to_owned(),
            });
        }
        if !project_path.is_dir() {
            return Err(DdError::NotADirectory {
                path: project_path.to_owned(),
            });
        }
        project_path
            .canonicalize()
            .map_err(|_| DdError::PathNotAccessible {
                path: project_path.to_owned(),
            })
    }
}
