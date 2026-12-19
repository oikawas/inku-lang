//! A panic caught at the binding boundary is a fault of the core. Its answer is
//! `internal_invariant`, never the code of an input the host sent wrongly
//! (`invalid_snapshot`, `invalid_palette_input`, `invalid_saijiki_migration_input`
//! or the saved-work `internal`), so a host can tell the two apart.

const SOURCES: [(&str, &str); 3] = [
    ("lib.rs", include_str!("../src/lib.rs")),
    ("saved_work.rs", include_str!("../src/saved_work.rs")),
    (
        "saijiki_migration.rs",
        include_str!("../src/saijiki_migration.rs"),
    ),
];

const INPUT_CODES: [&str; 4] = [
    "invalid_snapshot",
    "invalid_palette_input",
    "invalid_saijiki_migration_input",
    "\"internal\"",
];

/// The text a panic falls through to: what follows `catch_unwind(..)` as the
/// `Err` arm or the `unwrap_or_else(|_| ..)` closure.
fn panic_answers(source: &str) -> Vec<&str> {
    let production = source.split("#[cfg(test)]").next().unwrap();
    let mut answers = Vec::new();
    for call in production.split("catch_unwind(").skip(1) {
        let window: String = call.chars().take(900).collect();
        for marker in ["Err(_) =>", "unwrap_or_else(|_|"] {
            if let Some(at) = window.find(marker) {
                let start = call.char_indices().nth(at).map_or(0, |(index, _)| index);
                let end = call[start..]
                    .char_indices()
                    .nth(160)
                    .map_or(call.len(), |(index, _)| start + index);
                answers.push(&call[start..end]);
            }
        }
    }
    answers
}

#[test]
fn a_panic_answers_internal_invariant_and_never_an_input_code() {
    let mut seen = 0;
    for (name, source) in SOURCES {
        for answer in panic_answers(source) {
            seen += 1;
            for code in INPUT_CODES {
                assert!(
                    !answer.contains(code),
                    "{name}: a caught panic answers {code}: {answer}"
                );
            }
        }
    }
    assert!(seen >= 20, "the scan found only {seen} caught panics");
}
