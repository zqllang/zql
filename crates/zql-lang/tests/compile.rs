use zql_lang::{MAX_MONEY, Plan, Position, code, compile, parse};

const CANONICAL: &str = "PROVE EXISTS note\nFROM zcash.orchard\nWHERE note.unspent = true;";

fn codes(source: &str) -> Vec<&'static str> {
    compile(source)
        .expect_err("query must be rejected")
        .iter()
        .map(|diagnostic| diagnostic.code)
        .collect()
}

#[test]
fn compiles_the_supported_query() {
    assert_eq!(compile(CANONICAL), Ok(Plan::OrchardUnspentNoteExists));
}

#[test]
fn equivalent_spellings_share_a_plan() {
    for source in [
        "prove exists note from zcash.orchard where note.unspent = TRUE;",
        "PROVE EXISTS note FROM zcash.orchard WHERE true = note.unspent;",
        "PROVE EXISTS note FROM zcash.orchard WHERE (note.unspent = true);",
        "-- a comment\nPROVE EXISTS note FROM zcash.orchard WHERE note.unspent = true; -- done",
    ] {
        assert_eq!(
            compile(source),
            Ok(Plan::OrchardUnspentNoteExists),
            "{source}"
        );
    }
}

#[test]
fn canonical_text_round_trips() {
    for plan in [
        Plan::OrchardUnspentNoteExists,
        Plan::OrchardUnspentNoteWithMinValue { min_value: 1 },
        Plan::OrchardUnspentNoteWithMinValue {
            min_value: MAX_MONEY,
        },
    ] {
        assert_eq!(compile(&plan.canonical_text()), Ok(plan));
    }
}

#[test]
fn lower_bounds_on_value_compile() {
    for (predicate, min_value) in [
        ("note.unspent = true AND note.value >= 100", 100),
        ("note.unspent = true AND note.value > 99", 100),
        ("100 <= note.value AND note.unspent = true", 100),
        ("99 < note.value AND true = note.unspent", 100),
        ("note.unspent = true AND (note.value >= 1_00)", 100),
        // Both must hold, so the larger bound decides.
        (
            "note.value >= 5 AND note.unspent = true AND note.value >= 100",
            100,
        ),
    ] {
        let source = format!("PROVE EXISTS note FROM zcash.orchard WHERE {predicate};");
        assert_eq!(
            compile(&source),
            Ok(Plan::OrchardUnspentNoteWithMinValue { min_value }),
            "{predicate}"
        );
    }
    // Every note satisfies this, so it adds nothing.
    let trivial = CANONICAL.replace(';', " AND note.value >= 0;");
    assert_eq!(compile(&trivial), Ok(Plan::OrchardUnspentNoteExists));
}

#[test]
fn rejects_invalid_queries() {
    let q = |tail: &str| format!("PROVE EXISTS note FROM zcash.orchard WHERE {tail};");
    let cases = [
        (
            "PROVE EXISTS note FROM zcash.orchard WHERE note.unspent = true @;".into(),
            code::UNEXPECTED_CHARACTER,
        ),
        (q("note.unspent = 'true"), code::UNTERMINATED_STRING),
        (q("note.value = 99999999999999999999"), code::INVALID_NUMBER),
        (q("note.value = 12abc"), code::INVALID_NUMBER),
        (String::new(), code::UNEXPECTED_TOKEN),
        ("SELECT * FROM notes;".into(), code::UNEXPECTED_CHARACTER),
        (
            "SELECT note FROM zcash.orchard;".into(),
            code::UNEXPECTED_TOKEN,
        ),
        (
            CANONICAL.trim_end_matches(';').into(),
            code::MISSING_SEMICOLON,
        ),
        (
            format!("{CANONICAL} {CANONICAL}"),
            code::MULTIPLE_STATEMENTS,
        ),
        (
            "PROVE SOME note FROM zcash.orchard WHERE note.unspent = true;".into(),
            code::UNEXPECTED_TOKEN,
        ),
        (
            CANONICAL.replace("zcash.orchard", "zcash.sprout"),
            code::UNKNOWN_SOURCE,
        ),
        (
            CANONICAL.replace("zcash.orchard", "bitcoin"),
            code::UNKNOWN_SOURCE,
        ),
        (
            CANONICAL.replace("EXISTS note", "EXISTS coin"),
            code::UNKNOWN_ENTITY,
        ),
        (q("note.owner = 'me'"), code::UNKNOWN_FIELD),
        (q("unspent = true"), code::UNKNOWN_FIELD),
        (q("note.unspent = 1"), code::TYPE_MISMATCH),
        (q("note.unspent AND 3"), code::TYPE_MISMATCH),
        (q("note.unspent > false"), code::INVALID_OPERATOR),
        (q("note.value"), code::NOT_A_PREDICATE),
        (
            CANONICAL.replace("EXISTS", "COUNT"),
            code::UNSUPPORTED_QUANTIFIER,
        ),
        (
            CANONICAL.replace("orchard", "sapling"),
            code::UNSUPPORTED_SOURCE,
        ),
        (
            CANONICAL.replace("orchard", "ironwood"),
            code::UNSUPPORTED_SOURCE,
        ),
        (q("note.height >= 100"), code::UNSUPPORTED_FIELD),
        (q("note.value >= 100"), code::UNSUPPORTED_PREDICATE),
        (
            q("note.unspent = true AND note.value = 100"),
            code::UNSUPPORTED_PREDICATE,
        ),
        (
            q("note.unspent = true AND note.value <= 100"),
            code::UNSUPPORTED_PREDICATE,
        ),
        (
            q("note.unspent = true AND 100 >= note.value"),
            code::UNSUPPORTED_PREDICATE,
        ),
        (
            q("note.unspent = true OR note.value >= 100"),
            code::UNSUPPORTED_PREDICATE,
        ),
        (
            q("note.unspent = true AND NOT note.value < 100"),
            code::UNSUPPORTED_PREDICATE,
        ),
        (
            q("note.unspent = true AND note.value >= note.value"),
            code::UNSUPPORTED_PREDICATE,
        ),
        (
            q("note.unspent = true AND note.value > 2_100_000_000_000_000"),
            code::UNSUPPORTED_PREDICATE,
        ),
        (
            q("note.unspent = true AND note.value > 18446744073709551615"),
            code::UNSUPPORTED_PREDICATE,
        ),
        (q("note.unspent = false"), code::UNSUPPORTED_PREDICATE),
        (q("note.unspent != false"), code::UNSUPPORTED_PREDICATE),
        (q("note.unspent"), code::UNSUPPORTED_PREDICATE),
        (q("NOT note.unspent = true"), code::UNSUPPORTED_PREDICATE),
        (
            q("note.unspent = true OR true = true"),
            code::UNSUPPORTED_PREDICATE,
        ),
        (q("true = true"), code::UNSUPPORTED_PREDICATE),
        (
            "PROVE EXISTS note FROM zcash.orchard;".into(),
            code::MISSING_PREDICATE,
        ),
        (
            "PROVE EXISTS note FROM zcash.orchard AT 100;".into(),
            code::RESERVED_CLAUSE,
        ),
        (
            format!("{} LIMIT 1;", CANONICAL.trim_end_matches(';')),
            code::RESERVED_CLAUSE,
        ),
    ];
    for (source, expected) in cases {
        assert_eq!(codes(&source), [expected], "{source}");
    }
}

#[test]
fn reports_every_name_error_at_once() {
    assert_eq!(
        codes("PROVE EXISTS coin FROM zcash.sprout WHERE note.owner = 1;"),
        [
            code::UNKNOWN_ENTITY,
            code::UNKNOWN_SOURCE,
            code::UNKNOWN_FIELD
        ]
    );
}

#[test]
fn deep_nesting_is_an_error_not_a_crash() {
    let parens = format!(
        "PROVE EXISTS note FROM zcash.orchard WHERE {}",
        "(".repeat(100_000)
    );
    assert_eq!(parse(&parens).unwrap_err()[0].code, code::TOO_DEEP);
    let nots = format!(
        "PROVE EXISTS note FROM zcash.orchard WHERE {}",
        "NOT ".repeat(100_000)
    );
    assert_eq!(parse(&nots).unwrap_err()[0].code, code::TOO_DEEP);
}

#[test]
fn long_flat_expressions_do_not_overflow() {
    let chain = |terms: usize| {
        format!(
            "PROVE EXISTS note FROM zcash.orchard WHERE note.unspent = true{};",
            " AND note.unspent = true".repeat(terms)
        )
    };
    assert_eq!(compile(&chain(200)), Ok(Plan::OrchardUnspentNoteExists));
    assert_eq!(codes(&chain(100_000)), [code::TOO_DEEP]);
}

#[test]
fn diagnostics_point_at_the_source() {
    let source = "PROVE EXISTS note\nFROM zcash.orchrd\nWHERE note.unspent = true;";
    let errors = compile(source).unwrap_err();
    let span = errors[0].span;
    assert_eq!(&source[span.start..span.end], "zcash.orchrd");
    assert_eq!(
        Position::of(source, span.start),
        Position { line: 2, column: 6 }
    );

    let rendered = errors[0].render(source, "query.zql");
    assert!(rendered.contains("error[ZQL301]: unknown source `zcash.orchrd`"));
    assert!(rendered.contains("query.zql:2:6"));
    assert!(rendered.contains("|      ^^^^^^^^^^^^"), "{rendered}");
}

#[test]
fn handles_non_ascii_source() {
    let source = "-- ünïcödé 🛡\nPROVE EXISTS note FROM zcash.orchard WHERE note.unspent = é;";
    let errors = compile(source).unwrap_err();
    assert_eq!(errors[0].code, code::UNEXPECTED_CHARACTER);
    let _ = errors[0].render(source, "q");
    assert_eq!(Position::of("a🛡b", "a🛡".len()).column, 4);
}
