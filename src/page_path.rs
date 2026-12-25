use {
    crate::*,
    lazy_regex::regex_captures,
    std::{
        fmt,
        path::{
            Path,
            PathBuf,
        },
        str::FromStr,
    },
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PagePath {
    pub dir: Vec<String>,
    pub stem: String,
}

impl PagePath {
    pub fn from_path_file(
        path: &str,
        stem: &str,
    ) -> Self {
        let mut dir: Vec<String> = path
            .split('/')
            .filter(|part| !part.is_empty())
            .map(std::borrow::ToOwned::to_owned)
            .collect();
        let stem = if stem.is_empty() {
            if let Some(s) = dir.pop() {
                s
            } else {
                "index".to_owned()
            }
        } else {
            stem.to_owned()
        };
        Self { dir, stem }
    }
    /// Given a relative link (path and stem), return the new `PagePath`
    /// obtained by following that link from this `PagePath`.
    ///
    /// If there are too many ".." parts in the path, Some of those will be ignored
    /// (we don't go above the root).
    pub fn follow_relative_link(
        &self,
        path: &str,
        mut stem: &str,
    ) -> Self {
        let mut dir = self.dir.clone();
        if self.stem != "index" {
            dir.push(self.stem.clone());
        }
        let t_dir = path.split('/').filter(|part| !part.is_empty());
        for token in t_dir {
            if token == ".." {
                if dir.pop().is_none() {
                    warn!("relative link goes above root: ignoring extra ..");
                }
            } else if token != "." {
                dir.push(token.to_owned());
            }
        }
        if stem.is_empty() {
            stem = "index";
        }
        Self {
            dir,
            stem: stem.to_owned(),
        }
    }
    /// Resolves a link found in this page.
    ///
    /// Returns `None` when the link isn't internal or needs an expansion.
    pub fn resolve_link(
        &self,
        src: &str,
    ) -> Option<ResolvedLink> {
        if src.starts_with("--") {
            return None;
        }
        // links to an anchor of the same page
        if src.starts_with('#') {
            return Some(ResolvedLink {
                url: src.to_owned(),
                target: LinkTarget::new(self.clone(), src),
            });
        }
        // absolute links, made relative to the current page
        if let Some((_, path, file, _ext, hash)) =
            regex_captures!(r"^/([\w\-/]+/)*([\w\-/]*?)(\.md)?/?(#.*)?$", src)
        {
            let file = if file == "index" { "" } else { file };
            let root = "../".repeat(self.depth());
            return Some(ResolvedLink {
                url: format!("{root}{path}{file}{hash}"),
                target: LinkTarget::new(Self::from_path_file(path, file), hash),
            });
        }
        // links to a parent, without file name
        if let Some((_, path, hash)) = regex_captures!(r"^((?:\.\./)*\.\./?)(#.*)?$", src) {
            let dir = self.follow_relative_link(path, "").dir;
            return Some(ResolvedLink {
                url: src.to_owned(),
                target: LinkTarget::new(Self::from_path_file(&dir.join("/"), ""), hash),
            });
        }
        // relative links
        if let Some((_, path, file, _ext, hash)) =
            regex_captures!(r"^((?:\.\./|[\w\-/]+/)*)([\w\-/]+?)(\.md)?/?(#.*)?$", src)
        {
            let page_path = self.follow_relative_link(path, file);
            let file = if file == "index" { "" } else { file };
            return Some(ResolvedLink {
                url: format!("{path}{file}{hash}"),
                target: LinkTarget::new(page_path, hash),
            });
        }
        None
    }
    pub fn depth(&self) -> usize {
        if self.stem == "index" {
            self.dir.len()
        } else {
            1 + self.dir.len()
        }
    }
    /// Returns the other path having the same URL: `a` for `a/index`,
    /// and `a/index` for `a`. The root index has none.
    pub fn url_twin(&self) -> Option<Self> {
        let mut dir = self.dir.clone();
        let stem = if self.stem == "index" {
            dir.pop()?
        } else {
            dir.push(self.stem.clone());
            "index".to_owned()
        };
        Some(Self { dir, stem })
    }
    pub fn to_path_buf(
        &self,
        parent: &Path,
        ext: Option<&str>,
    ) -> PathBuf {
        let mut path = parent.to_owned();
        for d in &self.dir {
            path.push(d);
        }
        let file_name = match ext {
            Some(e) => format!("{}.{}", self.stem, e),
            None => self.stem.clone(),
        };
        path.push(file_name);
        path
    }
    pub fn md_path_buf(
        &self,
        parent: &Path,
    ) -> PathBuf {
        let mut path = parent.to_owned();
        for d in &self.dir {
            path.push(d);
        }
        path.push(format!("{}.md", self.stem));
        path
    }
    pub fn html_path_buf(
        &self,
        parent: &Path,
    ) -> PathBuf {
        let mut path = parent.to_owned();
        for d in &self.dir {
            path.push(d);
        }
        if self.stem != "index" {
            path.push(&self.stem);
        }
        path.push("index.html");
        path
    }
    pub fn is_root_index(&self) -> bool {
        self.dir.is_empty() && self.stem == "index"
    }
    pub fn to_absolute_url(
        &self,
        base_url: &str,
    ) -> String {
        let mut url = base_url.to_owned();
        if !url.ends_with('/') {
            url.push('/');
        }
        for d in &self.dir {
            url.push_str(d);
            url.push('/');
        }
        if self.stem != "index" {
            url.push_str(&self.stem);
            url.push('/');
        }
        url
    }
    /// Returns a relative link from this `PagePath` to another `PagePath`
    pub fn link_to(
        &self,
        other: &PagePath,
    ) -> String {
        let mut path = String::new();
        for _ in 0..self.depth() {
            path.push_str("../");
        }
        for d in &other.dir {
            path.push_str(d);
            path.push('/');
        }
        if other.stem != "index" {
            path.push_str(&other.stem);
            path.push('/');
        }
        path
    }
}

impl FromStr for PagePath {
    type Err = DdError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let Some((_, dir, stem)) = regex_captures!(r"^((?:[\w-]+/)*)([\w-]+)(?:\.md)?$", s,) else {
            return Err(DdError::InvalidPagePath { path: s.to_owned() });
        };
        let dir = dir
            .trim_end_matches('/')
            .split('/')
            .filter(|part| !part.is_empty())
            .map(std::borrow::ToOwned::to_owned)
            .collect();
        let stem = stem.to_owned();
        Ok(Self { dir, stem })
    }
}

impl fmt::Display for PagePath {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        for d in &self.dir {
            write!(f, "{}/", d)?;
        }
        write!(f, "{}", self.stem)
    }
}

impl serde::Serialize for PagePath {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}
impl<'de> serde::Deserialize<'de> for PagePath {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}
