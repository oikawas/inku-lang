# Server distribution notices

The inku application code is licensed under the [repository MIT license](../LICENSE).
The container also carries independently licensed Python packages, native Rust
code, and Noto Serif JP. This document does not relicense those components.

The shared core embeds the America/Los_Angeles zone from the public-domain
IANA Time Zone Database, 2026e rearguard; its provenance is recorded in
`core/crates/inku-pipeline/data/tzdata-NOTICE.txt`.

The API image also preserves Ubuntu's SQLite `3.37.2-2ubuntu0.10` binary under
`/opt/inku-sqlite/lib/`, independently of the base distribution's SQLite.
Its complete packaged copyright notice is
`/opt/inku-sqlite/licenses/Ubuntu-libsqlite3-copyright.txt`.
The unchanged SQLite extension sources from
[CPython 3.12.15](https://www.python.org/downloads/release/python-31215/)
are rebuilt against that library. The source archive's complete `LICENSE` is
retained at `/opt/inku-sqlite/licenses/CPython-LICENSE.txt`.
`/opt/inku-sqlite/contract.json` and `metadata.json` record the exact source,
package revision and built library/module checksums. Existing base-image and
Python-package notices remain in place.

Where an installed Python distribution supplies license files, they are
preserved alongside that package under
`/app/server/.venv/lib/python3.12/site-packages/*-dist-info/`.
For the MPL-2.0-covered `certifi 2026.2.25`, source is available from
https://pypi.org/project/certifi/2026.2.25/#files . For the MPL-2.0 and
MIT-covered `tqdm 4.67.3`, source is available from
https://pypi.org/project/tqdm/4.67.3/#files . These packages are not modified
by inku.

The locked `sudachidict-small 20260723.1` contains the Small dictionary, whose
vocabulary is derived from UniDic (Copyright (c) 2011-2013, The UniDic
Consortium). The installed binary wheel supplies Apache-2.0 terms but omits
the additional UniDic BSD copyright, conditions and disclaimer. The API
distribution therefore preserves the complete upstream `LEGAL` unchanged in
`src/inku_server/notices/sudachidict-small-20260723.1-LEGAL.txt`; the image keeps
it at `/app/server/src/inku_server/notices/sudachidict-small-20260723.1-LEGAL.txt`.
The upstream file also records notices for the other dictionary editions.
It is from the exact
[v20260723.1 source](https://github.com/WorksApplications/SudachiDict/blob/3e49051e71011cac7d74df779e80ef1dab818e56/LEGAL),
commit `3e49051e71011cac7d74df779e80ef1dab818e56`, and is byte-identical to
`LEGAL` in the [20260723.1 source archive](https://pypi.org/project/SudachiDict-small/20260723.1/#files).
That archive's `INFO.json` identifies edition `small`, dictionary version
`20260723`, and format `v1`. Apache-2.0 terms remain alongside the installed
distribution under its `dist-info/licenses/LICENSE-2.0.txt`.

The Noto Serif JP copyright and SIL OFL 1.1 text are in
`src/inku_server/fonts/OFL.txt` beside the font.
The Carnegie Mellon Pronouncing Dictionary (Copyright (C) 1993-2015 Carnegie
Mellon University), which the description meter uses to count English
syllables, is bundled unmodified in `src/inku_server/cmudict/` from
https://github.com/cmusphinx/cmudict at commit
74790861f652b15e4ac49015a90074ad62a27690. Its BSD-style licence is
`src/inku_server/cmudict/LICENSE` beside it. The PyPI `cmudict` package, which
wraps the same data under GPL-3.0-or-later, is not used.

The native binding uses UniFFI 0.32.0. The eight MPL-2.0 packages in
`core/Cargo.lock` are `uniffi`, `uniffi_bindgen`, `uniffi_core`,
`uniffi_internal_macros`, `uniffi_macros`, `uniffi_meta`, `uniffi_pipeline`,
and `uniffi_udl`. Their exact source archives are available from
`https://crates.io/api/v1/crates/<package>/0.32.0/download`, replacing
`<package>` with each listed name. The MPL-2.0 terms are available from
https://www.mozilla.org/en-US/MPL/2.0/ . The product does not modify these
upstream packages.

The container also contains `/app/licenses/RUST_THIRD_PARTY_NOTICES.txt`,
generated from the exact Cargo.lock registry sources during the native build.
It records each crate's license expression, source archive, and license files;
crates with no standalone license file are identified for release review.
The other current cases without a standalone license file are `cesu8 1.1.0`
(MIT or Apache-2.0, MIT selected), `jni-sys-macros 0.4.1` (MIT or Apache-2.0,
MIT selected), and `r-efi 6.0.0` (MIT or Apache-2.0 or LGPL-2.1-or-later,
MIT selected). Their exact source archives are linked in the generated bundle.

The `defmt-parser 1.0.0` crate archive contains no standalone license file.
Its upstream MIT license is retained at
`src/inku_server/notices/defmt-parser-1.0.0-LICENSE-MIT.txt`, from
https://github.com/knurling-rs/defmt/blob/4a8cdb44891ed57b8ff5a023b6bec7137c48708f/LICENSE-MIT .
The exact crate archive is https://crates.io/api/v1/crates/defmt-parser/1.0.0/download .

Before a public image release, review the actual native wheel and Python
environment against the locked dependencies and preserve any additional
third-party license and NOTICE files required by the components shipped.
