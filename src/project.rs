use {
    crate::*,
    lazy_regex::regex_captures,
    rustc_hash::FxHashMap,
    std::{
        borrow::Cow,
        fs,
        io::Write,
        path::{
            Path,
            PathBuf,
        },
    },
    termimad::crossterm::style::Stylize,
};

#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;

/// A ddoc project, with its configuration, pages, and
/// location which allows building it.
pub struct Project {
    pub root: PathBuf,
    pub src_path: PathBuf,
    pub build_path: PathBuf,
    pub config: Config,
    modules: Vec<Module>,
    pub pages: FxHashMap<PagePath, Page>,
}

impl Project {
    /// Given the path to a ddoc project root,
    /// load its configuration and pages into a `Project` struct.
    pub fn load(path: &Path) -> DdResult<Self> {
        let mut project = Self {
            root: path.to_owned(),
            config: Default::default(),
            modules: Default::default(),
            pages: Default::default(),
            src_path: path.join("src"),
            build_path: path.join("site"),
        };
        project.load_content()?;
        Ok(project)
    }

    /// List the files and directories that should be watched for changes to
    /// trigger a partial or total rebuild of the project.
    pub fn watch_targets(&self) -> Vec<WatchTarget> {
        let mut targets = Vec::new();
        for module in &self.modules {
            module.add_watch_targets(&mut targets);
        }
        targets
    }

    pub fn plugin_names(&self) -> impl Iterator<Item = &str> {
        self.modules
            .iter()
            .map(|m| m.name.as_str())
            .filter(|name| !name.is_empty())
    }

    /// Load or reload everything, keeping only the root path
    fn load_content(&mut self) -> DdResult<()> {
        // clean
        self.modules = Vec::new();
        self.pages.clear();

        // load all modules, including the main
        let main_module = Module::load("", &self.root)?;
        let mut config = main_module
            .config
            .clone()
            .ok_or(DdError::ConfigNotFound)?
            .take_entity();
        let active_plugins = config.active_plugins.clone();
        self.modules.push(main_module);
        for name in &active_plugins {
            let plugin_root = self.root.join("plugins").join(name);
            if !plugin_root.exists() {
                eprintln!(
                    "{}: plugin '{}' not found at expected path {:?}",
                    "error".red().bold(),
                    name.to_string().red(),
                    plugin_root,
                );
                if plugin_is_known(name) {
                    eprintln!(
                        " Plugin '{}' is known, but not found in the project.\n You can initialize it with {}?",
                        name.to_string().yellow(),
                        format!("ddoc --init-plugin {}", name).green().bold(),
                    );
                }
                continue;
            }
            let plugin_module = Module::load(name, &plugin_root)?;
            if let Some(plugin_config) = &plugin_module.config {
                config.merge(plugin_config.as_ref());
            }
            // TODO merge plugin config into main config
            self.modules.push(plugin_module);
        }

        // fix and apply config
        compat::fix_old_config(&mut config);
        config.site_map.add_pages(self);

        // store it
        self.config = config;
        self.report_url_conflicts();
        Ok(())
    }

    /// Fills the 'site' directory with the generated HTML files and static files
    ///
    /// Don't do any prealable cleaning, call `clean_build_dir` first if needed.
    pub fn build(&mut self) -> DdResult<()> {
        for module in &self.modules {
            module.copy_all_statics_into(&self.build_path)?;
        }
        before_0_16::write_special_js_files_if_needed(&self.config, self)?;
        let page_paths: Vec<PagePath> = self.pages.keys().cloned().collect();
        for page_path in &page_paths {
            self.build_page(page_path)?;
        }
        self.report_broken_links(None);
        Ok(())
    }
    pub fn add_js_to_build(
        &self,
        filename: &str,
        bytes: &[u8],
    ) -> DdResult<()> {
        let js_path = self.build_path.join("js").join(filename);
        if !js_path.exists() {
            if let Some(parent) = js_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&js_path, bytes)?;
        }
        Ok(())
    }
    /// Try to update the project. Return true when some real work was done.
    ///
    /// #Errors
    /// Doesn't return error on user/data problems. A missing file, or
    /// an invalid config file will only trigger printed messages, not errors.
    pub fn update(
        &mut self,
        change: FileChange,
        base_url: &str, // for informing the user on the link to look at
    ) -> DdResult<bool> {
        eprintln!("Received change: {:?}", change);
        match change {
            FileChange::Other => {
                self.reload_and_rebuild(base_url)?;
                return Ok(true);
            }
            FileChange::Removal(touched_path) => {
                // we care only if it's a CSS or JS file (header may have changed)
                if let Ok(rel_path) = touched_path.strip_prefix(&self.src_path) {
                    if rel_path.starts_with("css/") || rel_path.starts_with("js/") {
                        self.reload_and_rebuild(base_url)?;
                        return Ok(true);
                    }
                }
            }
            FileChange::Write(touched_path) => {
                // partial update for /src/img/ files and /src/*.md files
                if let Ok(rel_path) = touched_path.strip_prefix(&self.src_path) {
                    let ext = rel_path.extension().and_then(|s| s.to_str());
                    if ext == Some("md") {
                        let Some(page_path) = self.page_path_of(&touched_path).cloned() else {
                            return Ok(false); // might be a readme, etc.
                        };
                        info!("Modified page {:?}", page_path);
                        let url = page_path.to_absolute_url(base_url);
                        eprintln!("Modified {}", url.yellow());
                        self.build_page(&page_path)?;
                        self.report_broken_links(Some(&page_path));
                        return Ok(true);
                    }
                    if let Ok(rel_img) = rel_path.strip_prefix("img/") {
                        info!("Deployed image {rel_img:?}");
                        eprintln!("Deployed image {}", rel_img.to_string_lossy().yellow());
                        let dst_path = self.build_path.join("img").join(rel_img);
                        if let Some(parent) = dst_path.parent() {
                            fs::create_dir_all(parent)?;
                        }
                        fs::copy(&touched_path, &dst_path)?;
                        return Ok(true);
                    }
                }
                // If the change is related to the config file, a JS or CSS file,
                // then we have to do a full rebuild (all headers may have changed).
                // For JS & CSS we could do it only if the file is new or renamed,
                //  but for now we do a full rebuild).
                self.reload_and_rebuild(base_url)?;
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn reload_and_rebuild(
        &mut self,
        base_url: &str, // for informing the user on the link to look at
    ) -> DdResult<()> {
        info!("full rebuild");
        eprintln!("Full rebuild of {}", base_url.yellow());
        match self.load_content() {
            Ok(()) => {
                self.build()?;
            }
            Err(DdError::ConfigNotFound) => eprintln!(
                "{}: could not read updated config file at {:?}, keeping the old one.",
                "warning".yellow().bold(),
                self.root.join(CONFIG_FILE_NAME),
            ),
            Err(e) => eprintln!(
                "{}: failed to reload the project: {e}",
                "error".red().bold()
            ),
        }
        Ok(())
    }
    /// remove the 'build' directory and its content
    pub fn clean_build_dir(&self) -> DdResult<()> {
        if self.build_path.exists() {
            fs::remove_dir_all(&self.build_path).map_err(|e| {
                if e.kind() == std::io::ErrorKind::DirectoryNotEmpty {
                    DdError::BuildDirBusy {
                        path: self.build_path.clone(),
                    }
                } else {
                    e.into()
                }
            })?;
        }
        Ok(())
    }
    pub fn load_and_build(path: &Path) -> DdResult<()> {
        let mut project = Self::load(path)?;
        project.build()?;
        Ok(())
    }
    /// If the provided path corresponds to a page in the project,
    /// return its `PagePath`, else return `None`.
    pub fn page_path_of(
        &self,
        path: &Path,
    ) -> Option<&PagePath> {
        for (page_path, page) in &self.pages {
            if page.md_file_path == path {
                return Some(page_path);
            }
        }
        None
    }
    pub fn list_js(&self) -> DdResult<Vec<StaticEntry>> {
        let mut entries = Vec::new();
        for module in &self.modules {
            module.list_js(&mut entries)?;
        }
        Ok(entries)
    }
    pub fn list_css(&self) -> DdResult<Vec<StaticEntry>> {
        let mut entries = Vec::new();
        for module in &self.modules {
            module.list_css(&mut entries)?;
        }
        Ok(entries)
    }

    pub fn copy_static(
        &self,
        dir: &str,
    ) -> DdResult<()> {
        let static_src = self.src_path.join(dir);
        if !static_src.exists() {
            return Ok(());
        }
        let static_dst = self.build_path.join(dir);
        copy_normal_recursive(&static_src, &static_dst)?;
        Ok(())
    }
    /// Write the HTML file of a page, and update its `built` description.
    ///
    /// When the markdown file can't be read, the last successful build is kept.
    pub fn build_page(
        &mut self,
        page_path: &PagePath,
    ) -> DdResult<()> {
        let page = self
            .pages
            .get(page_path)
            .ok_or_else(|| DdError::internal(format!("Page not found: {:?}", page_path)))?;
        let mut html = String::new();
        let Some(built) = page.write_html(&mut html, self)? else {
            return Ok(());
        };
        let html_path = page_path.html_path_buf(&self.build_path);
        if let Some(parent) = html_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if html_path.exists() {
            fs::remove_file(&html_path)?;
        }
        let mut file = fs::File::create(&html_path)?;
        file.write_all(html.as_bytes())?;
        if let Some(page) = self.pages.get_mut(page_path) {
            page.built = Some(built);
        }
        Ok(())
    }
    /// Lists the internal links leading to a missing page or anchor,
    /// according to the last build of every page.
    ///
    /// With a `changed` page, only the links from or to this page are listed.
    ///
    /// A broken link of the configuration is listed once, for the first page
    /// in which it's broken.
    pub fn broken_links(
        &self,
        changed: Option<&PagePath>,
    ) -> Vec<BrokenLink> {
        let leads_to_changed = |target: &LinkTarget| {
            changed.is_none_or(|changed| {
                self.page_at_url_of(&target.page_path)
                    .is_some_and(|page| page.page_path == *changed)
            })
        };
        let mut body_anchors = Anchors::default();
        let mut body_hrefs: Vec<String> = Vec::new();
        self.config
            .body
            .visit(&mut |element| match &element.content {
                ElementContent::DomLeaf {
                    raw_html,
                    attributes,
                    ..
                } => {
                    if let Some(id) = attributes.get("id").and_then(|id| id.as_str()) {
                        body_anchors.insert(id);
                    }
                    if let Some(raw_html) = raw_html {
                        body_anchors.insert_from_html(raw_html);
                    }
                }
                ElementContent::Link(link) => {
                    if let Some(href) = &link.href
                        && !body_hrefs.contains(href)
                    {
                        body_hrefs.push(href.clone());
                    }
                }
                ElementContent::Menu(menu) => {
                    if menu.hamburger_checkbox {
                        body_anchors.insert(NAV_TOGGLE_ID);
                    }
                }
                ElementContent::DomTree { .. }
                | ElementContent::Toc(_)
                | ElementContent::Main
                | ElementContent::PageTitle => {}
            });
        let mut page_paths = Vec::new();
        self.config.site_map.add_page_paths(&mut page_paths);

        let mut broken_links = Vec::new();
        for href in body_hrefs {
            let broken = page_paths.iter().find_map(|&page_path| {
                let link = page_path.resolve_link(&href)?;
                if !leads_to_changed(&link.target) {
                    return None;
                }
                let cause = self.check_link_target(&link.target, &body_anchors)?;
                Some((page_path, cause))
            });
            if let Some((page_path, cause)) = broken {
                broken_links.push(BrokenLink {
                    href,
                    origin: LinkOrigin::Config {
                        page_path: page_path.clone(),
                    },
                    cause,
                });
            }
        }
        for page in page_paths.iter().filter_map(|&p| self.pages.get(p)) {
            let Some(built) = &page.built else {
                continue;
            };
            let file = page
                .md_file_path
                .strip_prefix(&self.root)
                .unwrap_or(&page.md_file_path);
            for link in &built.links {
                if changed != Some(&page.page_path) && !leads_to_changed(&link.target) {
                    continue;
                }
                if let Some(cause) = self.check_link_target(&link.target, &body_anchors) {
                    broken_links.push(BrokenLink {
                        href: link.href.clone(),
                        origin: LinkOrigin::Markdown {
                            file: file.to_owned(),
                            line: link.line,
                        },
                        cause,
                    });
                }
            }
        }
        broken_links
    }
    /// Returns the page served at the URL of the given path, which may
    /// be written `a` for the page `a/index`, or the opposite
    fn page_at_url_of(
        &self,
        page_path: &PagePath,
    ) -> Option<&Page> {
        self.pages
            .get(page_path)
            .or_else(|| self.pages.get(&page_path.url_twin()?))
    }
    /// Lists the `a/index` pages having the same URL as an `a` page
    fn url_conflicts(&self) -> Vec<&PagePath> {
        let mut page_paths = Vec::new();
        self.config.site_map.add_page_paths(&mut page_paths);
        page_paths.retain(|page_path| {
            page_path.stem == "index"
                && page_path
                    .url_twin()
                    .is_some_and(|twin| self.pages.contains_key(&twin))
        });
        page_paths
    }
    fn report_url_conflicts(&self) {
        for page_path in self.url_conflicts() {
            let dir = page_path.dir.join("/");
            eprintln!(
                "{}: {} and {} have the same URL, only one of them will be served",
                "error".red().bold(),
                format!("{dir}.md").yellow(),
                format!("{dir}/index.md").yellow(),
            );
        }
    }
    /// Returns the reason why the target can't be reached, if any
    fn check_link_target(
        &self,
        target: &LinkTarget,
        body_anchors: &Anchors,
    ) -> Option<BrokenLinkCause> {
        let Some(page) = self.page_at_url_of(&target.page_path) else {
            let is_static_file = target
                .page_path
                .to_path_buf(&self.build_path, None)
                .is_file();
            return (!is_static_file).then_some(BrokenLinkCause::MissingPage);
        };
        let anchor = target.anchor.as_ref()?;
        let built = page.built.as_ref()?;
        // browsers accept #top in all pages
        let found = anchor.eq_ignore_ascii_case("top")
            || built.anchors.contains(anchor)
            || body_anchors.contains(anchor);
        (!found).then_some(BrokenLinkCause::MissingAnchor)
    }
    fn report_broken_links(
        &self,
        changed: Option<&PagePath>,
    ) {
        for link in self.broken_links(changed) {
            let origin = match &link.origin {
                LinkOrigin::Markdown { file, line } => format!("{}:{line}", file.display()),
                LinkOrigin::Config { page_path } => format!("body config, in page {page_path},"),
            };
            let cause = match link.cause {
                BrokenLinkCause::MissingPage => "page not found",
                BrokenLinkCause::MissingAnchor => "anchor not found",
            };
            eprintln!(
                "{}: {} contains a broken link: {} ({cause})",
                "warning".yellow().bold(),
                origin.yellow(),
                link.href.red(),
            );
        }
    }
    pub fn check_img_path(
        &self,
        mut img_path: &str, // a relative path like "img/xyz.png",
        page_path: &PagePath,
    ) {
        // We tolerate leading ../ in img paths, as long as they don't go
        // beyond the project src root.
        // They're useless, but may seem natural to some users.
        for _ in 0..page_path.depth() {
            if img_path.starts_with("../") {
                img_path = &img_path[3..];
            }
        }
        let path = self.build_path.join(img_path);
        if !path.exists() {
            eprintln!(
                "{}: {} contains a broken img src: {}",
                "error".red().bold(),
                page_path.to_string().yellow(),
                img_path.to_string().red(),
            );
        }
    }
    pub fn img_url(
        &self,
        src: &str,
        page_path: &PagePath,
    ) -> String {
        let mut src = src;
        // conf var expansions
        let conf_var_value;
        if let Some(var_name) = src.strip_prefix("--") {
            if let Some(var_value) = self.config.var(var_name) {
                conf_var_value = var_value;
                src = &conf_var_value;
            }
        }
        // filtering to change only relative links to /img files
        if let Some((_, before, path)) = regex_captures!(r"^(\.\./)*(img/.*)$", &src) {
            self.check_img_path(src, page_path);
            let depth = page_path.depth();
            if depth == 0 && before.is_empty() {
                return src.to_string(); // no rewriting needed, it's already correct
            }
            let mut url = String::new();
            for _ in 0..depth {
                url.push_str("../");
            }
            url.push_str(path);
            return url;
        }
        src.to_string()
    }
    pub fn load_file(
        &self,
        path: &str,
    ) -> DdResult<Option<String>> {
        let file_path = self.build_path.join(path);
        if !file_path.exists() {
            return Ok(None);
        }
        let content = fs::read_to_string(file_path)?;
        Ok(Some(content))
    }
    /// Check if the given `PagePath` exists in the project,
    /// write an error if it does not.
    pub fn check_page_path(
        &self,
        page_path: &PagePath,
    ) {
        if !self.pages.contains_key(page_path) {
            eprintln!("Error: link to non-existing page: {:?}", page_path);
        }
    }

    pub fn previous_page(
        &self,
        current_page: &PagePath,
    ) -> Option<&Page> {
        self.config
            .site_map
            .previous(current_page)
            .and_then(|p| self.pages.get(p))
    }
    pub fn next_page(
        &self,
        current_page: &PagePath,
    ) -> Option<&Page> {
        self.config
            .site_map
            .next(current_page)
            .and_then(|p| self.pages.get(p))
    }

    /// Return the modified link URL.
    /// return `None` when no expansion is possible, which should
    /// lead to the container being skipped.
    pub fn rewrite_link_url(
        &self,
        src: &str,
        page_path: &PagePath,
    ) -> Option<String> {
        if let Some(var_name) = src.strip_prefix("--") {
            // conf var expansions, they have priority as they may overload
            // dynamic expansions
            if let Some(var_value) = self.config.var(var_name) {
                return Some(var_value);
            }
            // dynamic expansions
            if var_name == "previous" {
                return self
                    .config
                    .site_map
                    .previous(page_path)
                    .map(|dst_page_path| page_path.link_to(dst_page_path));
            }
            if var_name == "next" {
                return self
                    .config
                    .site_map
                    .next(page_path)
                    .map(|dst_page_path| page_path.link_to(dst_page_path));
            }
            if let Some(value) = before_0_16::expand_special_var(var_name, &self.config) {
                return Some(value);
            }
            return None; // this way the container might be skipped
        }
        // FIXME rewrite absolute internal links coming from var expansions,
        // which may be in the form /path/to/page or /path/to/page.md
        // (this my require refactor to always return a string)

        page_path.resolve_link(src).map(|link| link.url)
    }
    /// Return a modified link URL if it needs to be rewritten.
    ///
    /// If the src is an expansion and cannot be resolved,
    /// return the src unchanged.
    pub fn link_url<'s>(
        &self,
        src: &'s str,
        page_path: &PagePath,
    ) -> Cow<'s, str> {
        match self.rewrite_link_url(src, page_path) {
            Some(new_url) => Cow::Owned(new_url),
            None => Cow::Borrowed(src),
        }
    }
    pub fn static_url(
        &self,
        filename: &str,
        page_path: &PagePath,
    ) -> String {
        let depth = page_path.depth();
        let mut url = String::new();
        for _ in 0..depth {
            url.push_str("../");
        }
        url.push_str(filename);
        url
    }
}
