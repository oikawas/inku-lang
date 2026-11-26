#!/usr/bin/env python3
"""Compute private comparison hashes for one checkout and copied database."""

import argparse
import hashlib
import json
import os
import sys
from pathlib import Path


def digest(value):
    return hashlib.sha256(json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"),
                                     allow_nan=False).encode()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    parser.add_argument("database", type=Path)
    parser.add_argument("work", nargs=3)
    args = parser.parse_args()
    sys.path.insert(0, str(args.checkout.resolve() / "server/src"))
    os.environ["INKU_DB_URL"] = "sqlite:///" + str(args.database.resolve())
    os.environ["INKU_THUMBS_DB_URL"] = "sqlite://"
    from inku_server import db
    from inku_server import chatgpt_provider
    from inku_server.api_core import common
    from inku_server.api_core.routers.render import _saved_work_replay_request
    from inku_server.persistence.schema import HistoryRow
    from inku_server.persistence.variation_authority import VariationAuthorityStore
    from inku_server.pipeline_api import linked_source_work
    from inku_server.pipeline_candidate import PipelineBinding
    from inku_server.pipeline_defaults import default_manifest
    from inku_server.pipeline_product import ProductPipelineEffects

    path = os.environ.get("INKU_PIPELINE_CONFIG")
    binding = PipelineBinding()
    manifest = json.loads(Path(path).read_bytes()) if path else default_manifest(binding)
    effects, store = ProductPipelineEffects(binding, manifest), VariationAuthorityStore(db.engine)
    common._model_offered_to = lambda *_args, **_kwargs: True
    # Preparing a comparison must neither read a provider credential nor send.
    chatgpt_provider.pin = lambda _owner: ("rehearsal", 0)
    result = {}
    with db.SessionLocal() as session:
        owners = dict(session.query(HistoryRow.id, HistoryRow.user_id).filter(HistoryRow.id.in_(args.work)).all())
    for work_id in args.work:
        owner = owners.get(work_id)
        if not owner:
            raise ValueError("comparison work missing")
        linked = store.read_linked_history(owner, work_id)
        works = db.get_items(owner, [work_id])
        if linked is None or not works:
            raise ValueError("comparison link missing")
        work = works[0]
        _, context = effects.prepare(owner, "description", linked.history.description, {}, linked_source_work(linked))
        replay = effects.replay(owner, _saved_work_replay_request(work).model_dump(), work)
        result[work_id] = {"selected_sha256": digest(context["host_options"]),
                           "selected_fields": {key: digest(value) for key, value in context["host_options"].items()},
                           "svg_sha256": hashlib.sha256(replay["svg"].encode()).hexdigest()}
    print(json.dumps(result, sort_keys=True))


if __name__ == "__main__":
    main()
