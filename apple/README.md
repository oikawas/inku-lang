# Apple clients


A work pack exports works selected in the library and can be imported on Mac, iPad and iPhone. See [work packs](../persistence/workpack.md) for the format and duplicate and lineage rules.
This SwiftUI client is developed for macOS first. DDL, Score, prompts, state transitions, seeds, SVG generation, and rasterization use the same Rust core as Server and Android. The Swift host owns networking, Keychain, SQLite, OS lifecycle, and native presentation. The application runs without an inku Server or embedded Python runtime. The macOS application has no camera feature.

Swift-specific behavior is defined by the Japanese canonical [SWIFT_SPEC.ja.md](SWIFT_SPEC.ja.md) and its maintained English version, [SWIFT_SPEC.md](SWIFT_SPEC.md). Following Android's workflow, update the Japanese specification first and then synchronize English. Add dated product changes to the repository-root [CHANGELOG.ja.md](../CHANGELOG.ja.md) and [CHANGELOG.md](../CHANGELOG.md); Swift SPEC records the current behavior and incomplete scope. Root SPEC remains canonical for shared DDL, Score, and rendering meaning.

## Current scope

Following the M1 Swift/Rust and M2 standalone host/SQLite foundations, macOS now connects creation, whole-database history/library, lineage, DDL editing/hole approval, plugins/saijiki, comparison/advice/colophons, batch/demo, local settings, and all export formats. Saved-work facts are separate from upcoming input settings, and ordinary display is separate from explicit replay. See the 2026-10-04 current-Server section of [Swift SPEC](SWIFT_SPEC.md) for behavior and evidence boundaries.

Bounded checks have established DDL → Score/SVG → SQLite save → reload after recreating the app model, native CGImage creation, and export of the saved canonical SVG. Boundary checks cover owned pixels, input errors, and preservation of UInt64 seeds. macOS arm64/x86_64 Rust slices, linking an x86_64 Swift executable, and generating iOS device/simulator Rust artifacts have also been checked. Intel hardware performance and startup, requests to real LLM providers, and author acceptance of ordinary screen interactions are separate checks.

Isolated native checks of the updated Universal app confirmed DDL generation, an edited child, library comments/stars, Trash/restore, restart persistence, Japanese/English switching, lineage and PNG2160 saving of two selected works. Source integration, focused offline checks, native interaction and author acceptance are recorded separately. Old Server/Android physical DB import, other real-provider/OAuth paths, other native export recipes/performance, physical Intel/macOS14 remain incomplete. The retired history.json migration array is not a current Web restoration format. On iOS, the iPad and iPhone app installs and starts in the Simulator and on devices (iPad 9, iPhone 14 Pro Max; see The iPad and iPhone app below). The author's acceptance on a physical iPhone and the features the iPad app does not show yet remain incomplete.

Personal ChatGPT is explicitly enabled and connected in its dedicated settings page, where you choose which models to publish. Drawing and image reading have separate selections from the same list. It is separate from API key connections and disabled by default. Connection requires personal consent. Authentication uses an issued client ID; users do not need to enter one beforehand. The author confirmed that they can use the ChatGPT plan in the macOS app (2026-11-04). The code connects description, sketch, automatic color, composition reading and DDL hole filling, as well as Vision refinement and colophons through published models. Acceptance of each use of the implemented Responses image and text requests is checked separately. Demo description generation is excluded. See the [Swift specification](SWIFT_SPEC.md#personal-chatgpt).

This current-Server update follows Score 0.19/render engine 73, clears retained Stage 1 fallbacks before composition reading, and keeps work-specific immutable display snapshots. Five focused Rust selectors, one Host save/recreation/cancellation case, and the latest app typecheck passed. Final native interaction, same-input CLI comparison, and real-provider checks need separate evidence and do not imply complete iOS/physical Intel/macOS14 acceptance.

On macOS, open the app menu → About inku to read version information, concept text, vocabulary, and creator information. It is no longer listed in Settings. Close the dedicated window and use the same menu to reopen it. On iOS, use About inku in Settings.

## Installing the macOS app

The distribution is `Inku-macOS-<version>.dmg` in a macOS release (tag `macos-v<version>`) on [GitHub Releases](https://github.com/oikawas/inku-lang/releases). Before opening it, check it against the `SHA256SUMS` published beside it, in the folder holding both. `SHA256SUMS` also lists the third-party notices file; `--ignore-missing` skips the files not downloaded.

```sh
shasum -a 256 --ignore-missing -c SHA256SUMS
```

Open the dmg and drag Inku to Applications. It is a Universal app for Apple silicon and Intel on macOS 15 or later, signed with Developer ID and notarized by Apple. It has not been run on Intel hardware or on macOS 15.

First enter an API key for the provider of the drawing model. Without a key, a notice appears above the draw button with Open connection settings. Keys are stored in the login keychain (service `app.inku.provider-credentials`), never in files.

Works and settings are stored in `~/Library/Application Support/app.inku.macos/`: the works database (`inku.sqlite`), connections (`providers.json`), display settings and remembered choices (`interface.json`), demo settings, batch records, and `drawing-logs/` when enabled. There are no automatic updates. To update, quit the app and replace it with Inku from the new dmg. Your data stays in place, and settings files are read field by field across versions. To remove inku, delete the app, the folder above, and the keychain items.

About inku shows the app version beside the corresponding Server version. inku is licensed under MIT. Licenses for the bundled third-party software, dictionaries, and font are under License in About inku.

## When a drawing fails

Open Drawing log in the left rail (or ⇧⌘L from the menu) and select the execution matching the failed description. It shows the time, pinned models, failed stage, retries and fallbacks. New ordinary API executions also retain OS connection error codes and HTTP refusal reasons. Details absent from older records are identified as unrecorded rather than invented. Opening logs does not perform or resend requests.

Enable result logging in Settings → Create to also save accumulated JSON through completion, failure or cancellation in `drawing-logs/` beside the DB. SQLite execution records remain readable in Drawing log when file logging is off. Ordinary logs exclude provider bodies, API keys, endpoint paths/queries and headers. Full body capture requires the separate explicit developer setting.

A log-read failure retains its cause. Try loading again retries the read; Dismiss the error only closes the notice. Previously loaded records remain available. Unread state is not guessed to be empty, and reading does not start drawing or resend requests.

## Operating systems and build environment

Minimum deployment versions are macOS 15 and iOS 18. SDK versions are independent of deployment minimums. The checked environment uses Xcode 27.0/Swift 6.4, Rust 1.99.1, and XcodeGen 2.46.0. Swift packages require tools 6.1, and the project requires XcodeGen 2.44.0 or newer.

Building requires macOS, Xcode command-line tools, XcodeGen, Python 3.11 or newer, Node.js 22.13 or newer, uv, and official rustup. Node.js [`stripTypeScriptTypes`](https://nodejs.org/download/release/v22.14.0/docs/api/module.html#modulestriptypescripttypescode-options) extracts Web text, canvas metadata, and Saijiki previews during explicit reference updates. Normal builds use reviewed bundled snapshots; Python/uv also prepare pinned dictionaries. None of these runtimes is embedded in the app. The first build needs network access for pinned Cargo, SwiftPM, and Server uv.lock dependencies.

Key pinned dependencies are UniFFI 0.32.0 and GRDB 7.11.1. Rust versions are governed by `core/rust-toolchain.toml` and `core/Cargo.lock`; GRDB is governed by `Packages/InkuPersistence/Package.swift` and SwiftPM resolution records. The UniFFI generator is built from the same checkout's Cargo.lock and reads metadata from that Rust archive.

## Build macOS from a clean clone

Run these commands from the product repository root. After preparing Xcode and the required tools, install the pinned Rust toolchain and Mac targets. Scripts do not install toolchains or change Xcode or Apple account settings automatically.

```sh
rustup toolchain install 1.99.1 --profile minimal --component rustfmt --component clippy
rustup target add --toolchain 1.99.1 aarch64-apple-darwin x86_64-apple-darwin
apple/scripts/build-macos.sh Release
```

An ordinary `build-macos.sh` build leaves running Inku instances alone. With `--install`, after validating the built app and immediately before replacement, it runs the [stop helper](scripts/stop-existing-macos.py). The helper validates known Inku bundle IDs and executables owned by the current user, rechecks PID identity, and stops them with SIGKILL. If shutdown cannot be confirmed within ten seconds, replacement stops; the result is recorded in `apple/build/macOS/stop-existing.json`. An unknown Inku-like process causes a validation error without receiving a signal.

Normal builds use committed, reviewed reference/default/catalog snapshots and prepare locked build dependencies with `uv sync --project server --frozen`. The [dictionary script](scripts/prepare-meter-resources.py) verifies hashes for Sudachi small (about 113 MiB), reading configuration, and CMUdict, then copies them with their licenses into InkuHost resources. The [exhibition script](scripts/sync-exhibit.py) bundles the exhibition page and copies it into InkuUI resources with the 3D viewer and the synthesizer's wasm (see the exhibition below). It builds shared Rust/bindings/XCFramework, generates the Xcode project, and builds a generic Mac destination with `ARCHS=arm64 x86_64` and `ONLY_ACTIVE_ARCH=NO`, then verifies both slices. This is an unsigned local build without an Apple account, Team, or certificate. The signed and notarized distribution is built as described in Building the distribution below.

The default is a Release application with release Rust archives. Selecting a Debug Xcode application still uses release Rust unless explicitly overridden. For both debug configurations, use:

```sh
INKU_APPLE_PROFILE=debug apple/scripts/build-macos.sh Debug
```

The Release application is generated at `apple/build/macOS/DerivedData/Build/Products/Release/Inku.app`. To use Xcode, open the generated `apple/Inku.xcodeproj`. Build outputs, Swift bindings, and the XCFramework are regenerated artifacts. The three bundled reference/provider-default/model-catalog JSON files are reviewed committed snapshots and do not change during ordinary rebuilds.

Only when updating references from another Server checkout, provide its absolute path. Review the source commit, file SHA-256 digests, Japanese/English Tips, and default/catalog diffs before adopting them.

```sh
INKU_APPLE_REFERENCE_ROOT=/absolute/path/to/server-checkout apple/scripts/build-macos.sh Release
```

```sh
open apple/build/macOS/DerivedData/Build/Products/Release/Inku.app
```

### Building the distribution

The following builds the distribution dmg: a Universal Release build, a check of the third-party notices, Developer ID signing with Hardened Runtime, creating and signing the dmg, notarization and stapling, a Gatekeeper check, the SHA-256, and a plain-text copy of the third-party notices for the Release. Output goes to `apple/build/release/Inku-<version>-<build>/`. Both the version and build number come from the completed app. Pass the signing identity and the notary keychain profile as arguments or environment variables (`INKU_MACOS_SIGN_IDENTITY` / `INKU_MACOS_NOTARY_PROFILE`).

```sh
apple/scripts/package-macos-release.sh --identity "Developer ID Application: <name> (<team>)" --notary-profile <profile>
```

The third-party notices are a reviewed snapshot written by `apple/scripts/build-macos-notices.py`. Regenerate it when dependencies change; the release script stops a stale snapshot with `--check`.

The exhibition on Mac and iPad is a page bundled from the Web's exhibition components, the Web's registered 3D viewer and the synthesizer's wasm; none is committed under `apple/`. `apple/scripts/sync-exhibit.py` bundles the page (Node.js and npm needed; `npm ci` only when `web/node_modules` differs from the lock) and copies the three into `Sources/InkuUI/Resources/exhibit/` (ignored by Git). It stops when the viewer's and the core's render engine, the page's and the core's Onpu versions, or the source of the wasm or the page differ. `build-macos.sh` and `build-ios.sh` run it every time and also compare the copy inside the built app file by file (`--check --app`, as the release script does). A plain `swift build` builds without the copy, and that app shows no exhibition mark. `swift run --package-path apple InkuAppCheck --exhibit-only` reads the copy in place, so run `python3 apple/scripts/sync-exhibit.py` first.

### Keep one app in the Dock

The macOS icon is generated from the existing incu image and bundled with the app. Build and install at a fixed location with:

```sh
apple/scripts/build-macos.sh Release --install
open ~/Applications/Inku.app
```

Add this fixed app to the Dock once and keep using the same entry. Rebuilding proceeds after the helper above stops validated Inku instances. Installation retains the app directory while updating its contents, bundle ID, and database choice. Running the installer separately rejects running or unknown existing apps. A build without `--install` does not update the installed app. After rewriting Info.plist, the installer signs the staged app with an "Apple Development" certificate from the keychain (nested code first, no entitlements, no hardened runtime, no timestamp), verifies the signature and its designated requirement (bundle ID and certificate), and only then installs it. This keeps the Keychain's "Always Allow" for the API keys valid across rebuilds. Set `INKU_CODESIGN_IDENTITY` to a certificate name or SHA-1 to choose one; with no such certificate the app is installed unsigned as before. The built app before installation stays unsigned.

To install an already built app against an existing trial database, pass its absolute path to the [installer](scripts/install-macos.py):

```sh
python3 apple/scripts/install-macos.py \
  --app apple/build/macOS/DerivedData/Build/Products/Release/Inku.app \
  --database /absolute/path/to/inku.sqlite
```

The database is not copied or moved. Its path is retained in the `InkuDatabasePath` bundle setting, so Dock launches use the same database. An explicit `--database` launch argument takes precedence.

## Normal use and an isolated trial

Batch takes one description per work on each line. Full-width history, previous-run resume information, next conditions, and the new-batch action follow the editor. New batches offer no DDL input. The model row's Change button opens service-grouped cards for shared Stage 1/2 selection; choose a draft and Confirm to apply it. Cancel and close retain the original selection. An enabled registered LLM is required; an unknown default waits for selection. The color dialog offers an automatic-description card followed by catalogs with ten color samples. Confirm or close applies the draft; Cancel discards it. There is no random choice.

Check sketch from life Off/On, Lift the stroke limit Off/On, and canvas, then choose Draw batch. Batch sketch is independent of Paint and does not inherit a supplied sketch. Seed is under Details; the instruction language follows the characters of the description. The start action sits immediately after conditions; narrow layouts scroll through the work area as well. Blank lines retain original numbering, long lines scroll horizontally, and ruler numbers stay inside the editor.

Explicit history restoration replaces only editor text. Interrupted-run cards show remaining rows and frozen starting conditions; resuming preserves completed works. Distinguish the currently processed line from the displayed successful work, and inspect history before explicitly retrying or skipping ambiguous rows. When no batch work has been observed, the selected saved work remains on the right.

During a batch, use the description/batch tabs, screen navigation, history strip, saved-work generation information, and Settings tabs. Selecting history or a previous successful row pins its display; another completed row or returning to the screen does not change that selection. Explicitly starting or resuming a batch follows the latest result. Use the star below the canvas to star or unstar the displayed saved work. Saving targets the work shown at the click and cannot move to the next successful work. New drawing, edit commits, imports, other work mutations, and batch conditions remain locked. Ordinary settings saves apply to future runs; change API keys, personal connections, plugins, database restore/backup, and result-file logging after processing ends.

Failed batch rows retain the recorded processing stage, cause, attempt number, and diagnostic code. Drawing logs and generation information can distinguish token counting from generation and other failed operations in new records. Older operations remain unknown, and an unconfirmed response does not prove a request was never sent. Communication sessions are recreated per attempt, but the underlying connection-loss cause and resolution still require runtime verification.

The Release Universal app containing batch browsing and connection-loss changes has completed the build for both architectures with minimum macOS 14, the fixed-app update, and normal launch. The same database path, incu icon, and Dock registration are retained. Test execution, native-screen operation acceptance, and connection-loss resolution with a real provider remain unverified. See the 2026-10-05 Universal build, connection-loss diagnostics, and batch-browsing sections in the [Swift specification](SWIFT_SPEC.md).

The initial input is direct English DDL, so generation can be tried without a model connection. OpenAI API Platform, Claude API, Gemini API, NVIDIA NIM, Ollama, and Ollama Cloud are supplied as default connections, with missing entries added once to older settings. Existing URLs and model selections are preserved, and deleted default connections stay deleted after restarting.

For description input, choose a service card in Settings → Model settings. Use Select models to search and edit purposes and usage, then save. Cancellation discards edits. Fetch model list explicitly contacts that service and saves new candidates; it is disabled while edits are unsaved. Rename, service memo, and addition open separate sheets.

Open Connection settings to enter any required API key yourself and save it to Keychain using the adjacent Save button. Configured keys are hidden; to replace one, confirm Remove… before saving a new key. URLs and rate limits each have their own Save button. Drawing defaults and token caps are committed through Drawing defaults → Save defaults. Ollama initially uses `http://localhost:11434/v1` on this Mac; change that URL for another host. Multiple API services can be registered; Stage1/Stage2 share the drawing model. Launching, adding presets, or saving connection settings alone sends no LLM request. Disabling a model retains existing references and works, but the next description drawing requires an enabled LLM model.

Choose the next service/model in the creation screen's next drawing conditions. This does not change saved Settings defaults or running batch/demo requests. Compact conditions and a details popover are separate from This work's provenance, and Paint/Stop remain outside the input scroll area. Captions, star/marks, hash, replay comparison, generation information, export, clipboard, and presentation beneath the canvas act on the displayed work. The sketch from life and instructions below them let you read that saved work’s sketch, edit its DDL, or draw again from its instructions. Edit opens an independent DDL draft; Cancel leaves the shown work unchanged. Command-N creates a new work, Command-O imports DDL, Command-comma opens Settings, Command-1 through 4 navigate screens, and Shift-Command-E opens export. Library checkboxes are distinct from the displayed work; creation exports its displayed saved work.

Generation information pins the saved work when opened and offers Details, Prompts, and Score (JSON). Models/seeds/colors/canvas/SVG structure/hashes/versions/batch source line/comment and measurements, prompt disclosure/copy, and numbered Score/copy are read-only. Older unrecorded fields, an unsent stage, loading, and failed reads remain distinct; current settings never fill them in. The native Stage 1 prompt base digest is also Not recorded. Tabs and Reload change neither Creation selection nor works and send no provider request.

Presentation browses the captured saved work through independent history and preserves Creation input and selection when closed. Hash copy returns the complete digest without its leading domain prefix. A failed unread-word reload also keeps its earlier list and reason.

Library preview preserves inputs in Paint. Open in Paint explicitly switches works, and closing preview returns to the full-width list. Lineage supports branch expansion and a map that restores the normal browsing position when closed. The canvas mouse wheel zooms, recentering at 100% or less. Choose the next canvas by shape and intent; ordinary Saijiki browsing is reference-only. Tooltips have a toggle in the left rail. Edit drawing limits in Settings and choose Save changes to apply them to new works.

Settings → Limits also edits the generated-SVG ceiling from 1 to 32 MiB, with 12 MiB as the default and recommendation. Oversized attempts remain failures with their attempted limit and do not save a work. Stored-work display and export use a separate 64 MiB envelope.

Open Model suitability and use in Creation or model settings to read Server evaluations/purposes/comments separately from service-discovered information. Unregistered services/models receive no guessed rating. During a call, stage, requested model, attempts, and elapsed time appear; unavailable usage is Not recorded. Stop freezes time, and New clears the previous card.

Measured model calls in Creation shows actual call time and reported tokens for ordinary APIs and Personal ChatGPT, separating the underdrawing, composition, and hole completion. Saved works and replay comparison read saved metrics, preserving explicit zero versus missing usage. To capture bodies during development, launch with `INKU_DEVELOPER_MODE=1` and enable Record provider input and output when drawing in Settings. Capture is off by default. A developer disclosure reads locally stored bodies. A pre-send save failure prevents the request; partial replies are marked incomplete, and endpoints, headers, and credentials are excluded. The [Swift specification](SWIFT_SPEC.md) defines these boundaries.

Saved-work actions offer Change description and Redraw with/without sketch to draw a new child of that work. Direct-DDL and committed DDL-edited works cannot return to description authority. The catalog chooser shows color names, HEX values and explanations before applying the next generation settings. Import one DDL file through the standard panel or a window drop to update an unsaved creation draft.

Edit drawing parameters compares one/four composition or reading options and one word-based touch option, saving only selected options as children. Preparing or enlarging an option does not change the displayed work or normal history. New variation is unavailable; old saved works and provenance remain readable. Stop/discard and adoption are separate. Adopt or discard unsaved options before moving to model Settings. Confirming the DDL/composition model chooser saves only the Stage 2 default and preserves the parent's Stage 1 provenance.

Work-menu description/sketch/model reinterpretation uses the saved origin and authority. Direct DDL hides these actions; committed edited DDL shows the reason for a description lock. Loading or missing saved conditions are not guessed to be description work. Cancelling the dedicated DDL editor leaves the saved parent unchanged; confirmation saves only the new child. DDL work with an empty description uses the first DDL line as its display title without filling in source content.

The work menu has the Web's three groups and ten items; the AI refinement process and the juxtaposition were removed on 2026-11-13. The colophon explicitly chooses a registered image-capable model. Colophon generation confirms the fixed root-to-displayed-work path and generation count, then immediately appends and saves a successful reading without editing an existing original. Model comparison accepts up to four enabled LLMs. The ordinary drawing-model dialog confirms or discards thinking-display preferences with its draft, but does not use this setting to control provider reasoning.

Changes to format, size, card, or animation in export apply only to that export. Save defaults and PNG templates in Settings. Clipboard settings choose image/card and heights 256–4096 pixels in steps of 64. Tips use bundled Server Japanese/English copy and describe each star/mark/hash/lineage button independently. The export mark is local and does not publish a work to a group.

Demo freezes starting conditions and separates the description model from the drawing model, generated prose/completed instructions, and elapsed/remaining/next-wait time. History saving, file saving, and explicitly saving the current work are distinct. Token counts cover recorded drawing calls; description-generation tokens are unrecorded. Duration prevents starting another work while an in-flight operation retains its core deadlines. After Stop, inspect history for saved results. Invalid older snapshots are not automatically repaired or resent.

Model settings' Rate limits controls requests per minute (RPM), input tokens per minute (TPM), and requests per day (RPD). Adjacent explanation buttons describe their scope and daily reset. Zero disables a limit; the standard Gemini service defaults to 30/16,000/14,400 when unset. Use whole numbers from zero through 1,000,000,000 according to your plan. Drawing/retry reservations are durable in SQLite. Restarting or restoring an older DB backup cannot reset today's budget/cooldown, and waiting counts toward the attempt deadline.

The database is stored in the application's Application Support directory. Ordinary provider settings are stored beside it in `providers.json`; API keys are separate Keychain items. SQLite backup contains works, lineage, executions/ACKs/snapshots, comments/marks, colophons, unread words, and request budgets. It does not back up adjacent settings JSON or Keychain items.

Automatic backup settings show destination, last success, next schedule, retained generations, dates, and sizes. Reload status reads existing state without creating a backup. Read/backup failures keep their causes; work restoration and status inspection are separate operations. Successful work-DB restoration closes library preview, discards Demo/Batch observations and temporary Creation/presentation works, and rereads library state, generations, and the selection position from the restored DB.

To try the application with a temporary database, pass `--database` to its executable:

```sh
preview_dir="$(mktemp -d)"
apple/build/macOS/DerivedData/Build/Products/Release/Inku.app/Contents/MacOS/Inku \
  --database "$preview_dir/inku.sqlite"
```

This changes the database location and adjacent provider JSON location. Keychain remains independent. Reading saved work does not recompile DDL or regenerate its stored SVG. Ordinary Replay compares the stored SVG with the current engine's recreation without changing saved work, history, or lineage. Replay with next conditions saves a new child.

## Shared packages and iOS artifacts

`Packages/InkuCore` provides owned `Data` APIs and generated bindings, `Packages/InkuHost` provides provider transport/execution actors, `Packages/InkuPersistence` provides GRDB/SQLite, `Packages/InkuExport` handles saved SVG/PNG/DDL/cards/sheets/animation, and `Sources/InkuUI` provides native screens/app state. Swift source does not duplicate core semantics.

To generate only the shared Rust artifact, run the following. Direct Swift package builds also require artifact generation first.

```sh
apple/scripts/build-core.sh macos
```

For iOS artifacts, add the targets and select `all`:

```sh
rustup target add --toolchain 1.99.1 aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
apple/scripts/build-core.sh all
```

The XCFramework keeps macOS arm64/x86_64, iOS arm64 device, and iOS arm64/x86_64 simulator in separate variants. Slices from different platforms are never combined with lipo. `Packages/InkuCore/Artifacts/build-manifest.json` records the product commit, core source fingerprint, toolchain/generator, archive hashes, profile, and deployment minimums. Running `macos` again replaces the artifact with a Mac-only version, so run `all` before an iOS build.

The Rust artifact includes Skia for showing works (`core/crates/inku-display`, feature `display`). `build-core.sh` keeps a copy of each target's Skia prebuilt binaries in `~/Library/Application Support/inku/build-cache/skia-binaries/` and checks it against `core/crates/inku-display/skia-binaries.sha256` on every build, fetching from GitHub only when the copy is missing (`scripts/skia-binaries.sh`). A copy that does not match stops the build. CI and the Server build do not use this feature and never fetch Skia. Run the Skia tests on macOS with:

```sh
SKIA_BINARIES_URL="$(scripts/skia-binaries.sh aarch64-apple-darwin)" scripts/rust-toolchain.sh test --locked -p inku-display --features skia
```

On Apple silicon, zoomed windows are drawn with Skia's Graphite by `inku-display-gpu` (`core/crates/inku-display-gpu`, feature `graphite`), a separate process bundled with the app. `build-core.sh` builds it for arm64 into `apple/scripts/.build/core/display-gpu/`, and Xcode copies it into the app's `Contents/MacOS/`. No published Skia prebuilt includes Graphite, so build it once with `scripts/skia-graphite-binaries.sh` into the cache first (it needs the Command Line Tools with the macOS 26.5 SDK, fetches ninja at a pinned version and SHA-256, and takes about a minute). Compare the SHA-256 it prints with `core/crates/inku-display-gpu/skia-binaries.sha256` and replace the line if it differs. `build-core.sh` only checks and uses that copy: without it the build stops, and it never compiles Skia. Run the drawing process's tests on macOS with:

```sh
scripts/skia-graphite-binaries.sh
SKIA_BINARIES_URL="$(scripts/skia-binaries.sh --with-local aarch64-apple-darwin)" scripts/rust-toolchain.sh test --locked -p inku-display-gpu --features graphite,skia-safe/no-compile
```

The work area's display (Skia) is checked, once the Rust artifact is prepared, with AppCheck `--display-only <SVG path>` and `--canvas-detail-only`. The first takes the SVG of one work inside the support table (for example `core/crates/inku-display/tests/data/public/p07.svg`). The work must take at least 0.5 s to draw as a 4096 px whole and as a deep zoomed window; with a lighter work the check stops and says it cannot judge the switch, because a switch itself costs about 0.13 s. It checks that the painter is Skia, that the whole and the window joined from tiles match the one-piece picture, that a work outside the table stops without resvg and leaves one line and a copy of its SVG in the failure log, that switching works while drawing neither keeps the new work waiting nor leaves the progress mark behind, and that the finished image joined in the core keeps its pixels after the composite and frees them with the last image (these windows are drawn on the CPU). On Apple silicon it also checks, with `inku-display-gpu` (`--display-gpu-helper <path>`, else `INKU_DISPLAY_GPU_HELPER`, else the one `build-core.sh` built), that a 4x window is drawn in one piece, that a work without noise gets the same window as on the CPU (the pixels across the pipe), and that a drawing process that ends leaves one line in the failure log, is not started again for the same work, and is started again and draws for the next work. Each run of that check leaves one macOS crash report for `inku-display-gpu`. The second checks that a zoomed window is planned at the screen's pixel density and inside the core's limits.

```sh
swift run --package-path apple InkuAppCheck --display-only core/crates/inku-display/tests/data/public/p07.svg
swift run --package-path apple InkuAppCheck --canvas-detail-only
```

Baking and keeping thumbnails is checked with `--thumbnails-only <SVG path>`. It puts works in a temporary database and checks that the launch pass bakes 512px-wide PNGs into `thumbs.sqlite` beside it, that the next launch reads them without drawing, that only a work with a changed source is baked again, that a work shown with nothing stored is drawn on the spot and stored, that a saved work is baked, that a work deleted for good loses its thumbnail, and that a store that cannot be opened is replaced by an empty one.

```sh
swift run --package-path apple InkuAppCheck --thumbnails-only core/crates/inku-display/tests/data/public/p07.svg
```

Direct Swift package builds use committed references and require prepared Rust artifacts and pinned dictionaries. Ordinary preparation does not refresh references:

```sh
uv sync --project server --frozen
python3 apple/scripts/prepare-meter-resources.py
```

Focused UI-difference selectors are `--library-browsing-only`, `--lineage-presentation-only`, `--ddl-editor-cancel-only`, `--drawing-limits-editing-only`, and `--canvas-wheel-only`. They use isolated databases for previews, comments, lineage restoration, cancellation, and saved limits. The wheel check covers scale and position calculations only; actual native events and appearance require separate review.

Additional AppCheck selectors are `--provider-progress-only` and `--model-guidance-only`. The former uses mocks/shared Rust for retry presentation, clocks, Stop, and late callbacks. The latter uses generated Server evaluations and temporary SQLite for suitability, unknown boundaries, and preserved selections/snapshots. Neither calls a real provider.

Composition checks use `--composition-host-only` and `--composition-progress-only`. The host check uses real Rust, mocks, and temporary SQLite for effects, pinned Stage 1 model/cap, schema, saves, finite retry/fallback, and legacy settings/saved-Score replay. Progress covers stage clocks, retries, Japanese/English text, prompt-history separation, and Stop. `--composition-personal-plan-gate-only` checks only the final Personal ChatGPT routing refusal with a valid unconnected UUID and empty temporary vault, without actual HTTP, OAuth, or Keychain access.

The focused request-budget check is `swift test --package-path apple/Packages/InkuHost --filter ProviderRateLimitChecks/testDurableAdmissionDeadlineAndRetryAccounting`. Temporary SQLite, mock HTTP, and a fake clock cover concurrent reservations, deadline/day/input limits, legacy import, and backup/restore without real providers, credentials, or the ordinary work DB.

Bounded CLI checks use `apple/scripts/check-core.sh` and `swift run --package-path apple InkuAppCheck` after preparing artifacts and pinned dictionaries. Select only the check needed for a concrete failure. Model selection separates defaults/captured requests; work editing covers saved parents, sketch, DDL authority and cancellation; replay comparison checks provider-free persistence/display preservation. Other selectors include `--authoring-only`, `--comparison-only`, `--automation-only`, `--plugin-only` and `--raster-only <SVG path>`. The older `--refinement-only` no-op-variation check describes a past implementation and does not establish acceptance after new variation was retired. Native screens, real providers and devices need separate evidence.

#### Direct DDL and Another composition without a connection or model selection

`swift test --package-path apple --filter OfflineDDLTests` exercises Mac and iPhone defaults with separate temporary databases. The test provider and HTTP client reject all traffic and both call counts must be zero.

For the UI check, start with a fresh iOS simulator and an isolated Mac environment. Leave providers unconfigured, stay signed out and select no model. Run this check before selecting a mock model.

1. Create new instructions for `「月」（横0.1、縦0.2）に、半径0.03の青の円を1個置く。` and `画面の横0.4、縦0.5の位置に、半径0.03の青の円を1個置く。` separately. Verify that both drawings are saved.
2. Request another composition. The quoted phrase without a placement record should show only the reason. The older point syntax should produce a candidate with the same instructions and a different composition seed.
3. Draw the `ranges` example from `OfflineDDLTests`. Choose the principled mode and check that the candidate has different ranges. Keep unread words and unplaced phrases out of the device examples.

`--image-opus-only` sends a request to a real provider API and may incur charges. `--refinement-only` no longer checks retired refinement kinds.

AppCheck options still in use (2026-12-04, after step 5d). "Sends" means a request to a real provider API. A row marked "fails" names the reason; every other row passes on the current main.

| Option | What it checks | Sends |
|---|---|---|
| `--laws-colors-host-only` | Laws and colors stages through the real core, fallback, saved prompts and metrics | no |
| `--colors-ground-host-only` | The chosen ground reaches the host and replays unchanged | no |
| `--composition-host-only` | Composition reading, save, retry and fallback with the real core | no |
| `--provider-settings-core-only <cases.json>` | Shared provider settings cases and the isolated migration (pass `server/tests/data/provider-settings-cases.json`) | no |
| `--catalog-reading-host-only` | Catalog reading choice and prompts saved with the work | no |
| `--history-model-name-only` | Shared history model-name cases | no |
| `--library-parity-only` | History strip tile states while a search is read | no |
| `--saijiki-v3-only` | Saijiki v2 and v3 exports migrate to v4 | no |
| `--saijiki-v3-display-only <fresh folder>` | The 11 tool words draw and pass display support (the folder must not hold `works.sqlite`) | no |
| `--replay-comparison-only` | Replay compares SVGs without saving, selecting or changing history | no |
| `--saved-output-availability-only` | Saved prompt journals are reported recorded, not recorded or unavailable | no |
| `--png-preferences-parity-only` | PNG and animation export preferences | no |
| `--automation-only`, `--comparison-only`, `--authoring-only`, `--plugin-only`, `--raster-only <SVG path>` | Batch, comparison, authoring, plugin and raster paths | no |
| `--lineage-presentation-only` | Lineage routes, map return, export scopes, detach | no |
| `--provider-progress-only`, `--model-guidance-only`, `--composition-progress-only` | Progress presentation and model suitability | no |
| `--display-only <SVG path>`, `--canvas-detail-only`, `--thumbnails-only <SVG path>`, `--exhibit-only` | Display (Skia), zoomed windows, thumbnails and the exhibition (silent, in a visible window) | no |
| `--tooltips-leftovers-only` | Tooltip parity with the Web and the leftover UI items | no. The table covers the Web's 229 sites (212 matched, 17 excluded); 1 of the excluded sites is the title of a work that cannot be edited, a state the single-user app does not have. |
| `--fanout-demo-parity-only` | Demo interval boundaries and next-four layout candidates | no. Fails before step 5d: "Layout fixture did not prepare four" |
| `--image-opus-only` | One real image run | yes (real provider, may incur charges) |

Retired in step 5a: `--saved-context-upgrade-dry-run`, `--saved-variants-inventory`, `--work-identity-inventory`, `--read-and-draw-replay-only`. Options not listed here are kept for a concrete failure and are not part of the routine set.

### The iPad and iPhone app

The iOS app (target `InkuIOS`, bundle ID `app.inku.ios`, iOS 18 or later) installs on iPad and iPhone. On iPad it opens the same screens and menus as the Mac in one window. The iPhone opens the library, where you can draw from words or a photo you take. You can watch a work being drawn, read its instructions and the saijiki, branch new works from it, play its music, and share it. Editing instructions, searching, and exporting are done on Mac and iPad. See [Using the iPhone app](../manual/en/iphone-app.md) for instructions and the [Swift specification](SWIFT_SPEC.md) for implementation details.

Run the following from the product repository root to build the app unsigned for the iOS Simulator. The build uses no Apple account, Team, or certificate. Add the iOS targets first with the `rustup target add` command above.

```sh
apple/scripts/build-ios.sh Release
apple/scripts/build-ios.sh Debug --run
apple/scripts/build-ios.sh Release --run "iPad Pro 11-inch (M5)"
```

The first argument is `Debug` or `Release`. The script runs `build-core.sh all` first only when the iOS Rust artifact is missing or older than the current source. `build-macos.sh` always rebuilds the artifact as a Mac-only one, so building iOS after a Mac build rebuilds the artifact again. As on the Mac, a version and build number are allocated for every build. Building `InkuIOS` directly from Xcode stops, because it has no such allocation.

`--run` starts a simulator device without opening Simulator.app, installs and launches the built app, and checks after 10 seconds that the app is still running. The default device is `iPad Pro 11-inch (M5)`; add a name to use another device (such as `"iPhone 18 Pro"`). When two simulators share a name, the booted one is used.

`--device` installs on a connected physical iPad or iPhone. Pass the signing Team ID in the `INKU_IOS_TEAM` environment variable; it is never written into the checkout. Sign in to that team in Xcode and turn on Developer Mode on the device. After the first install, trust the developer on the device under Settings > General > VPN & Device Management. An iPhone can be reached by cable or over the same network (over the network it sometimes drops right after connecting; installing again works).

```sh
INKU_IOS_TEAM=<Team ID> apple/scripts/build-ios.sh Release --device
INKU_IOS_TEAM=<Team ID> apple/scripts/build-ios.sh Release --device "iPad 9"
INKU_IOS_TEAM=<Team ID> apple/scripts/build-ios.sh Release --device "iPhone 14 Pro Max"
```

Install Release builds on devices. A Debug build crashed on an iPad 9 (iPadOS 27.2) while drawing its first screen: unoptimized Swift decodes the creation screen's deep SwiftUI type names at run time and exhausts the device's main-thread stack, which is smaller than the simulator's (2026-11-09).

A UDID or name after `--device` selects that device; without one, the only connected device (iPad or iPhone) is used; name one when several are connected. Xcode's automatic signing creates or reuses the team's development profile. By default the installed app's data is neither read nor copied: the app is installed as it is. A copy is taken only for a migration the author names (the author's rule, 2027-01-02), by adding `--backup` to `--device` (`--backup` alone is refused). With `--backup`, when the app is already installed, its `Library/Application Support` is first copied to `<backups>/<UDID>/<date-time>/` (the next start after an install can migrate the database). When the device's data cannot be read, it is read again; after three failures the script stops and installs nothing. `<backups>` is `INKU_IOS_DEVICE_BACKUPS` (an absolute path outside the checkout), or by default `~/Library/Application Support/Inku Development/ios-device-backups`; never the checkout itself, whose ignored files go with a removed worktree. With `--backup`, a device gets at most one copy a day: when it already has one from today, nothing is copied. After a new copy, the oldest are removed so that the newest two remain (the author's rule, 2026-11-15; a copy named with a note such as `-before-check` counts as one; `apple/scripts/device_backups.py`). With or without `--backup`, the app is installed and launched with `devicectl`, and the script checks that it is still running 10 seconds later.

Works and settings are stored in `app.inku.ios/` under the app's Application Support (the Mac keeps `app.inku.macos/`). An iOS app cannot start another program, so zoomed windows are drawn on the CPU in tiles (as on Intel Macs). The Mac's screens and behavior are unchanged. The Image tab has "Take Photo" (on devices with a camera) and "Choose from Photos". The features iPad does not show yet and the differences from the Mac are in the "2026-11-07 The iOS (iPad) app" section of the [Swift specification](SWIFT_SPEC.md).
