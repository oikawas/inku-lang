use super::*;

const FIXTURE: &str = include_str!("../../../../../persistence/fixtures/workpack-minimal.inkupack");
const REFINED: &str =
    include_str!("../../../../../persistence/fixtures/workpack-refinement.inkupack");

fn as_json(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}

fn fixture_plan() -> Value {
    pack_plan(FIXTURE.lines())
}

fn pack_plan<'a>(lines: impl Iterator<Item = &'a str>) -> Value {
    let mut records = Vec::new();
    let mut counts = Value::Null;
    for (index, line) in lines.enumerate() {
        let mut result = as_json(&read_line(line.as_bytes(), (index + 1) as u64));
        if index == 0 {
            assert_eq!(result["outcome"], "header");
            counts = result["counts"].take();
        } else {
            assert_eq!(result["outcome"], "record");
            result.as_object_mut().unwrap().remove("outcome");
            records.push(result);
        }
    }
    json!({"action":"plan","counts":counts,"records":records,"existing":{}})
}

fn encode(request: Value) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    encode_line(&serde_json::to_vec(&request).unwrap())
}

fn decide(request: &Value) -> Value {
    as_json(&plan(&serde_json::to_vec(request).unwrap()))
}

#[test]
fn fixture_rows_round_trip_in_canonical_key_order() {
    let mut originally_canonical = 0;
    for (index, raw) in FIXTURE.lines().enumerate() {
        let mut expected = as_json(raw.as_bytes());
        let request = if index == 0 {
            json!({"kind":"header","exported_at":expected["exported_at"],"producer":expected["producer"],"counts":expected["counts"]})
        } else {
            let mut record = expected.clone();
            let kind = record.as_object_mut().unwrap().remove("kind").unwrap();
            json!({"kind":kind,"record":record})
        };
        let (line, error) = encode(request);
        assert!(error.is_none(), "{error:?}");
        let line = line.unwrap();
        expected.sort_all_objects();
        assert_eq!(line, serde_json::to_vec(&expected).unwrap());
        assert_eq!(
            read_line(&line, (index + 1) as u64),
            read_line(raw.as_bytes(), (index + 1) as u64)
        );
        if index != 0 && line == raw.as_bytes() {
            originally_canonical += 1;
        }
    }
    // The checked-in fixture predates canonical ordering. Verify the known
    // byte difference without changing the interoperability input.
    assert_eq!(originally_canonical, 0);
}

#[test]
fn new_duplicate_and_partial_graphs_choose_records_in_file_order() {
    let mut request = fixture_plan();
    assert_eq!(
        decide(&request),
        json!({
            "outcome":"ok","works":["work-0","work-1","work-2"],
            "node_roots":{"node-0":"node-0","node-1":"node-0","node-2":"node-0"},
            "edges":["edge-1","edge-2"],"annotations":["work-1"],"colophons":["colophon-1"],"refinements":[],"skipped":0,
            "skipped_trashed":0,"restored_edges":[]
        })
    );
    request["existing"] = json!({"works":["work-0","work-1","work-2"],
        "node_roots":{"node-0":"node-0","node-1":"node-0","node-2":"node-0"}, "parents":{}});
    assert_eq!(
        decide(&request),
        json!({"outcome":"ok","works":[],"node_roots":{},
        "edges":[],"annotations":[],"colophons":[],"refinements":[],"skipped":3,
        "skipped_trashed":0,"restored_edges":[]})
    );

    request["existing"] =
        json!({"works":["work-0"],"node_roots":{"node-0":"existing-root"}, "parents":{}});
    let result = decide(&request);
    assert_eq!(
        result["node_roots"],
        json!({"node-1":"existing-root","node-2":"existing-root"})
    );
    assert_eq!(result["edges"], json!(["edge-1", "edge-2"]));
    request["existing"] = json!({"works":["work-0"],"node_roots":{},"parents":{}});
    let result = decide(&request);
    assert_eq!(
        result["node_roots"],
        json!({"node-1":"node-1","node-2":"node-1"})
    );
    assert_eq!(result["edges"], json!(["edge-2"]));
    request["existing"] =
        json!({"works":["work-0"],"node_roots":{"node-1":"existing-root"},"parents":{}});
    let result = decide(&request);
    assert_eq!(result["works"], json!(["work-2"]));
    assert_eq!(result["annotations"], json!([]));
    assert_eq!(result["colophons"], json!(["colophon-1"]));
}

#[test]
fn tombstoned_works_return_on_their_nodes_and_stored_edges() {
    let mut request = fixture_plan();
    request["existing"] = json!({"works":[],
        "node_roots":{"node-0":"node-0","node-1":"node-0","node-2":"node-0"},
        "parents":{"node-1":"node-0","node-2":"node-1"},
        "tombstones":["node-0","node-1","node-2"]});
    assert_eq!(
        decide(&request),
        json!({
            "outcome":"ok","works":["work-0","work-1","work-2"],
            "node_roots":{"node-0":"node-0","node-1":"node-0","node-2":"node-0"},
            "edges":[],"annotations":["work-1"],"colophons":["colophon-1"],"refinements":[],"skipped":0,
            "skipped_trashed":0,"restored_edges":["edge-1","edge-2"]
        })
    );

    // A live parent stays; a new child attaches to the revived node under its stored root.
    request["existing"] = json!({"works":["work-0"],
        "node_roots":{"node-0":"node-0","node-1":"stored-root"},
        "parents":{"node-1":"node-0"},"tombstones":["node-1"]});
    let result = decide(&request);
    assert_eq!(result["works"], json!(["work-1", "work-2"]));
    assert_eq!(
        result["node_roots"],
        json!({"node-1":"stored-root","node-2":"stored-root"})
    );
    assert_eq!(result["edges"], json!(["edge-2"]));
    assert_eq!(result["restored_edges"], json!(["edge-1"]));
    assert_eq!(result["skipped"], 1);

    // The stored lineage is kept: a revived node without a stored parent gets no new edge,
    // and the stored edge to its live child gets the pack metadata back.
    request["existing"] = json!({"works":[],
        "node_roots":{"node-0":"node-0","node-1":"node-1","node-2":"node-1"},
        "parents":{"node-2":"node-1"},"tombstones":["node-1"]});
    let result = decide(&request);
    assert_eq!(result["works"], json!(["work-1"]));
    assert_eq!(result["edges"], json!([]));
    assert_eq!(result["restored_edges"], json!(["edge-2"]));
    assert_eq!(result["node_roots"], json!({"node-1":"node-1"}));

    // A tombstone counts only for a node the host also reported, and never over a work id.
    request["existing"] = json!({"works":["work-0"],"node_roots":{"node-0":"node-0"},
        "tombstones":["node-0","node-1"]});
    let result = decide(&request);
    assert_eq!(result["works"], json!(["work-1", "work-2"]));
    assert_eq!(result["restored_edges"], json!([]));
}

#[test]
fn trashed_works_are_skipped_and_counted_by_work_id() {
    let mut request = fixture_plan();
    request["existing"] = json!({"works":["work-0","work-1"],
        "node_roots":{"node-0":"node-0","node-1":"node-0"},"parents":{"node-1":"node-0"},
        "trashed":["work-1","work-2"]});
    let result = decide(&request);
    assert_eq!(result["works"], json!(["work-2"]));
    assert_eq!(result["skipped"], 2);
    assert_eq!(result["skipped_trashed"], 1);
    // A work skipped only by its node is not counted as trashed.
    request["existing"] = json!({"works":[],"node_roots":{"node-1":"node-1"},
        "trashed":["work-1"]});
    let result = decide(&request);
    assert_eq!(result["skipped"], 1);
    assert_eq!(result["skipped_trashed"], 0);
}

#[test]
fn refinement_fixture_is_canonical_and_imports_only_with_accepted_works() {
    for (index, raw) in REFINED.lines().enumerate() {
        let mut row = as_json(raw.as_bytes());
        let request = if index == 0 {
            json!({"kind":"header","exported_at":row["exported_at"],"producer":row["producer"],"counts":row["counts"]})
        } else {
            let kind = row.as_object_mut().unwrap().remove("kind").unwrap();
            json!({"kind":kind,"record":row})
        };
        let (line, error) = encode(request);
        assert!(error.is_none(), "line {}: {error:?}", index + 1);
        assert_eq!(line.unwrap(), raw.as_bytes());
    }
    let mut request = pack_plan(REFINED.lines());
    assert_eq!(decide(&request)["refinements"], json!(["work-1", "work-2"]));
    request["existing"]["works"] = json!(["work-1"]);
    assert_eq!(decide(&request)["refinements"], json!(["work-2"]));
    request["existing"] = json!({"node_roots":{"node-2":"existing-root"}});
    assert_eq!(decide(&request)["refinements"], json!(["work-1"]));
}

#[test]
fn legacy_projection_skips_refinement_lines_with_original_five_counts() {
    let mut lines = REFINED.lines();
    let mut header = as_json(lines.next().unwrap().as_bytes());
    header["counts"]
        .as_object_mut()
        .unwrap()
        .remove("refinement");
    let header = header.to_string();
    let legacy_kinds = &KINDS[..5];
    let request = pack_plan(std::iter::once(header.as_str()).chain(lines.filter(|line| {
        let row = as_json(line.as_bytes());
        legacy_kinds.contains(&row["kind"].as_str().unwrap())
    })));
    assert_eq!(decide(&request), decide(&fixture_plan()));
}

#[test]
fn refuses_orphan_duplicate_and_malformed_refinements() {
    let original = pack_plan(REFINED.lines());
    let mut request = original.clone();
    let last = request["records"]
        .as_array_mut()
        .unwrap()
        .last_mut()
        .unwrap();
    last["key"] = json!("orphan");
    last["identity"]["history_id"] = json!("orphan");
    request["existing"]["works"] = json!(["orphan"]);
    assert_eq!(decide(&request)["reason"], "refinement without work");
    let mut request = original;
    let records = request["records"].as_array_mut().unwrap();
    let n = records.len();
    records[n - 1] = records[n - 2].clone();
    assert_eq!(decide(&request)["reason"], "duplicate refinement id");
    let mut full = as_json(REFINED.lines().rev().nth(1).unwrap().as_bytes());
    // The portable drawing uses built-in DDL, so add a lock just for this test.
    full["definition_locks"] = json!([{
        "qualified_name":"fixture.circle", "version":"1", "digest":format!("sha256:{}", "0".repeat(64))
    }]);
    for (pointer, value) in [
        ("/options/route", json!("unknown")),
        ("/authority/authority", json!("unknown")),
        ("/definition_locks/0/digest", json!("0".repeat(64))),
        ("/config", json!([])),
    ] {
        let mut row = full.clone();
        *row.pointer_mut(pointer).unwrap() = value;
        let decision = as_json(&read_line(row.to_string().as_bytes(), 12));
        assert_eq!(decision["code"], "invalid", "{pointer}");
        row.as_object_mut().unwrap().remove("kind");
        assert!(
            encode(json!({"kind":"refinement","record":row}))
                .0
                .is_none(),
            "{pointer}"
        );
    }
}

#[test]
fn refinement_reader_ignores_unknown_fields_and_keeps_opaque_objects() {
    let mut row = as_json(REFINED.lines().last().unwrap().as_bytes());
    row["config"] = json!({"legacy": [1, 2]});
    row["laws_layers"] = json!({"legacy": true});
    for field in ["/options", "/authority", ""] {
        let mut future = row.clone();
        future.pointer_mut(field).unwrap()["future"] = json!(true);
        let result = as_json(&read_line(future.to_string().as_bytes(), 13));
        assert_eq!(
            result,
            json!({"outcome":"record","kind":"refinement","key":"work-2","identity":{"history_id":"work-2","saijiki":null}})
        );
        future.as_object_mut().unwrap().remove("kind");
        assert!(
            encode(json!({"kind":"refinement","record":future}))
                .0
                .is_none(),
            "{field}"
        );
    }
}

#[test]
fn refinement_saijiki_is_optional_and_readers_accept_future_editions() {
    let mut row = as_json(REFINED.lines().last().unwrap().as_bytes());
    let read = |row: &Value| as_json(&read_line(row.to_string().as_bytes(), 13));
    assert_eq!(
        read(&row)["identity"],
        json!({"history_id":"work-2","saijiki":null})
    );
    for invalid in [json!(""), json!(4), Value::Null] {
        row["saijiki"] = invalid;
        assert_eq!(read(&row)["reason"], "refinement saijiki");
    }
    row["saijiki"] = json!("inku.saijiki.v9");
    assert_eq!(read(&row)["identity"]["saijiki"], "inku.saijiki.v9");
    row.as_object_mut().unwrap().remove("kind");
    let (line, error) = encode(json!({"kind":"refinement","record":row}));
    assert!(line.is_none());
    assert_eq!(as_json(&error.unwrap())["reason"], "refinement saijiki");
    for edition in [
        "inku.saijiki.v1",
        "inku.saijiki.v2",
        "inku.saijiki.v3",
        "inku.saijiki.v4",
    ] {
        row["saijiki"] = json!(edition);
        let (line, error) = encode(json!({"kind":"refinement","record":row}));
        assert!(error.is_none(), "{edition}");
        assert_eq!(
            as_json(&read_line(&line.unwrap(), 13))["identity"]["saijiki"],
            edition
        );
    }
}

#[test]
fn corrupt_pack_refuses_counts_order_duplicates_mismatches_and_cycles() {
    let original = fixture_plan();
    let mut request = original.clone();
    request["counts"]["history"] = json!(2);
    assert_eq!(decide(&request)["reason"], "counts");
    request = original.clone();
    request["records"].as_array_mut().unwrap().swap(0, 3);
    assert_eq!(decide(&request)["reason"], "record order");
    for (first, next, kind) in [
        (0, 1, "history"),
        (3, 4, "lineage_node"),
        (6, 7, "lineage_edge"),
        (8, 8, "annotation"),
        (9, 9, "colophon"),
    ] {
        request = original.clone();
        let duplicate = request["records"][first].clone();
        if first == next {
            request["records"]
                .as_array_mut()
                .unwrap()
                .insert(next, duplicate);
        } else {
            request["records"][next] = duplicate;
        }
        assert_eq!(decide(&request)["reason"], format!("duplicate {kind} id"));
    }
    request = original.clone();
    request["records"][3]["identity"]["history_id"] = json!("other");
    assert_eq!(decide(&request)["reason"], "work and node do not match");
    request = original.clone();
    request["records"][6]["identity"]["parent"] = json!("node-1");
    assert_eq!(decide(&request)["reason"], "self edge");
    request["records"][6]["identity"]["parent"] = json!("node-2");
    assert_eq!(decide(&request)["reason"], "lineage cycle");
    request["existing"] = json!({"works":["work-1"],"node_roots":{"node-1":"node-1"}});
    assert_eq!(decide(&request)["reason"], "lineage cycle");
}

#[test]
fn refuses_malformed_nested_json_types_and_newer_version() {
    let mut header = as_json(FIXTURE.lines().next().unwrap().as_bytes());
    header["format_version"] = json!(2);
    assert_eq!(
        as_json(&read_line(&serde_json::to_vec(&header).unwrap(), 1))["code"],
        "newer_version"
    );
    assert_eq!(as_json(&read_line(b"{", 2))["reason"], "line 2");
    assert_eq!(
        as_json(&read_line(br#"{"kind":"future","value":123}"#, 2))["outcome"],
        "unknown_kind"
    );
    let mut row = as_json(FIXTURE.lines().nth(1).unwrap().as_bytes());
    row.as_object_mut().unwrap().remove("score");
    assert_eq!(
        as_json(&read_line(&serde_json::to_vec(&row).unwrap(), 2))["reason"],
        "missing score"
    );
    row["score"] = json!("[]");
    assert_eq!(
        as_json(&read_line(&serde_json::to_vec(&row).unwrap(), 2))["reason"],
        "type score"
    );
    let bad = FIXTURE.lines().nth(1).unwrap().replace("work 0", r"\ud800");
    assert_eq!(
        as_json(&read_line(bad.as_bytes(), 2))["reason"],
        "type input"
    );
    row["score"] = json!("{}");
    row["render_wild"] = json!("1");
    assert_eq!(
        as_json(&read_line(&serde_json::to_vec(&row).unwrap(), 2))["reason"],
        "type render_wild"
    );
    row.as_object_mut().unwrap().remove("kind");
    let (line, _) = encode(json!({"kind":"history","record":row}));
    assert_eq!(as_json(&line.unwrap())["render_wild"], 1);
}

#[test]
fn normalizes_annotations_and_refuses_nonportable_fields() {
    let (line, error) = encode(
        json!({"kind":"annotation","record":{"history_id":"a","note":"  ","for_revision":0}}),
    );
    assert!(line.is_none());
    assert_eq!(as_json(&error.unwrap())["outcome"], "omit");
    let (line, _) = encode(
        json!({"kind":"annotation","record":{"history_id":"a","note":" 日本語 / ","for_revision":1}}),
    );
    assert_eq!(
        line.unwrap(),
        "{\"for_revision\":1,\"history_id\":\"a\",\"kind\":\"annotation\",\"note\":\"日本語 /\"}"
            .as_bytes()
    );
    let note = "👩‍🎨".repeat(240);
    assert!(
        encode(
            json!({"kind":"annotation","record":{"history_id":"a","note":note,"for_revision":1}})
        )
        .0
        .is_some()
    );
    assert_eq!(as_json(&encode(json!({"kind":"annotation","record":{"history_id":"a","note":"👩‍🎨".repeat(241),"for_revision":1}})).1.unwrap())["reason"], "annotation");
    assert_eq!(as_json(&encode(json!({"kind":"annotation","record":{"history_id":"a","note":null,"for_revision":1,"for_share":1}})).1.unwrap())["reason"], "unknown field for_share");
}

#[test]
fn embedded_common_fields_use_supported_encodings() {
    for kind in KINDS {
        if let Some(fields) = fields(kind) {
            for field in fields {
                assert!(
                    valid_encoding(&field.encoding, "0").is_some(),
                    "{kind}.{}",
                    field.name
                );
            }
        }
    }
}

#[test]
fn oversized_line_is_refused_before_decoding() {
    let oversized = vec![b'x'; MAX_LINE + 1];
    assert_eq!(
        as_json(&read_line(&oversized, 2)),
        json!({
            "outcome":"refused","code":"too_large","reason":"too_large","line":2
        })
    );
}

#[test]
fn history_rows_carry_the_drawing_facts_as_optional_common_fields() {
    let mut row = as_json(FIXTURE.lines().nth(1).unwrap().as_bytes());
    let object = row.as_object_mut().unwrap();
    object.remove("kind");
    object.insert("draw_route".into(), json!("read_and_draw"));
    object.insert("sketch_requested".into(), json!("1"));
    object.insert("composition_requested".into(), json!("0"));
    object.insert("kotei_requested".into(), json!("1"));
    object.insert("catalog_mode".into(), json!("auto"));
    let (line, error) = encode(json!({"kind":"history","record":row.clone()}));
    let line = as_json(&line.unwrap_or_else(|| panic!("{:?}", error.map(|e| as_json(&e)))));
    // Server's text 0/1 is written as an integer, as for render_wild.
    assert_eq!(
        (
            line["sketch_requested"].clone(),
            line["composition_requested"].clone(),
            line["kotei_requested"].clone()
        ),
        (json!(1), json!(0), json!(1))
    );
    let read = as_json(&read_line(&serde_json::to_vec(&line).unwrap(), 2));
    assert_eq!(read["outcome"], "record");
    for (name, value) in [("draw_route", "with_plan"), ("catalog_mode", "default")] {
        let mut bad = line.clone();
        bad[name] = json!(value);
        let answer = as_json(&read_line(&serde_json::to_vec(&bad).unwrap(), 2));
        assert_eq!(answer["reason"], format!("value {name}"), "{name}");
    }
    let mut bad = line.clone();
    bad["kotei_requested"] = json!(2);
    let answer = as_json(&read_line(&serde_json::to_vec(&bad).unwrap(), 2));
    assert_eq!(answer["reason"], "type kotei_requested");
}

/// A build whose contract predates a history field (as builds before P9 do
/// not know `kotei_requested`) still reads a line that carries it; only the
/// writer refuses a field it does not know.
#[test]
fn a_reader_reads_a_history_line_with_a_field_it_does_not_know() {
    let mut row = as_json(FIXTURE.lines().nth(1).unwrap().as_bytes());
    row["a_field_of_a_newer_build"] = json!(1);
    let read = as_json(&read_line(&serde_json::to_vec(&row).unwrap(), 2));
    assert_eq!(read["outcome"], "record", "{read}");
    let object = row.as_object_mut().unwrap();
    object.remove("kind");
    let (line, error) = encode(json!({"kind":"history","record":row}));
    assert!(line.is_none());
    assert_eq!(
        as_json(&error.unwrap())["reason"],
        "unknown field a_field_of_a_newer_build"
    );
}

/// Into a destination that already holds works, the file is first checked
/// against an empty one (a destination duplicate must not hide a cycle in the
/// file), but only the plan for the real destination is built as JSON.
#[test]
fn a_destination_with_works_builds_the_plan_once() {
    let mut request = fixture_plan();
    PLANS_BUILT.with(|built| built.set(0));
    let empty = decide(&request);
    assert_eq!(empty["outcome"], "ok", "{empty}");
    assert_eq!(PLANS_BUILT.with(std::cell::Cell::get), 1);

    request["existing"] = json!({"works":["work-0"],"node_roots":{},"parents":{}});
    PLANS_BUILT.with(|built| built.set(0));
    let kept = decide(&request);
    assert_eq!(kept["outcome"], "ok", "{kept}");
    assert_eq!(PLANS_BUILT.with(std::cell::Cell::get), 1);
}

/// A history row may carry the Saijiki v5 migration marker, which the shared
/// contract names as a pack-only field (no host column maps it, so it is not
/// one of the common fields): the reader and the writer take it from the
/// contract, and check its words.
#[test]
fn the_contract_names_the_migration_marker_a_history_row_may_carry() {
    let contract: Value = serde_json::from_str(CONTRACT_JSON).unwrap();
    let pack_fields: Vec<&str> = contract["records"]["history"]["pack_fields"]
        .as_array()
        .map_or_else(Vec::new, |fields| {
            fields.iter().filter_map(|f| f["name"].as_str()).collect()
        });
    assert_eq!(pack_fields, ["migration_placement"]);

    let mut row = as_json(FIXTURE.lines().nth(1).unwrap().as_bytes());
    row.as_object_mut().unwrap().remove("kind");
    row["migration_placement"] = json!({"words":["中心"],"consumed":false});
    let (line, error) = encode(json!({"kind":"history","record":row.clone()}));
    assert!(error.is_none(), "{error:?}");
    let line = as_json(&line.unwrap());
    assert_eq!(line["migration_placement"], row["migration_placement"]);
    let read = as_json(&read_line(&serde_json::to_vec(&line).unwrap(), 2));
    assert_eq!(read["outcome"], "record", "{read}");

    row["migration_placement"] = json!({"words":[""],"consumed":false});
    let (line, error) = encode(json!({"kind":"history","record":row}));
    assert!(line.is_none());
    assert_eq!(as_json(&error.unwrap())["reason"], "migration words");
}

/// The device and build that drew a work (2026-12-07) are optional history
/// fields. The four device names are checked only when a pack is written; a
/// reader takes any string, so a device added later does not make an older
/// build refuse the pack. A work without them keeps the line it had.
#[test]
fn history_rows_carry_the_drawing_device_and_build() {
    let mut row = as_json(FIXTURE.lines().nth(1).unwrap().as_bytes());
    let object = row.as_object_mut().unwrap();
    object.remove("kind");
    assert!(!object.contains_key("render_platform"));
    assert!(!object.contains_key("render_build_number"));
    let (plain, error) = encode(json!({"kind":"history","record":row.clone()}));
    assert!(error.is_none(), "{error:?}");
    let plain = as_json(&plain.unwrap());
    assert!(plain.get("render_platform").is_none());
    assert!(plain.get("render_build_number").is_none());

    for device in ["server", "android", "apple-macos", "apple-ios"] {
        let mut drawn = row.clone();
        drawn["render_platform"] = json!(device);
        drawn["render_build_number"] = json!("1490");
        let (line, error) = encode(json!({"kind":"history","record":drawn}));
        let line = as_json(&line.unwrap_or_else(|| panic!("{:?}", error.map(|e| as_json(&e)))));
        assert_eq!(
            (
                line["render_platform"].clone(),
                line["render_build_number"].clone()
            ),
            (json!(device), json!("1490"))
        );
        let read = as_json(&read_line(&serde_json::to_vec(&line).unwrap(), 2));
        assert_eq!(read["outcome"], "record", "{device}");
    }

    let mut unknown = row.clone();
    unknown["render_platform"] = json!("apple-visionos");
    let (line, error) = encode(json!({"kind":"history","record":unknown}));
    assert!(line.is_none());
    assert_eq!(as_json(&error.unwrap())["reason"], "value render_platform");
    for value in ["", "apple-visionos"] {
        let mut line = plain.clone();
        line["render_platform"] = json!(value);
        let read = as_json(&read_line(&serde_json::to_vec(&line).unwrap(), 2));
        assert_eq!(read["outcome"], "record", "{value:?}");
    }
    let mut null = plain.clone();
    null["render_platform"] = Value::Null;
    null["render_build_number"] = Value::Null;
    let read = as_json(&read_line(&serde_json::to_vec(&null).unwrap(), 2));
    assert_eq!(read["outcome"], "record");
    for name in ["render_platform", "render_build_number"] {
        let mut bad = plain.clone();
        bad[name] = json!(1490);
        let answer = as_json(&read_line(&serde_json::to_vec(&bad).unwrap(), 2));
        assert_eq!(answer["reason"], format!("type {name}"), "{name}");
    }
}
