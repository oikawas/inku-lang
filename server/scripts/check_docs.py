"""Check published Markdown invariants before merging documentation changes.

Run it from ``server/``:

    uv run python scripts/check_docs.py

The gate compares the Japanese originals with their English counterparts,
checks that published links stay within published paths, applies the English
glossary, checks that the macOS notices were written from today's locked
inputs, and checks the registered 3D viewer's Score and render engine versions. It
reports source locations for actionable fixes.

**Declared exceptions are the point.** Where the two versions legitimately
differ, say so in ``PAIRS`` with a reason. An undeclared difference fails. This
mirrors ``test_saijiki_golden.py``: the fixture is not regenerated, the
difference is declared.
"""

from __future__ import annotations

import pathlib
import re
import subprocess

SERVER_DIR = pathlib.Path(__file__).resolve().parents[1]
REPO_ROOT = SERVER_DIR.parent

HEADING = re.compile(r"^(#{1,6})\s+\S")
# Markdown inline links. Bare autolinks and reference definitions are not used
# in these documents, so one pattern covers them.
LINK = re.compile(r"\[[^\]]*\]\(([^)\s]+)")
# A document named in prose inside backticks. Restricted to `.md` on purpose:
# the failure this catches is a published document naming a private one, and
# widening it to every extension drags in generated paths (`cli/out2/...`) that
# are absent by design.
PROSE_DOC = re.compile(r"`([A-Za-z0-9_][A-Za-z0-9_./-]*\.(?:ja\.)?md)`")
VERSION_MARK = re.compile(r"v[0-9]+\.[0-9]+\.[0-9]+|Builds?[ \t]+[0-9]+")

# Root changelog entries are already paired by their ### headings. Their prose
# translates Build ranges idiomatically: Japanese may say ``Build 777 / 778``
# where English says ``777, 778`` under the same entry. I-326 confirmed that a
# repeated ``Build`` token is not evidence that the underlying record is absent.
VERSION_PARITY_EXEMPT = frozenset({"CHANGELOG.ja.md"})

# (japanese, english, mode, reason the two may differ | None)
#
# mode "shape"    -- the full sequence of heading levels must match. Use it for
#                    documents that are written as one text and translated.
# mode "sections" -- only the number of top-level (##) sections must match. Use
#                    it for append-only logs, where each entry was written in
#                    both languages at the time and the inner structure was
#                    never mirrored. It still catches a whole record present in
#                    one language and missing in the other, which is the way
#                    these documents actually break.
# mode "entries"  -- only the number of ### entries must match. For the
#                    changelogs, where an entry's body is written independently
#                    in each language but every version must appear in both.
PAIRS: tuple[tuple[str, str, str, str | None], ...] = (
    ("README.ja.md", "README.md", "shape", None),
    ("persistence/README.ja.md", "persistence/README.md", "shape", None),
    ("apple/README.ja.md", "apple/README.md", "shape", None),
    ("apple/SWIFT_SPEC.ja.md", "apple/SWIFT_SPEC.md", "sections", None),
    ("PLUGIN.ja.md", "PLUGIN.md", "shape", None),
    (
        "docs/spec/render-engine-history.ja.md",
        "docs/spec/render-engine-history.md",
        "shape",
        None,
    ),
    # Split out of the README on 2026-07-28 so the Quick Start rises out of the
    # bottom quarter of the page. Each of these was one section of the README
    # and is translated as one text, so "shape" is the right level here too.
    ("docs/guide/gallery.ja.md", "docs/guide/gallery.md", "shape", None),
    (
        "docs/guide/how-it-works.ja.md",
        "docs/guide/how-it-works.md",
        "shape",
        None,
    ),
    ("docs/guide/revision.ja.md", "docs/guide/revision.md", "shape", None),
    ("docs/guide/chatgpt-plan.ja.md", "docs/guide/chatgpt-plan.md", "shape", None),
    ("docs/guide/docker-desktop.ja.md", "docs/guide/docker-desktop.md", "shape", None),
    ("docs/guide/android-apk.ja.md", "docs/guide/android-apk.md", "shape", None),
    # Public architecture documentation. The Japanese files preserve the
    # design account; the English files follow the project glossary. All pairs
    # are maintained section for section.
    ("docs/architecture/README.ja.md", "docs/architecture/README.md", "shape", None),
    (
        "docs/architecture/evidence-inventory.ja.md",
        "docs/architecture/evidence-inventory.md",
        "shape",
        None,
    ),
    (
        "docs/architecture/system-context.ja.md",
        "docs/architecture/system-context.md",
        "shape",
        None,
    ),
    (
        "docs/architecture/runtime-containers.ja.md",
        "docs/architecture/runtime-containers.md",
        "shape",
        None,
    ),
    (
        "docs/architecture/ddl-processing-pipeline.ja.md",
        "docs/architecture/ddl-processing-pipeline.md",
        "shape",
        None,
    ),
    (
        "docs/architecture/server-components.ja.md",
        "docs/architecture/server-components.md",
        "shape",
        None,
    ),
    (
        "docs/architecture/client-boundaries.ja.md",
        "docs/architecture/client-boundaries.md",
        "shape",
        None,
    ),
    (
        "docs/architecture/data-history-lineage.ja.md",
        "docs/architecture/data-history-lineage.md",
        "shape",
        None,
    ),
    (
        "docs/architecture/operations-security.ja.md",
        "docs/architecture/operations-security.md",
        "shape",
        None,
    ),
    (
        "docs/architecture/change-impact-map.ja.md",
        "docs/architecture/change-impact-map.md",
        "shape",
        None,
    ),
    (
        "docs/architecture/known-differences.ja.md",
        "docs/architecture/known-differences.md",
        "shape",
        None,
    ),
    # Added 2026-08-17: the pipeline deep dive and the ruled improvement plan.
    (
        "docs/architecture/description-to-svg.ja.md",
        "docs/architecture/description-to-svg.md",
        "shape",
        None,
    ),
    (
        "docs/architecture/future-plan.ja.md",
        "docs/architecture/future-plan.md",
        "shape",
        None,
    ),
    ("SETUP.ja.md", "SETUP.md", "shape", None),
    ("PROJECT_CONTEXT.ja.md", "PROJECT_CONTEXT.md", "shape", None),
    (
        "android/ANDROID_SPEC.ja.md",
        "android/ANDROID_SPEC.md",
        "sections",
        None,
    ),
    # The two files correspond section for section as of 2026-08-02, with
    # Japanese still canonical. §17 was the last one left: it carried the
    # open-items list, whose live entries are now filed in the issue ledger
    # (I-097 through I-101), so the section became a pointer in both languages
    # and the pair needs no exception any more.
    ("SPEC.ja.md", "SPEC.md", "shape", None),
    # The Japanese version was written on 2026-08-02, so the pair needs no
    # exception any more. The 2026-07-28 ruling that made this inventory
    # English-only was withdrawn the same day.
    (
        "docs/spec/implementation-status.ja.md",
        "docs/spec/implementation-status.md",
        "shape",
        None,
    ),
    # manual/ was outside this check until 2026-08-05, and the two languages
    # drifted eleven days apart in last-modified time before anyone noticed.
    # Each document is translated as one text and corresponds section for
    # section, so "shape" is the right level here, as it is for the README.
    ("manual/ja/README.md", "manual/en/README.md", "shape", None),
    ("manual/ja/image-creation.md", "manual/en/image-creation.md", "shape", None),
    ("manual/ja/ddl-reference.md", "manual/en/ddl-reference.md", "shape", None),
    ("manual/ja/cli-reference.md", "manual/en/cli-reference.md", "shape", None),
    (
        "manual/ja/cli-reference-for-ai.md",
        "manual/en/cli-reference-for-ai.md",
        "shape",
        None,
    ),
    (
        "manual/ja/application-install.md",
        "manual/en/application-install.md",
        "shape",
        None,
    ),
    (
        "manual/ja/server-configuration.md",
        "manual/en/server-configuration.md",
        "shape",
        None,
    ),
    ("manual/ja/revision-history.md", "manual/en/revision-history.md", "shape", None),
    # Split on 2026-07-28. The current file carries v2.5.0 onward and the two
    # languages hold the same 30 entries, so this pair needs no exception any
    # more: every new version must land in both. The backlog did not vanish --
    # it moved into the two archives below, where it is now countable.
    ("CHANGELOG.ja.md", "CHANGELOG.md", "entries", None),
    (
        "docs/history/changelog-v1.72-v2.4.ja.md",
        "docs/history/changelog-v1.72-v2.4.md",
        "entries",
        None,
    ),
    (
        "docs/history/changelog-v0.1-v1.71.ja.md",
        "docs/history/changelog-v0.1-v1.71.md",
        "entries",
        None,
    ),
)

# The words GLOSSARY.md §5-1 forbids anywhere, restricted to the four that can
# occur in a document. ``fluctuation``, ``jitter`` and ``okugaki`` are forbidden
# there too and stand at zero in all checked documents today, but SPEC may yet
# explain ``okugaki`` as a concept name and ``jitter`` is a drawing term, so
# adding them is a separate decision with its own measurement behind it.
#
# The §5-2 *restricted* words (``image``, ``prompt``, ``generate``, ``create``,
# ``render``) are deliberately absent: they are legitimate in technical prose,
# and a mechanical net over documents would report them by the hundred until
# nobody read the output.
FORBIDDEN_WORDS: tuple[str, ...] = ("artwork", "palette", "AI-powered", "magic")

# Documents excluded from the terminology check by the author's ruling of
# 2026-08-09: a changelog is a frozen record, and one of its entries quotes the
# forbidden word as the mistake it is recording. **This is "decided not to
# look", not "no need to look"** -- so the list is named here rather than left
# implicit, and ``test_terminology_gate.py`` asserts each of the three is out.
TERMINOLOGY_EXEMPT: frozenset[str] = frozenset(
    {
        "CHANGELOG.md",
        "docs/history/changelog-v1.72-v2.4.md",
        "docs/history/changelog-v0.1-v1.71.md",
    }
)

# A span between backticks is a code identifier, and an identifier is a
# legitimate use: `Artwork` is a Kotlin enum member and `palette` is a field of
# the catalog JSON. Dropping these spans before matching is what lets the check
# ask about prose only -- see GLOSSARY.md:146, which warns against aiming for
# "zero grep hits", since that erases the legitimate uses along with the rest.
BACKTICK_SPAN = re.compile(r"`[^`]*`")
FORBIDDEN = re.compile(
    r"\b(?:" + "|".join(re.escape(word) for word in FORBIDDEN_WORDS) + r")s?\b",
    re.IGNORECASE,
)

def _tracked() -> set[str]:
    out = subprocess.run(
        ["git", "ls-files"], cwd=REPO_ROOT, check=True, capture_output=True, text=True
    ).stdout
    return set(out.split())


def _headings(path: pathlib.Path) -> list[tuple[int, int]]:
    headings = []
    fenced = False
    for line_number, line in enumerate(
        path.read_text(encoding="utf-8").splitlines(), 1
    ):
        if line.startswith("```"):
            fenced = not fenced
            continue
        if fenced:
            continue
        match = HEADING.match(line)
        if match:
            headings.append((line_number, len(match.group(1))))
    return headings


def _heading_shape(path: pathlib.Path) -> list[int]:
    return [level for _, level in _headings(path)]


def _first_heading_difference(
    ja_headings: list[tuple[int, int]],
    en_headings: list[tuple[int, int]],
    ja_name: str,
    en_name: str,
) -> str:
    index = next(
        (
            index
            for index, (ja_heading, en_heading) in enumerate(
                zip(ja_headings, en_headings)
            )
            if ja_heading[1] != en_heading[1]
        ),
        min(len(ja_headings), len(en_headings)),
    )

    def describe(name: str, headings: list[tuple[int, int]]) -> str:
        if index >= len(headings):
            return f"{name}: <no heading>"
        line_number, level = headings[index]
        return f"{name}: h{level} at line {line_number}"

    return (
        f"    first difference: heading {index + 1}\n"
        f"      {describe(ja_name, ja_headings)}\n"
        f"      {describe(en_name, en_headings)}"
    )


def check_parity() -> list[str]:
    problems = []
    for ja_name, en_name, mode, exception in PAIRS:
        ja, en = REPO_ROOT / ja_name, REPO_ROOT / en_name
        if not ja.exists():
            # Japanese is the original, so its absence is normally the error.
            # The exception is a document that is operational by ruling rather
            # than conceptual: those are written in English and owe no
            # Japanese version. Declare it, the same as an absent English one.
            if exception:
                print(f"  declared difference: {ja_name} is absent -- {exception}")
            else:
                problems.append(
                    f"missing: {ja_name} (the Japanese version is the original)"
                )
            continue
        if not en.exists():
            # A whole language version that has not been written yet is a
            # difference like any other: declare it, or it fails.
            if exception:
                print(f"  declared difference: {en_name} is absent -- {exception}")
            else:
                problems.append(f"missing: {en_name}")
            continue
        ja_headings, en_headings = _headings(ja), _headings(en)
        if mode == "sections":
            ja_headings = [heading for heading in ja_headings if heading[1] == 2]
            en_headings = [heading for heading in en_headings if heading[1] == 2]
        elif mode == "entries":
            ja_headings = [heading for heading in ja_headings if heading[1] == 3]
            en_headings = [heading for heading in en_headings if heading[1] == 3]
        ja_shape = [level for _, level in ja_headings]
        en_shape = [level for _, level in en_headings]
        if ja_shape == en_shape:
            if exception:
                problems.append(
                    f"{en_name}: the declared exception no longer applies -- the "
                    f"shapes match. Remove the reason from PAIRS.\n    was: {exception}"
                )
            continue
        if exception:
            print(f"  declared difference: {en_name} -- {exception}")
            continue
        problems.append(
            f"{ja_name} and {en_name} no longer have the same heading shape:\n"
            f"    {ja_name}: {len(ja_shape)} headings {_summarise(ja_shape)}\n"
            f"    {en_name}: {len(en_shape)} headings {_summarise(en_shape)}\n"
            f"{_first_heading_difference(ja_headings, en_headings, ja_name, en_name)}\n"
            f"    The Japanese version is the original. Update the English one to "
            f"follow it, or declare the difference in PAIRS with a reason."
        )
    return problems


def version_marks(text: str) -> set[str]:
    """Version and Build marks, normalized across English singular/plural prose."""
    return {
        re.sub(r"^Builds", "Build", match)
        for match in VERSION_MARK.findall(text)
    }


def version_mark_differences(
    ja_text: str, en_text: str
) -> tuple[set[str], set[str]]:
    """Return marks present only in Japanese and only in English."""
    ja_marks = version_marks(ja_text)
    en_marks = version_marks(en_text)
    return ja_marks - en_marks, en_marks - ja_marks


def check_version_parity() -> list[str]:
    """Check that paired documents carry the same explicit version records."""
    problems = []
    compared = 0
    for ja_name, en_name, _, _ in PAIRS:
        if ja_name in VERSION_PARITY_EXEMPT:
            continue
        ja, en = REPO_ROOT / ja_name, REPO_ROOT / en_name
        if not ja.exists() or not en.exists():
            # ``check_parity`` owns whole-file absence and its declared exceptions.
            continue
        compared += 1
        ja_only, en_only = version_mark_differences(
            ja.read_text(encoding="utf-8"), en.read_text(encoding="utf-8")
        )
        if ja_only or en_only:
            problems.append(
                f"{ja_name} and {en_name} do not carry the same version marks:\n"
                f"    Japanese only: {_summarise_marks(ja_only)}\n"
                f"    English only: {_summarise_marks(en_only)}"
            )
    print(f"  version-mark pairs compared: {compared}")
    return problems


def _summarise_marks(marks: set[str]) -> str:
    return ", ".join(sorted(marks)) if marks else "<none>"


def _summarise(shape: list[int]) -> str:
    counts = {level: shape.count(level) for level in sorted(set(shape))}
    return " ".join(f"h{level}={n}" for level, n in counts.items())


def terminology_targets() -> tuple[str, ...]:
    """The English side of every pair that is not exempt.

    Derived from ``PAIRS`` rather than listed again: a document that leaves the
    parity check must not keep a terminology check that names it by hand, and a
    pair added later is looked at without anyone remembering this list.
    """
    return tuple(en for _, en, _, _ in PAIRS if en not in TERMINOLOGY_EXEMPT)


def forbidden_hits(text: str) -> list[tuple[int, str]]:
    """Every (line number, matched word) in ``text`` outside a backtick span.

    Fenced blocks are read, unlike everywhere else in this file. The one line
    inside a fence that this catches -- the pipeline diagram in
    ``PROJECT_CONTEXT.md`` -- is prose drawn as a diagram, and skipping fences
    would leave it unchecked. Inside a fence the backticks are literal text
    rather than markup, so a genuine code sample that must print the field name
    has no way to say so; none exists today, and the way out would be a ruling
    like the declared exceptions above rather than a silent pass.
    """
    hits = []
    for number, line in enumerate(text.splitlines(), 1):
        if line.lstrip().startswith("```"):
            continue
        match = FORBIDDEN.search(BACKTICK_SPAN.sub(" ", line))
        if match:
            hits.append((number, match.group(0)))
    return hits


def check_terminology() -> list[str]:
    targets = terminology_targets()
    problems = []
    for name in targets:
        path = REPO_ROOT / name
        if not path.exists():
            # An absent English side is check_parity's report to make.
            continue
        for number, word in forbidden_hits(path.read_text(encoding="utf-8")):
            problems.append(
                f"{name}:{number}: a forbidden word in prose: {word}\n"
                f"    GLOSSARY.md §5-1 forbids it. If it names the concept, use "
                f"the canonical word ('work', 'color catalog'); if it names a "
                f"code identifier, wrap it in backticks and it stops counting."
            )
    print(f"  documents checked for forbidden words: {len(targets)}")
    return problems


def check_prose_references(tracked: set[str]) -> list[str]:
    """Reject references from published documents to unpublished documents.

    Only paths that carry a directory are considered: a bare `AGENTS.md` in
    prose is a name, not a route, and the reader is not being sent anywhere.
    """
    problems = []
    seen = 0
    for name in sorted(p for p in tracked if p.endswith(".md")):
        path = REPO_ROOT / name
        fenced = False
        for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            if line.startswith("```"):
                fenced = not fenced
                continue
            if fenced:
                continue
            for target in PROSE_DOC.findall(line):
                if "/" not in target or target in tracked:
                    continue
                seen += 1
                problems.append(
                    f"{name}:{number}: a published document names an unpublished "
                    f"document: {target}\n    Readers cannot open it. Either point "
                    f"at something published, or remove the reference."
                )
    print(f"  internal references named from published documents: {seen}")
    return problems


def check_links(tracked: set[str]) -> list[str]:
    problems = []
    docs = sorted(p for p in tracked if p.endswith(".md"))
    for name in docs:
        path = REPO_ROOT / name
        base = pathlib.PurePosixPath(name).parent
        fenced = False
        for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            if line.startswith("```"):
                fenced = not fenced
                continue
            if fenced:
                continue
            for target in LINK.findall(line):
                if target.startswith(("http://", "https://", "#", "mailto:")):
                    continue
                try:
                    resolved = _normalise(base, target.split("#", 1)[0])
                except ValueError:
                    problems.append(
                        f"{name}:{number}: relative link escapes the repository root: {target}"
                    )
                    continue
                if not resolved:
                    continue
                if not (REPO_ROOT / resolved).exists():
                    problems.append(
                        f"{name}:{number}: link to a path that does not exist: {target}"
                    )
                elif resolved not in tracked and not _inside_tracked_dir(
                    resolved, tracked
                ):
                    problems.append(
                        f"{name}:{number}: published document links to an unpublished path: "
                        f"{target}\n    It resolves on this disk but 404s on GitHub."
                    )
    return problems


def _normalise(base: pathlib.PurePosixPath, target: str) -> str | None:
    if not target or target.startswith("/"):
        return None
    joined = base / target if str(base) != "." else pathlib.PurePosixPath(target)
    parts: list[str] = []
    for part in joined.parts:
        if part == "..":
            if not parts:
                raise ValueError("relative link escapes the repository root")
            parts.pop()
        elif part != ".":
            parts.append(part)
    return "/".join(parts) if parts else None


def _inside_tracked_dir(resolved: str, tracked: set[str]) -> bool:
    prefix = resolved.rstrip("/") + "/"
    return any(name.startswith(prefix) for name in tracked)


# The macOS About window's notices are a committed snapshot written from these
# locked inputs; each records the SHA-256 of the file it was written from.
MACOS_NOTICES = "apple/Sources/InkuUI/Resources/third-party-notices.json"


def check_notice_inputs() -> list[str]:
    """Report locked inputs that changed after the macOS notices were written.

    A crate added to ``core/Cargo.lock`` reaches the macOS app, so its notices
    must be written again: I-732 added eleven crates and I-733 added libm and
    vendored kurbo and svgtypes, and the snapshot stayed behind both times
    until the macOS release check. Writing it needs the Swift package checkouts
    (``apple/scripts/build-macos-notices.py``); comparing the recorded digests
    does not.
    """
    import hashlib
    import json

    path = REPO_ROOT / MACOS_NOTICES
    if not path.is_file():
        return []
    inputs = json.loads(path.read_text(encoding="utf-8")).get("inputs", {})
    problems = []
    for name, recorded in sorted(inputs.items()):
        source = REPO_ROOT / name
        actual = hashlib.sha256(source.read_bytes()).hexdigest() if source.is_file() else "missing"
        if actual != recorded:
            problems.append(
                f"{MACOS_NOTICES}: written from another {name} "
                f"(recorded {recorded[:12]}, now {actual[:12]}); write it again with "
                "apple/scripts/build-macos-notices.py"
            )
    print(f"  locked inputs compared: {len(inputs)}")
    return problems


# The Web, macOS and Android 3D views all load the viewer registered here; its
# provenance names the core commit its WASM was built from.
DDL_3D_REGISTRATION = "web/src/lib/features/experimental-3d/installation.json"
DDL_3D_BUILDS = "web/static/experimental/ddl-3d"
SCORE_EDITIONS = "core/crates/inku-score/src/types.rs"
RENDER_SOURCE = "core/crates/inku-render/src/lib.rs"
ONPU_REFERENCE = "core/crates/inku-onpu/tests/fixtures/onpu/w02.json"
_RENDER_VERSION = re.compile(
    r'^\s*pub\s+const\s+RENDER_ENGINE_VERSION\s*:\s*&str\s*=\s*"([1-9]\d*)"\s*;',
    re.MULTILINE,
)
_EDITION = re.compile(r'Self::V\d+_\d+ => "(\d+)\.(\d+)\.(\d+)"')
_VIEWER_URL = re.compile(r"^/experimental/ddl-3d/([A-Za-z0-9][A-Za-z0-9._-]{0,63})/index\.html$")


def newest_score_edition(types_source: str) -> tuple[int, int, int] | None:
    """Return the newest edition named in ``ScoreEdition::as_str``."""
    editions = [tuple(map(int, match)) for match in _EDITION.findall(types_source)]
    return max(editions) if editions else None


def _file_at_commit(commit: str, path: str) -> str | None:
    result = subprocess.run(
        ["git", "-C", str(REPO_ROOT), "show", f"{commit}:{path}"],
        capture_output=True,
        text=True,
        check=False,
    )
    return result.stdout if result.returncode == 0 else None


def check_exhibit_engine(build: str, commit: str) -> list[str]:
    """Exhibit falls back to the original even when Score editions still match."""
    import json

    source = REPO_ROOT / RENDER_SOURCE
    current = _RENDER_VERSION.findall(source.read_text(encoding="utf-8")) if source.is_file() else []
    built = _RENDER_VERSION.findall(_file_at_commit(commit, RENDER_SOURCE) or "")
    if len(current) != 1:
        return [f"{RENDER_SOURCE}: cannot determine a unique RENDER_ENGINE_VERSION"]
    if len(built) != 1:
        return [f"{build}: cannot determine RENDER_ENGINE_VERSION at {commit[:12]}:{RENDER_SOURCE}"]
    reference = REPO_ROOT / ONPU_REFERENCE
    try:
        music = json.loads(reference.read_text(encoding="utf-8"))["provenance"]["render_engine_version"]
    except (OSError, ValueError, KeyError, TypeError):
        return [f"{ONPU_REFERENCE}: cannot read provenance.render_engine_version"]
    print(f"  Exhibit render engine: viewer {built[0]}, core {current[0]}, Onpu reference {music}")
    problems = []
    if built != current:
        problems.append(
            f"{DDL_3D_BUILDS}/{build}: viewer render engine {built[0]} differs from core {current[0]}; "
            "Exhibit would fall back to original images. Rebuild and register the viewer "
            "(experiments/ddl-3d/README.md, Web connection and distribution)"
        )
    if str(music) != current[0]:
        problems.append(
            f"{ONPU_REFERENCE}: Onpu reference render engine {music} differs from core {current[0]}; "
            "regenerate the Onpu reference fixtures and verify musical events and PCM"
        )
    return problems


def check_3d_viewer_edition() -> list[str]:
    """Report a registered 3D viewer that cannot read today's newest Score.

    I-734: Score 0.24 arrived on 2026-10-31 while the registered viewer stayed
    on a core that knew 0.23, so every newer work failed in 3D on all three
    hosts with ``invalid_score_or_version``. Its own tests still passed because
    they build against today's core; only the committed WASM lagged.
    """
    import json

    registration = REPO_ROOT / DDL_3D_REGISTRATION
    if not registration.is_file():
        return []
    url = json.loads(registration.read_text(encoding="utf-8")).get("viewerUrl", "")
    if not url:
        print("  3D viewer registered: none")
        return []
    match = _VIEWER_URL.match(url)
    if not match:
        return [f"{DDL_3D_REGISTRATION}: viewerUrl {url!r} is not a registered build path"]
    build = match.group(1)
    provenance_path = REPO_ROOT / DDL_3D_BUILDS / build / "wasm/provenance.json"
    if not provenance_path.is_file():
        return [f"{DDL_3D_BUILDS}/{build}: wasm/provenance.json is missing"]
    provenance = json.loads(provenance_path.read_text(encoding="utf-8"))
    commit = provenance.get("coreBaseSha", "")
    problems = []
    if provenance.get("coreHasLocalChanges"):
        problems.append(f"{DDL_3D_BUILDS}/{build}: built from a core with local changes")
    built_source = _file_at_commit(commit, SCORE_EDITIONS) if commit else None
    if built_source is None:
        shallow = subprocess.run(
            ["git", "-C", str(REPO_ROOT), "rev-parse", "--is-shallow-repository"],
            capture_output=True, text=True, check=False,
        ).stdout.strip() == "true"
        hint = " (this checkout is shallow: fetch the full history)" if shallow else ""
        return problems + [
            f"{DDL_3D_BUILDS}/{build}: cannot read {SCORE_EDITIONS} at core {commit[:12] or '(none)'}{hint}"
        ]
    current = REPO_ROOT / SCORE_EDITIONS
    today = newest_score_edition(current.read_text(encoding="utf-8")) if current.is_file() else None
    built = newest_score_edition(built_source)
    print(f"  3D viewer {build}: core {commit[:9]}")
    problems.extend(check_exhibit_engine(build, commit))
    if today is not None and (built is None or built < today):
        shown = ".".join(map(str, built)) if built else "none"
        problems.append(
            f"{DDL_3D_BUILDS}/{build}: reads Score up to {shown} but core writes "
            f"{'.'.join(map(str, today))}; rebuild and register the viewer "
            "(experiments/ddl-3d/README.md, Web connection and distribution)"
        )
    return problems


def main() -> int:
    print("checking that the two language versions have the same shape")
    parity = check_parity()
    print("checking that the two language versions carry the same version marks")
    version_parity = check_version_parity()
    tracked = _tracked()
    print("checking that published documents link to published paths")
    links = check_links(tracked)
    print("checking that published documents name only published documents")
    prose = check_prose_references(tracked)
    print("checking that the English follows the glossary")
    terminology = check_terminology()
    print("checking that the macOS notices were written from today's locked inputs")
    notices = check_notice_inputs()
    print("checking the registered 3D viewer against the Score and render engine")
    viewer = check_3d_viewer_edition()

    problems = parity + version_parity + links + prose + terminology + notices + viewer
    if not problems:
        print("documents are consistent.")
        return 0
    print()
    for problem in problems:
        print(f"* {problem}")
    print(f"\n{len(problems)} problem(s).")
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
