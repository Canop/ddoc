use {
    crate::*,
    lazy_regex::regex_captures_iter,
    percent_encoding::percent_decode_str,
    rustc_hash::FxHashSet,
    std::path::PathBuf,
};

/// What is known of a page once its HTML has been generated
#[derive(Debug, Default)]
pub struct BuiltPage {
    pub anchors: Anchors,
    /// The internal links of the markdown
    pub links: Vec<PageLink>,
}

/// A link to a page of the site, as found in a markdown file
#[derive(Debug)]
pub struct PageLink {
    /// The link as written by the user
    pub href: String,
    /// Line number in the markdown file, starting at 1
    pub line: usize,
    pub target: LinkTarget,
}

/// The place an internal link leads to, which may not exist
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkTarget {
    pub page_path: PagePath,
    pub anchor: Option<String>,
}

/// An internal link resolved from the page containing it
#[derive(Debug)]
pub struct ResolvedLink {
    /// The URL to write in the HTML of the page
    pub url: String,
    pub target: LinkTarget,
}

/// The names which can be used as fragment in a link
#[derive(Debug, Default)]
pub struct Anchors(FxHashSet<String>);

#[derive(Debug, PartialEq, Eq)]
pub struct BrokenLink {
    pub href: String,
    pub origin: LinkOrigin,
    pub cause: BrokenLinkCause,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LinkOrigin {
    Markdown {
        /// Path relative to the project root
        file: PathBuf,
        line: usize,
    },
    /// The body element of the configuration. The link may be broken
    /// in other pages too.
    Config { page_path: PagePath },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrokenLinkCause {
    MissingPage,
    MissingAnchor,
}

impl LinkTarget {
    /// Builds a target from a page and an optional `#fragment`
    pub fn new(
        page_path: PagePath,
        hash: &str,
    ) -> Self {
        let anchor = hash
            .strip_prefix('#')
            // a text fragment (`:~:text=`) may follow the anchor
            .and_then(|fragment| fragment.split(":~:").next())
            .filter(|anchor| !anchor.is_empty());
        Self {
            page_path,
            anchor: anchor.map(str::to_owned),
        }
    }
}

impl Anchors {
    pub fn insert<S: Into<String>>(
        &mut self,
        anchor: S,
    ) {
        self.0.insert(anchor.into());
    }
    /// Adds the values of the `id` and `name` attributes
    pub fn insert_from_html(
        &mut self,
        html: &str,
    ) {
        let attributes = regex_captures_iter!(
            r#"(?:^|\s)(?:id|name)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))"#i,
            html,
        );
        for captures in attributes {
            let value = captures.iter().skip(1).flatten().next();
            if let Some(value) = value {
                self.insert(value.as_str());
            }
        }
    }
    /// Tells whether a browser would find the anchor, which may be percent-encoded
    pub fn contains(
        &self,
        anchor: &str,
    ) -> bool {
        self.0.contains(anchor)
            || percent_decode_str(anchor)
                .decode_utf8()
                .is_ok_and(|decoded| self.0.contains(decoded.as_ref()))
    }
}
