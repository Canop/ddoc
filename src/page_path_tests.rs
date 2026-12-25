use crate::*;

#[track_caller]
fn check_parse(
    src: &str,
    dir: &[&str],
    stem: &str,
) {
    let page_path: PagePath = src.parse().unwrap();
    assert_eq!(page_path.dir, dir);
    assert_eq!(page_path.stem, stem);
}

#[track_caller]
fn check_round_trip(src: &str) {
    let page_path: PagePath = src.parse().unwrap();
    assert_eq!(page_path.to_string(), src);
}

#[test]
fn parse_keeps_all_directories() {
    check_parse("index.md", &[], "index");
    check_parse("a/two.md", &["a"], "two");
    check_parse("a/b/deep.md", &["a", "b"], "deep");
    check_parse("a/b/c/deeper", &["a", "b", "c"], "deeper");
}

#[test]
fn display_and_parse_are_inverse() {
    check_round_trip("index");
    check_round_trip("a/two");
    check_round_trip("a/b/c/deeper");
}
