use super::*;

#[test]
fn heading_slugs_follow_github_rules() {
    assert_eq!(
        heading_slug("Ctrl-arrows or alt-arrows"),
        "ctrl-arrows-or-alt-arrows"
    );
    assert_eq!(heading_slug("GCC / Clang"), "gcc--clang");
    assert_eq!(heading_slug("the --cmd argument"), "the---cmd-argument");
    assert_eq!(
        heading_slug("snake_case, 2nd (v1.0)!"),
        "snake_case-2nd-v10"
    );
}

#[test]
fn heading_slugs_keep_letters_of_all_languages() {
    assert_eq!(heading_slug("\u{c9}t\u{e9}"), "\u{e9}t\u{e9}");
    assert_eq!(heading_slug("\u{304c}"), "\u{304c}");
}

#[test]
fn heading_slugs_do_not_depend_on_the_unicode_form() {
    assert_eq!(heading_slug("E\u{301}te\u{301}"), "\u{e9}t\u{e9}");
}
