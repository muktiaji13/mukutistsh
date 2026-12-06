use mukutistsh::error::MuktiError;
use mukutistsh::script::block::Language;
use mukutistsh::script::parser::parse_script;
use mukutistsh::script::validator::validate_script;

#[test]
fn parses_multi_language_blocks_with_aliases_and_crlf() {
    let src = concat!(
        "# Header comment\r\n",
        "// Another comment\r\n",
        "@python\r\n",
        "x = {\"a\": 1}\r\n",
        "print(f\"{x['a']}\")\r\n",
        "@end\r\n",
        "\r\n",
        "@js # inline comment\r\n",
        "const fn = () => { return { ok: true }; };\r\n",
        "@end\r\n",
        "@rs\r\n",
        "fn main() {\r\n",
        "    println!(\"{{\");\r\n",
        "}\r\n",
        "@end\r\n",
    );

    let blocks = parse_script(src).expect("should parse valid script");
    assert_eq!(blocks.len(), 3);

    assert_eq!(blocks[0].index, 0);
    assert_eq!(blocks[0].language, Language::Python);
    assert_eq!(blocks[0].start_line, 3);
    assert_eq!(blocks[0].end_line, 6);
    assert_eq!(blocks[0].code, "x = {\"a\": 1}\nprint(f\"{x['a']}\")");

    assert_eq!(blocks[1].index, 1);
    assert_eq!(blocks[1].language, Language::Node);
    assert_eq!(blocks[1].start_line, 8);
    assert_eq!(blocks[1].end_line, 10);

    assert_eq!(blocks[2].index, 2);
    assert_eq!(blocks[2].language, Language::Rust);
    assert_eq!(blocks[2].start_line, 11);
    assert_eq!(blocks[2].end_line, 15);
}

#[test]
fn preserves_python_decorators_starting_with_at_inside_block() {
    let src = "\
@python
@staticmethod
def greet():
    return 'hi'
@end
";
    let blocks = parse_script(src).expect("python decorators must not break block parsing");
    assert_eq!(blocks.len(), 1);
    assert!(blocks[0].code.contains("@staticmethod"));
}

#[test]
fn rejects_unclosed_block_with_start_line() {
    let src = "\
# comment
@rust
fn main() {}
";
    let err = parse_script(src).unwrap_err();
    match err {
        MuktiError::Parse { line, message } => {
            assert_eq!(line, 2);
            assert!(message.to_lowercase().contains("unclosed"));
        }
        other => panic!("expected Parse error, got {other:?}"),
    }
}

#[test]
fn rejects_stray_text_outside_block_with_line_number() {
    let src = "\
@python
print(1)
@end
loose_statement()
";
    let err = parse_script(src).unwrap_err();
    match err {
        MuktiError::Parse { line, .. } => assert_eq!(line, 4),
        other => panic!("expected Parse error, got {other:?}"),
    }
}

#[test]
fn rejects_brace_style_header_with_helpful_parse_error() {
    let src = "@python {\nprint(1)\n}\n";
    let err = parse_script(src).unwrap_err();
    match err {
        MuktiError::Parse { line, message } => {
            assert_eq!(line, 1);
            assert!(message.contains("@end"));
        }
        other => panic!("expected Parse error, got {other:?}"),
    }
}

#[test]
fn rejects_unknown_language_and_unexpected_end() {
    let err1 = parse_script("@brainfuck\n+++\n@end\n").unwrap_err();
    assert!(matches!(err1, MuktiError::Parse { line: 1, .. }));

    let err2 = parse_script("@end\n").unwrap_err();
    assert!(matches!(err2, MuktiError::Parse { line: 1, .. }));
}

#[test]
fn validator_rejects_empty_script_and_empty_block_and_collects_languages() {
    let empty = parse_script("# only comments\n").unwrap();
    assert!(matches!(
        validate_script(&empty),
        Err(MuktiError::Validation { .. })
    ));

    let blank_block = parse_script("@python\n   \n@end\n").unwrap();
    assert!(matches!(
        validate_script(&blank_block),
        Err(MuktiError::Validation { .. })
    ));

    let valid = parse_script("@py\nprint(1)\n@end\n@python\nprint(2)\n@end\n@c\nint main() { return 0; }\n@end\n").unwrap();
    let report = validate_script(&valid).expect("valid script should validate");
    assert_eq!(report.block_count, 3);
    assert_eq!(report.languages, vec![Language::Python, Language::C]);
    assert!(report.warnings.is_empty());
}
