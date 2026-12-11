//! The crate's clippy.toml keeps every refusal of the workspace file and adds
//! the f32 forms, `powi` and `mul_add` (clippy reads only the nearest file).

use std::collections::BTreeSet;

fn refused_paths(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("{ path = \"")?;
            Some(rest[..rest.find('"')?].to_owned())
        })
        .collect()
}

#[test]
fn crate_clippy_toml_refuses_the_workspace_list_and_the_f32_forms() {
    let workspace = refused_paths(include_str!("../../../clippy.toml"));
    let own = refused_paths(include_str!("../clippy.toml"));
    assert_eq!(workspace.len(), 22);
    assert!(workspace.is_subset(&own));
    for path in &workspace {
        let f32_form = path.replacen("f64::", "f32::", 1);
        assert!(own.contains(&f32_form), "{f32_form}");
    }
    for extra in ["f32::powi", "f64::powi", "f32::mul_add", "f64::mul_add"] {
        assert!(own.contains(extra), "{extra}");
    }
}
