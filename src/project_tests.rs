use super::*;

fn empty_project() -> Project {
    Project {
        root: PathBuf::new(),
        src_path: PathBuf::new(),
        build_path: PathBuf::new(),
        config: Config::default(),
        modules: Vec::new(),
        pages: FxHashMap::default(),
    }
}

/// Checks the URL written in the page `from` for the link `src`
#[track_caller]
fn check_link(
    from: &str,
    src: &str,
    expected: &str,
) {
    let from: PagePath = from.parse().unwrap();
    let url = empty_project().rewrite_link_url(src, &from);
    assert_eq!(url.as_deref(), Some(expected));
}

#[test]
fn relative_links_keep_their_whole_path() {
    check_link("one", "../two", "../two");
    check_link("one", "../a/two.md#part", "../a/two#part");
    check_link("a/two", "../../one", "../../one");
    check_link("a/two", "../../a/b/deep.md", "../../a/b/deep");
    check_link("index", "a/b/deep/", "a/b/deep");
    check_link("one", "../a/index.md", "../a/");
}

#[test]
fn absolute_links_are_relative_to_the_page() {
    check_link("index", "/a/two", "a/two");
    check_link("one", "/a/b/deep.md#part", "../a/b/deep#part");
    check_link("a/two", "/one", "../../one");
    check_link("one", "/a/index.md#part", "../a/#part");
    check_link("a/index", "/one", "../one");
    check_link("one", "/reindex.md#part", "../reindex#part");
}

/// Builds a project in memory. Pages without content are not built.
fn project_with_pages(
    config: &str,
    contents: &[(&str, &str)],
) -> Project {
    let mut project = empty_project();
    let config: Config = deser_hjson::from_str(config).unwrap();
    config.site_map.add_pages(&mut project);
    project.config = config;
    for (page_path, md) in contents {
        set_content(&mut project, page_path, md);
    }
    project
}

fn set_content(
    project: &mut Project,
    page_path: &str,
    md: &str,
) {
    let page_path: PagePath = page_path.parse().unwrap();
    let page = &project.pages[&page_path];
    let built = PageWriter::new(page, project, md).unwrap().built;
    project.pages.get_mut(&page_path).unwrap().built = Some(built);
}

#[track_caller]
fn check_broken(
    project: &Project,
    expected: &[&str],
) {
    check_broken_after_change(project, None, expected);
}

/// Checks the broken links listed after a change of the given page
#[track_caller]
fn check_broken_after_change(
    project: &Project,
    changed: Option<&str>,
    expected: &[&str],
) {
    let changed: Option<PagePath> = changed.map(|page_path| page_path.parse().unwrap());
    let broken: Vec<String> = project
        .broken_links(changed.as_ref())
        .into_iter()
        .map(|link| {
            let origin = match link.origin {
                LinkOrigin::Markdown { file, line } => format!("{}:{line}", file.display()),
                LinkOrigin::Config { page_path } => format!("config@{page_path}"),
            };
            format!("{origin} {} {:?}", link.href, link.cause)
        })
        .collect();
    assert_eq!(broken, expected);
}

const SITE_MAP: &str = "site-map: { Home: \"index.md\", One: \"one.md\", Two: \"a/two.md\" }";

#[test]
fn valid_links_are_not_reported() {
    let one = r##"
# One
## Café crème
## Explicit {#custom}
<a id=raw></a> <a name="named"></a>

text[^note]

[^note]: foot

[a](#café-crème) [b](#caf%C3%A9-cr%C3%A8me) [c](#custom) [d](#raw) [e](#named) [f](#note)
[g](#top) [h](#) [i](..) [j](../#home) [k](../a/two#two) [l](/a/two.md#two) [m](/)
[n](https://dystroy.org/nope#nope) [o](mailto:a@b.c) [p](--nope) [q](../img/x.png)
"##;
    let two = "# Two\n[a](../..#home) [b](../../one#custom)";
    let project = project_with_pages(
        SITE_MAP,
        &[
            ("index", "# Home\n[a](one#custom)"),
            ("one", one),
            ("a/two", two),
        ],
    );
    check_broken(&project, &[]);
}

#[test]
fn broken_links_are_reported_with_their_line() {
    let one = "# One\n\n[a](#nope)\n[b](../a/two#nope)\n\n[c](../missing#x) [d](../#nope)";
    let project = project_with_pages(
        SITE_MAP,
        &[
            ("index", "# Home"),
            ("one", one),
            ("a/two", "[a](/missing)"),
        ],
    );
    check_broken(
        &project,
        &[
            "one.md:3 #nope MissingAnchor",
            "one.md:4 ../a/two#nope MissingAnchor",
            "one.md:6 ../missing#x MissingPage",
            "one.md:6 ../#nope MissingAnchor",
            "a/two.md:1 /missing MissingPage",
        ],
    );
}

#[test]
fn updating_one_page_updates_the_links_of_both_ends() {
    let mut project = project_with_pages(
        SITE_MAP,
        &[("index", "[a](one#old)"), ("one", "# Old"), ("a/two", "")],
    );
    check_broken(&project, &[]);
    set_content(&mut project, "one", "# New");
    check_broken(&project, &["index.md:1 one#old MissingAnchor"]);
    set_content(&mut project, "index", "[a](one#new)");
    check_broken(&project, &[]);
}

#[test]
fn anchors_of_pages_not_built_are_not_checked() {
    let project = project_with_pages(SITE_MAP, &[("index", "[a](one#any)")]);
    check_broken(&project, &[]);
}

#[test]
fn config_links_are_reported_once() {
    let config = r##"
        site-map: { Home: "index.md", One: "one.md" }
        body: {
            header: {
                ddoc-link.a: { label: "a", href: "/one#nope" }
                ddoc-link.b: { label: "b", href: "/one#one" }
                ddoc-link.c: { label: "c", href: "--previous" }
                ddoc-link.d: { label: "d", href: "#foot" }
            }
            div.foot: { id: "foot", text: "x" }
        }
    "##;
    let project = project_with_pages(config, &[("index", "[a](#foot)"), ("one", "# One")]);
    check_broken(&project, &["config@index /one#nope MissingAnchor"]);
}

#[test]
fn only_links_from_or_to_the_changed_page_are_listed() {
    let config = r##"
        site-map: { Home: "index.md", One: "one.md", Sec: "sec/index.md" }
        body: {
            ddoc-link.a: { label: "a", href: "#main" }
            ddoc-link.b: { label: "b", href: "/one#nope" }
        }
    "##;
    let project = project_with_pages(
        config,
        &[
            ("index", "[a](/sec/#nope) [b](missing)"),
            ("one", "[a](/sec#nope) [b](/#nope)"),
            ("sec/index", "[a](/missing)"),
        ],
    );
    check_broken_after_change(
        &project,
        Some("sec/index"),
        &[
            "config@sec/index #main MissingAnchor",
            "index.md:1 /sec/#nope MissingAnchor",
            "one.md:1 /sec#nope MissingAnchor",
            "sec/index.md:1 /missing MissingPage",
        ],
    );
    check_broken_after_change(
        &project,
        Some("one"),
        &[
            "config@one #main MissingAnchor",
            "config@index /one#nope MissingAnchor",
            "one.md:1 /sec#nope MissingAnchor",
            "one.md:1 /#nope MissingAnchor",
        ],
    );
}

#[test]
fn unreadable_page_keeps_its_last_build() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("src")).unwrap();
    let mut project = empty_project();
    project.build_path = root.join("site");
    let page_path: PagePath = "one".parse().unwrap();
    let md_path = root.join("src/one.md");
    let page = Page::new("One".to_string(), page_path.clone(), md_path.clone());
    project.pages.insert(page_path.clone(), page);
    let html_path = page_path.html_path_buf(&project.build_path);

    project.build_page(&page_path).unwrap();
    assert!(!html_path.exists());
    assert!(project.pages[&page_path].built.is_none());

    fs::write(&md_path, "# Title").unwrap();
    project.build_page(&page_path).unwrap();
    let html = fs::read_to_string(&html_path).unwrap();

    fs::remove_file(&md_path).unwrap();
    project.build_page(&page_path).unwrap();
    assert_eq!(fs::read_to_string(&html_path).unwrap(), html);
    let built = project.pages[&page_path].built.as_ref().unwrap();
    assert!(built.anchors.contains("title"));
}

#[test]
fn ids_and_fragments_known_by_browsers_are_not_reported() {
    let config = r##"
        site-map: { Home: "index.md", One: "one.md" }
        body: { ddoc-menu: { hamburger-checkbox: true } }
    "##;
    let home = "[a](#nav-toggle) [b](one#:~:text=hello) [c](one#one:~:text=hello)";
    let project = project_with_pages(config, &[("index", home), ("one", "# One")]);
    check_broken(&project, &[]);
}

#[test]
fn index_pages_are_reached_by_their_directory() {
    let site_map = r##"site-map: { Home: "index.md", Sec: "sec/index.md", Sub: "sec/sub.md" }"##;
    let mut project = project_with_pages(
        site_map,
        &[
            (
                "index",
                "[a](/sec/#sec) [b](/sec/index.md) [c](sec) [d](sec/index.md)",
            ),
            ("sec/index", "# Sec\n[a](sub) [b](../sec/sub) [c](..)"),
            (
                "sec/sub",
                "[a](..) [b](../#sec) [c](/sec#sec) [d](../index.md)",
            ),
        ],
    );
    check_broken(&project, &[]);
    set_content(&mut project, "sec/index", "# Sec\n[a](../sub)");
    check_broken(&project, &["sec/index.md:2 ../sub MissingPage"]);
}

#[test]
fn pages_with_the_same_url_are_detected() {
    let site_map = r##"site-map: { Home: "index.md", Sec: "sec.md", Index: "sec/index.md" }"##;
    let project = project_with_pages(site_map, &[]);
    let index: PagePath = "sec/index".parse().unwrap();
    assert_eq!(project.url_conflicts(), [&index]);
    assert!(project_with_pages(SITE_MAP, &[]).url_conflicts().is_empty());
}

#[test]
fn links_to_static_files_are_not_reported() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("img")).unwrap();
    fs::write(dir.path().join("img/LICENSE"), "free").unwrap();
    let mut project = project_with_pages(SITE_MAP, &[("one", "[a](/img/LICENSE) [b](/LICENSE)")]);
    project.build_path = dir.path().to_owned();
    check_broken(&project, &["one.md:1 /LICENSE MissingPage"]);
}

#[test]
fn heading_ids_are_unique_in_a_page() {
    let home =
        "# Dup\n# Dup\n# Dup\n# Dup 1\n[a](#dup) [b](#dup-1) [c](#dup-2) [d](#dup-1-1) [e](#dup-3)";
    let project = project_with_pages(SITE_MAP, &[("index", home)]);
    check_broken(&project, &["index.md:5 #dup-3 MissingAnchor"]);
}

#[test]
fn heading_ids_ignore_the_formatting_of_the_title() {
    let home = "# Title with `code`\n## What's *new*?\n\nOn two\nlines\n===\n\n\
        [a](#title-with-code) [b](#whats-new) [c](#on-two-lines)";
    let project = project_with_pages(SITE_MAP, &[("index", home)]);
    check_broken(&project, &[]);
}
