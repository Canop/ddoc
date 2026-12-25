mod args;

pub use args::*;

use {
    crate::*,
    clap::Parser,
    std::io::Write,
    termimad::crossterm::style::Stylize,
};

/// Run the ddoc command line application
///
/// # Errors
/// Return an error when the site can't be built or served
/// (use [`DdError::report`] to display it)
pub fn run() -> DdResult<()> {
    init_cli_log!();
    let args: Args = Args::parse();
    info!("args: {:#?}", &args);
    let mut out = std::io::stdout();

    if args.help {
        args.write_help(&mut out)?;
        return Ok(());
    }

    if args.version {
        writeln!(out, "ddoc {}", env!("CARGO_PKG_VERSION"))?;
        return Ok(());
    }

    let project_path = args.project_path()?;

    if args.init {
        return init_ddoc_project(&project_path);
    }

    if let Some(plugin_name) = args.init_plugin {
        let plugin = EmbeddedPlugin::get(&plugin_name)
            .ok_or(DdError::PluginNotFound { name: plugin_name })?;
        plugin.init(&project_path)?;
        return Ok(());
    }

    let project_res = Project::load(&project_path);
    let project_opt = project_res.as_ref().ok();

    if args.list_plugins {
        EmbeddedPlugin::write_list(&mut out, project_opt)?;
        return Ok(());
    }

    let mut project = match project_res {
        // A frequent error is to run ddoc in a super directory
        // of a ddoc project, so we check for that
        Err(DdError::ConfigNotFound) => Err(DdError::NoConfig {
            subproject: project_subdirectory(&project_path),
        }),
        res => res,
    }?;

    // Before everything else, we check the site doesn't require a newer ddoc version
    if let Some(required_version) = &project.config.ddoc_version {
        if version::is_current_version_older_than(required_version) {
            return Err(DdError::DdocTooOld {
                required: required_version.clone(),
            });
        }
    }

    // On launch, we clean the build directory to avoid stale files
    // (and prevent users from thinking they should edit files there)
    project.clean_build_dir()?;
    project.build()?;
    eprintln!(
        "Site built in {}",
        project.build_path.to_string_lossy().yellow()
    );

    if args.serve {
        let port = args.port.unwrap_or(8004);
        let server = Server::new(project.build_path.clone(), port)?;
        eprintln!(
            "Serving {} at {}",
            project.config.title().yellow().bold(),
            server.base_url().green().bold(),
        );

        // we watch for changes and rebuild automatically on a background thread
        let _watcher = match rebuild_on_change(project, server.base_url().to_string()) {
            Ok(w) => {
                info!(
                    "Watching for changes in {}",
                    project_path.to_string_lossy().yellow()
                );
                Some(w)
            }
            Err(e) => {
                eprintln!(
                    "{} {}",
                    "Warning: could not start file watcher:".yellow().bold(),
                    e,
                );
                // we still serve even if the watcher could not be started
                None
            }
        };

        server.run()?;
    }

    Ok(())
}
