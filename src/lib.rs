//!
//! **ddoc** is a markdown based static site generator.
//!
//! **Complete documentation at [https://dystroy.org/ddoc](https://dystroy.org/ddoc)**
//!
//! ## Usage overview
//!
//! Create a directory, then move to it
//!
//! ```bash
//! mkdir website & cd website
//! ```
//!
//! Initialize the site:
//!
//! ```bash
//! ddoc --init
//! ```
//!
//! This creates:
//!
//! - a `.gitignore` file, which eases inclusion of your site in a git managed project
//! - a `ddoc.hjson` file, holding the basic properties and navigation
//! - a `src` folder, for your markdown files, CSS style sheets and images
//! - a `plugins` folder, with default plugins
//!
//! To build your site, run
//!
//! ```bash
//! ddoc
//! ```
//!
//! This updates a `site` directory, whose content can be sent to your server.
//!
//! To test it locally, run
//!
//! ```bash
//! ddoc --serve
//! ```
//!
//! Then have a look at the [documentation](https://dystroy.org/ddoc/setup/) to improve your site.
//!

mod built_page;
mod cli;
mod compat;
mod config;
mod error;
mod files;
mod html;
mod init;
mod module;
mod page;
mod page_path;
#[cfg(test)]
mod page_path_tests;
mod page_writer;
mod project;
mod resources;
mod server;
mod sourced;
mod statics;
mod version;
mod watcher;

pub use {
    built_page::*,
    cli::*,
    compat::*,
    config::*,
    error::*,
    files::*,
    html::*,
    init::*,
    module::*,
    page::*,
    page_path::*,
    page_writer::*,
    project::*,
    resources::*,
    server::*,
    sourced::*,
    statics::*,
    version::*,
    watcher::*,
};

#[macro_use]
extern crate cli_log;
