//! A document names the Saijiki edition it is written with. The machine reads only the current
//! one: every retired edition is turned away as "migration required" (so a host can show the
//! migration), and an unknown one is a schema violation.

use inku_ddl::{RETIRED_SAIJIKI_ASSET_IDS, ResolvedInstructionLanguage, SAIJIKI_ASSET_ID};
use inku_pipeline::machine::VisibleDocument;
use inku_pipeline::protocol::ProtocolError;

fn document(saijiki: &str) -> VisibleDocument {
    VisibleDocument {
        source: "赤い円を置く。".to_owned(),
        language: ResolvedInstructionLanguage::Ja,
        macro_locks: Vec::new(),
        saijiki: saijiki.to_owned(),
    }
}

#[test]
fn every_retired_saijiki_edition_requires_a_migration_and_the_current_one_is_read() {
    for id in RETIRED_SAIJIKI_ASSET_IDS {
        assert_eq!(
            document(id).require_current_saijiki(),
            Err(ProtocolError::SaijikiMigrationRequired),
            "{id}"
        );
    }
    assert_eq!(document(SAIJIKI_ASSET_ID).require_current_saijiki(), Ok(()));
    for unknown in ["inku.saijiki.v6", "inku.saijiki.v0", "", "v5"] {
        assert_eq!(
            document(unknown).require_current_saijiki(),
            Err(ProtocolError::SchemaViolation),
            "{unknown:?}"
        );
    }
}
