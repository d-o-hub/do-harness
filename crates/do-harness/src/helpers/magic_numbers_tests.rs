use super::{Finding, findings_in};

fn literals(source: &str) -> Vec<String> {
    findings_in(source)
        .into_iter()
        .map(|finding| finding.literal)
        .collect()
}

fn assert_clean(source: &str) {
    assert_eq!(
        findings_in(source),
        Vec::<Finding>::new(),
        "expected no findings in:\n{source}"
    );
}

#[test]
fn conventional_values_are_allowed() {
    assert_clean("let a = 0;\nlet b = 1;\nlet c = 2;\nlet d = 0.0;\nlet e = 1.0;\nlet f = 2.0;\n");
}

#[test]
fn meaningful_literals_are_findings() {
    assert_eq!(literals("let timeout = 30;\n"), vec!["30".to_owned()]);
    assert_eq!(literals("let ratio = 3.14;\n"), vec!["3.14".to_owned()]);
    assert_eq!(literals("let mask = 0xFF;\n"), vec!["0xFF".to_owned()]);
}

#[test]
fn line_numbers_are_one_based() {
    assert_eq!(
        findings_in("\nlet interval = 30;\n"),
        vec![Finding {
            line: 2,
            literal: "30".to_owned(),
        }]
    );
}

#[test]
fn const_and_static_declarations_are_allowed() {
    assert_clean(
        "const RETRIES: usize = 5;\nstatic WINDOW: usize = 30;\npub const MAX: u8 = 60;\n",
    );
    assert_eq!(
        literals("let retries: usize = 5;\n"),
        vec!["5".to_owned()],
        "a `let` binding is where a value does not earn its name"
    );
    assert_eq!(
        literals("static mut COUNTER: usize = 5;\n"),
        vec!["5".to_owned()],
        "`static mut` is not a `const`/`static NAME: T` declaration"
    );
}

#[test]
fn comments_and_strings_are_ignored() {
    assert_clean("// 30\nlet s = \"30\";\nlet r = r#\"30\"#;\n");
}

#[test]
fn block_comments_are_scanned_like_the_reference() {
    assert_eq!(
        literals("/* 30 */\n"),
        vec!["30".to_owned()],
        "the reference scanner is line-oriented: only `//` starts a comment"
    );
}

#[test]
fn attribute_arguments_are_ignored() {
    assert_clean("#[repr(align(16))]\n");
    assert_clean("#[cfg(feature = \"retry-30\")]\n");
}

#[test]
fn char_literals_are_ignored() {
    assert_clean("let digit = '5';\nlet newline = '\\n';\n");
}

#[test]
fn ranges_fields_and_identifiers_are_not_literals() {
    assert_clean("for i in 0..100 {}\n");
    assert_clean("let shifted = value.300;\n");
    assert_clean("let named = foo42;\n");
    assert_clean("let macro_arg = $300;\n");
    assert_clean("let suffixed = 300u32;\n");
}

#[test]
fn floats_require_a_digit_after_the_point() {
    assert_clean("let bare = 10.;\n");
    assert_eq!(literals("let precise = 10.5;\n"), vec!["10.5".to_owned()]);
}

#[test]
fn radix_literals_are_classified() {
    assert_eq!(
        literals("let a = 0x1F;\nlet b = 0b1010;\nlet c = 0o755;\n"),
        vec!["0x1F".to_owned(), "0b1010".to_owned(), "0o755".to_owned()]
    );
}

#[test]
fn multi_line_strings_continue_on_the_next_line() {
    let source = "let message = \"start\n30\nend\";\nlet interval = 40;\n";
    assert_eq!(literals(source), vec!["40".to_owned()]);
}

#[test]
fn multi_line_raw_strings_continue_on_the_next_line() {
    let source = "let message = r#\"start\n30\nend\"#;\nlet interval = 40;\n";
    assert_eq!(literals(source), vec!["40".to_owned()]);
}

#[test]
fn a_raw_string_closing_line_is_skipped_whole() {
    let source = "let message = r\"start\n30\nend\"; let interval = 40;\n";
    assert_clean(source);
}

#[test]
fn split_lines_matches_python_splitlines() {
    assert_eq!(
        super::scanner::split_lines("a\nb\r\nc\rd\x0be\x0cf\u{1c}g"),
        vec!["a", "b", "c", "d", "e", "f", "g"]
    );
    assert_eq!(super::scanner::split_lines("a\n"), vec!["a"]);
    assert_eq!(super::scanner::split_lines(""), Vec::<String>::new());
}
