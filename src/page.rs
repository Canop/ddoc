use {
    crate::*,
    std::{
        fs,
        path::PathBuf,
    },
    termimad::crossterm::style::Stylize,
};

pub struct Page {
    pub title: String,
    pub page_path: PagePath,
    pub md_file_path: PathBuf,
    /// Describes the HTML file written by the last successful build
    pub built: Option<BuiltPage>,
}

impl Page {
    pub fn new(
        title: String,
        page_path: PagePath,
        md_file_path: PathBuf,
    ) -> Self {
        Self {
            title,
            page_path,
            md_file_path,
            built: None,
        }
    }

    /// Write the full HTML for this page into the given `html` String
    /// and return its description, or `None` when the markdown file could
    /// not be read
    ///
    /// # Errors
    /// Return `DdError` variants on write errors, not on project config/data errors
    pub fn write_html(
        &self,
        html: &mut String,
        project: &Project,
    ) -> DdResult<Option<BuiltPage>> {
        let Ok(md) = fs::read_to_string(&self.md_file_path) else {
            eprintln!(
                "{} {} could not be read, skipping.",
                "ERROR:".red().bold(),
                self.md_file_path.to_string_lossy().yellow()
            );
            return Ok(None);
        };
        let page_writer = PageWriter::new(self, project, &md)?;
        page_writer.write_html(html)?;
        Ok(Some(page_writer.built))
    }
}
