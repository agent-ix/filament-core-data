use agent_ix_semantic_ir::json::{
    parse_with,
    positions::{parse_with_positions, Position, Token},
    JsonErrorKind, ReadLimits,
};
use ix_trace_rs::trace;

#[trace("FR-047-AC-7")]
#[test]
fn indexed_parse_locates_keys_values_and_nearest_ancestors() {
    let input = concat!(
        "{\n",
        "\t\"a/b~c\": [\n",
        "\t\t{\"present\": \"😀\", \"later\": 1},\n",
        "\t\tfalse\n",
        "\t]\n",
        "}",
    );
    let limits = ReadLimits::default();
    let (indexed, positions) = parse_with_positions(input, limits).expect("indexed read");
    assert_eq!(indexed, parse_with(input, limits).expect("ordinary read"));
    for (pointer, token, line, column) in [
        ("", Token::Value, 1, 1),
        ("/a~1b~0c", Token::Key, 2, 2),
        ("/a~1b~0c", Token::Value, 2, 11),
        ("/a~1b~0c/0", Token::Key, 3, 3),
        ("/a~1b~0c/0/later", Token::Key, 3, 21),
        ("/a~1b~0c/0/later", Token::Value, 3, 30),
        ("/a~1b~0c/0/later/absent", Token::Key, 3, 21),
        ("/a~1b~0c/1", Token::Value, 4, 3),
    ] {
        assert_eq!(
            positions.locate(pointer, token),
            Position { line, column },
            "{pointer}"
        );
    }
}

#[trace("FR-047-AC-7", "FR-047-AC-15")]
#[test]
fn indexed_parse_preserves_first_locus_and_existing_reader_refusals() {
    let limits = ReadLimits::default();
    let (value, positions) =
        parse_with_positions("{\n\"x\": 1,\n\"x\": 2\n}", limits).expect("indexed read");
    assert_eq!(value.get("x").and_then(|node| node.as_i64()), Some(2));
    assert_eq!(
        positions.locate("/x", Token::Key),
        Position { line: 2, column: 1 }
    );

    let limits = ReadLimits {
        max_bytes: 20,
        max_depth: Some(1),
    };
    for (text, kind) in [
        ("{ \"key\": ? }", JsonErrorKind::Malformed),
        ("[[0]]", JsonErrorKind::Depth { limit: 1 }),
        (
            "[                      ]",
            JsonErrorKind::InputBytes { limit: 20 },
        ),
    ] {
        let error = parse_with_positions(text, limits).expect_err("indexed refusal");
        assert_eq!(error.kind, kind);
        assert_eq!(
            parse_with(text, limits).expect_err("ordinary refusal"),
            error
        );
    }
}
