use inku_ddl::{
    MacroExpansionLimits, NormalizedDdlDocument, ResolvedInstructionLanguage, compile_typed_ddl,
    stage15_transformation_input,
};

#[test]
fn non_size_conflicts_still_block_compiler_admission() {
    let document = NormalizedDdlDocument::new(
        "place one red blue circle in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
        ResolvedInstructionLanguage::En,
        vec![],
    )
    .unwrap();
    let compilation = compile_typed_ddl(
        document,
        &[],
        Some(0),
        MacroExpansionLimits {
            max_invocations: 4,
            max_depth: 4,
            max_evaluation_steps: 32,
            max_nodes_per_invocation: 8,
            max_total_nodes: 16,
        },
    );
    assert!(!compilation.conflicts.is_empty());
    assert!(stage15_transformation_input(&compilation).is_err());
}
