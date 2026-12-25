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
}
