//! Held sentences moved by an amount or to a named place (action `shift`). The
//! child's Score is its parent's saved one with the held instructions' places
//! moved, not a new compile: the held marks keep their shapes, and nothing else
//! of the drawing changes.

use std::collections::BTreeSet;

use inku_score::Score;
use serde::Deserialize;
use serde_json::{Value, json};

use super::grab::{Sentences, anchor_users, read_score, room, thing_titled};
use super::{
    AT, Doc, PLACES, Readings, Refusal, new_problems, paper_of, problems_of, refuse, titled_source,
    undrawn,
};
use crate::description_composition::composed_thing_titles;
use crate::description_laws::center;
use crate::machine::PipelineConfig;

/// The steps a move is rounded to, so the DDL and the Score move alike (a DDL
/// number keeps six decimals).
const STEPS: f64 = 10_000.0;

#[derive(Deserialize)]
#[serde(untagged)]
enum Destination {
    By(By),
    Place(Place),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct By {
    dx: f64,
    dy: f64,
}

/// The place the center of the lines in `about` is taken to.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    at: String,
    about: Vec<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ShiftRequest {
    config: PipelineConfig,
    ddl: String,
    #[serde(default)]
    own_record: Option<Value>,
    #[serde(default)]
    inherited_record: Option<Value>,
    #[serde(default)]
    derivation_kind: Option<String>,
    score: Value,
    lines: Vec<usize>,
    to: Destination,
}

pub(super) fn shift(request: ShiftRequest) -> Result<Value, Refusal> {
    if super::fitted(request.derivation_kind.as_deref(), &request.score) {
        return Err(refuse("fitted", "the work is fitted onto another paper"));
    }
    let composition = super::record_of(
        request.own_record.as_ref(),
        request.inherited_record.as_ref(),
    )?;
    let (score, _) = read_score(&request.score)?;
    let read = Readings::of(&request.config.definitions);
    let (paper, _) = paper_of(&request.config, &read)?;
    let doc = Doc::of(&titled_source(
        &request.ddl,
        composition.as_ref(),
        paper.language,
    ));
    let about = match &request.to {
        Destination::By(_) => &[][..],
        Destination::Place(place) => &place.about,
    };
    if request
        .lines
        .iter()
        .chain(about)
        .any(|line| *line >= doc.lines.len())
    {
        return Err(refuse("invalid_request", "a line is not in the DDL"));
    }
    let sentences = Sentences::of(&doc, paper, &score);
    let unplaced = || {
        refuse(
            "no_numeric_place",
            paper.say("数の位置の無い文", "a sentence with no numeric place"),
        )
    };
    // A sentence without numbers moves only as part of the thing of one with them.
    let asked = sentences.tied(request.lines);
    let placed: Vec<usize> = asked
        .iter()
        .copied()
        .filter(|line| sentences.boxes[*line].is_some() && !paper.scene_word(&doc.lines[*line]))
        .collect();
    let lines = sentences.tied(placed);
    if !asked.is_subset(&lines) {
        return Err(unplaced());
    }
    let area = sentences.box_of(&lines).ok_or_else(unplaced)?;
    let want = match &request.to {
        Destination::By(by) => [by.dx, by.dy],
        Destination::Place(place) => {
            let Some((_, x, y)) = AT
                .iter()
                .find(|(name, _, _)| *name == place.at && PLACES.contains(name))
            else {
                return Err(refuse("unknown_place", place.at.clone()));
            };
            let from = center(
                sentences
                    .box_of(&place.about.iter().copied().collect())
                    .ok_or_else(unplaced)?,
            );
            [
                x.map_or(0.0, |x| x - from[0]),
                y.map_or(0.0, |y| y - from[1]),
            ]
        }
    };
    let (dx, short_x) = stopped(want[0], room(area[0], area[2]));
    let (dy, short_y) = stopped(want[1], room(area[1], area[3]));
    if dx == 0.0 && dy == 0.0 {
        return Err(refuse(
            "unchanged",
            paper.say("置き場が変わらない", "its place does not change"),
        ));
    }
    let mut child = doc.clone();
    for line in &lines {
        if sentences.boxes[*line].is_some() {
            child.lines[*line] = paper
                .transformed(&doc.lines[*line], dx, dy, 1.0, [0.0, 0.0])
                .map_err(|detail| refuse("no_numeric_place", detail))?;
        }
    }
    let mut problems = new_problems(&request.config, &doc, &child);
    if !problems.is_empty() {
        // Moving a sentence rewrites it, so one the parent had a problem with is
        // told by its line, not by its words.
        let known = problems_of(&request.config, &doc);
        problems.retain(|problem| {
            !child.lines.iter().zip(&doc.lines).any(|(moved, line)| {
                *moved == problem.line && known.iter().any(|known| known.line == *line)
            })
        });
    }
    if !problems.is_empty() {
        return Err(refuse("undrawable", undrawn(paper, &problems)));
    }
    // The chunks that moved whole; one of which only some sentences moved is
    // still where it was.
    let titles: Vec<String> = doc
        .units()
        .into_iter()
        .filter(|title| doc.members(title).iter().all(|line| lines.contains(line)))
        .collect();
    let named = composition.as_ref().map(|composition| {
        composed_thing_titles(&composition.owners, &composition.things, paper.language)
    });
    let things: Vec<u64> = titles
        .iter()
        .filter_map(|title| thing_titled(named.as_ref(), title))
        .collect();
    let held = sentences.instructions_of(&lines);
    Ok(json!({
        "ddl": child.titled(paper.language),
        "score": moved_score(request.score, &score, &held, dx, dy),
        "move": {"titles": titles, "things": things, "dx": dx, "dy": dy},
        "clamped": short_x || short_y,
    }))
}

/// The move wanted along one axis, kept in its room and rounded, and whether it
/// stopped short.
fn stopped(want: f64, [low, high]: [f64; 2]) -> (f64, bool) {
    let kept = want.clamp(low, high);
    let mut steps = (kept * STEPS).round();
    // Rounding does not take it past its room.
    if steps / STEPS > high + 1e-9 {
        steps -= 1.0;
    } else if steps / STEPS < low - 1e-9 {
        steps += 1.0;
    }
    (steps / STEPS + 0.0, (kept - want).abs() > 1e-9)
}

/// The saved Score with the held instructions' places moved, and the places of
/// the groups and anchor points that only they use.
fn moved_score(mut value: Value, score: &Score, held: &BTreeSet<usize>, dx: f64, dy: f64) -> Value {
    let by = [dx, dy];
    let all_held = |mut indexes: std::ops::Range<usize>| {
        !indexes.is_empty() && indexes.all(|index| held.contains(&index))
    };
    for index in held {
        let instruction = &mut value["instructions"][*index];
        for field in ["/from", "/to", "/center", "/position", "/at/region"] {
            move_at(instruction, field, by);
        }
        move_at(instruction, "/arrangement/center", by);
        move_at(instruction, "/arrangement/resolved/anchor/point", by);
        move_at(instruction, "/arrangement/resolved/anchor/region", by);
        // Only a polyline has points; the other recipes are sizes, laid out from
        // the anchor.
        if let Some(points) = instruction
            .pointer_mut("/arrangement/resolved/recipe/points")
            .and_then(Value::as_array_mut)
        {
            for point in points {
                move_place(point, by);
            }
        }
    }
    for (index, group) in score.placement_groups.iter().enumerate() {
        if all_held(group.start..group.end) {
            let group = &mut value["placement_groups"][index];
            for field in [
                "/at/region",
                "/resolved/anchor/point",
                "/resolved/anchor/region",
            ] {
                move_at(group, field, by);
            }
        }
    }
    for (index, group) in score.fill_groups.iter().enumerate() {
        if all_held(group.start..group.end) {
            let geometry = &mut value["fill_groups"][index]["target"]["geometry"];
            for field in ["/bounds", "/anchor/point", "/anchor/region"] {
                move_at(geometry, field, by);
            }
        }
    }
    for index in 0..score.anchors.len() {
        let users = anchor_users(score, index);
        if !users.is_empty() && users.iter().all(|user| held.contains(user)) {
            move_at(&mut value["anchors"][index], "/position", by);
            move_at(&mut value["anchors"][index], "/at/region", by);
        }
    }
    value
}

fn move_at(value: &mut Value, field: &str, by: [f64; 2]) {
    if let Some(place) = value.pointer_mut(field) {
        move_place(place, by);
    }
}

/// Move a point `[x, y]` or a region `[x0, y0, x1, y1]` (canvas fractions).
fn move_place(place: &mut Value, by: [f64; 2]) {
    for (at, number) in place.as_array_mut().into_iter().flatten().enumerate() {
        if let Some(from) = number.as_f64() {
            // The noise of the addition is left out, so going there and back
            // gives the same Score.
            *number = json!(((from + by[at % 2]) * 1e9).round() / 1e9);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::grab::tests::{CAMELLIA, ask, config, drawn, render_input};
    use super::*;

    /// What differs between two Scores, as JSON pointers.
    fn differences(a: &Value, b: &Value, at: String, found: &mut Vec<String>) {
        match (a, b) {
            (Value::Object(a), Value::Object(b)) if a.len() == b.len() => {
                for (key, value) in a {
                    differences(value, &b[key], format!("{at}/{key}"), found);
                }
            }
            (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
                for (index, (a, b)) in a.iter().zip(b).enumerate() {
                    differences(a, b, format!("{at}/{index}"), found);
                }
            }
            _ if a != b => found.push(at),
            _ => {}
        }
    }

    #[test]
    fn a_shift_moves_only_the_places_of_the_held_instructions() {
        let config = config();
        let parent = drawn(&config, CAMELLIA);
        let request = |to: Value| {
            json!({"action": "shift", "config": config, "ddl": CAMELLIA, "score": parent,
                "lines": [2, 3, 4], "to": to})
        };
        let answer = ask(&request(json!({"dx": 0.12, "dy": -0.05004})));
        assert_eq!(answer["outcome"], "ok", "{answer}");
        assert_eq!(
            answer["move"],
            json!({"titles": ["影", "椿"], "things": [], "dx": 0.12, "dy": -0.05})
        );
        assert_eq!(answer["clamped"], false);
        // The Score is what the moved DDL is drawn as: no shape changes.
        let recompiled = drawn(&config, answer["ddl"].as_str().unwrap());
        let mut found = Vec::new();
        differences(&answer["score"], &parent, String::new(), &mut found);
        assert!(!found.is_empty());
        for path in &found {
            let index: usize = path.split('/').nth(2).unwrap().parse().unwrap();
            assert!(index < 3, "{path}");
            assert!(
                ["/center/", "/position/", "/anchor/point/"]
                    .iter()
                    .any(|field| path.contains(field)),
                "{path}"
            );
        }
        let close = |a: &Value, b: &Value| {
            let mut found = Vec::new();
            differences(a, b, String::new(), &mut found);
            found.iter().all(|path| {
                let number = |value: &Value| value.pointer(path).and_then(Value::as_f64);
                matches!((number(a), number(b)), (Some(a), Some(b)) if (a - b).abs() < 1e-8)
            })
        };
        assert!(close(&answer["score"], &recompiled));
        // Stopped at the paper's edge, and at a place the flower itself goes to.
        let far = ask(&request(json!({"dx": 0.9, "dy": 0.0})));
        assert_eq!(
            (&far["move"]["dx"], &far["clamped"]),
            (&json!(0.32), &json!(true))
        );
        let placed = ask(&request(json!({"at": "third_left", "about": [3, 4]})));
        assert_eq!(placed["move"]["dx"], json!(-0.1667));
        assert_eq!(placed["move"]["dy"], json!(0.0));
        // Refusals.
        let refused = |to: Value| ask(&request(to))["reason"].clone();
        assert_eq!(refused(json!({"dx": 0.00001, "dy": 0.0})), "unchanged");
        assert_eq!(
            refused(json!({"at": "keep", "about": [3]})),
            "unknown_place"
        );
        let mut other = request(json!({"dx": 0.1, "dy": 0.0}));
        other["lines"] = json!([0, 3]);
        assert_eq!(ask(&other)["reason"], "no_numeric_place");
        other["lines"] = json!([99]);
        assert_eq!(ask(&other)["error"], "invalid_request");
        other["derivation_kind"] = json!("canvas_fit");
        assert_eq!(ask(&other)["reason"], "fitted");
        assert_eq!(
            ask(&request(json!({"dx": 0.1, "dy": 0.0, "at": "center"})))["error"],
            "invalid_request"
        );
    }

    /// A plugin's scene is drawn from the whole DDL, so a new compile would lay it
    /// out again wherever a number changes; the shifted Score leaves it alone.
    #[test]
    fn a_shift_leaves_a_plugins_scene_as_it_was() {
        let package: Value = serde_json::from_str(include_str!(
            "../../../inku-ddl/tests/fixtures/nature-leaves-2.1-v1.json"
        ))
        .unwrap();
        let boat = json!({
            "schema":"inku.macro-definition.v2", "namespace":"TestObject", "id":"Boat",
            "names":{"ja":["舟"],"en":["boat"]}, "kind":"object", "aspect":"2:1",
            "counter":"general", "version":"1.0.0", "parameters":{}, "components":{},
            "body":[{"op":"emit","binding":"hull","fields":{
                "shape":{"expr":"semantic_ref","category":"shape","id":"arc"},
                "movement":{"expr":"semantic_ref","category":"movement","id":"place"},
                "color":{"expr":"semantic_ref","category":"color","id":"green"},
                "position_x":{"expr":"exact_decimal","value":"0.5"},
                "position_y":{"expr":"exact_decimal","value":"0.5"},
                "chord":{"expr":"exact_decimal","value":"0.6"},
                "sagitta":{"expr":"exact_decimal","value":"0.2"}
            }}]
        });
        let mut config = config();
        config.definitions = [&package["entries"][0]["definition"], &boat]
            .map(|definition| {
                inku_ddl::MacroDefinition::from_json(&definition.to_string()).unwrap()
            })
            .into();
        let ddl = "画面比1:1。\n｛若葉｝。\n\
            画面の横0.3、縦0.7の位置に、一辺0.2の｛舟｝を置く。\n\
            画面の横0.7、縦0.3の位置に、直径0.1の赤のガッシュの塗りの円を1個置く。";
        let parent = drawn(&config, ddl);
        let mut map = json!({"action": "grab_map", "config": config, "ddl": ddl,
            "render": render_input(&config, &parent), "point": [0.3, 0.7], "reach": 0.036});
        let answer = ask(&map);
        assert_eq!(answer["picked"], 2, "{answer}");
        assert_eq!(answer["units"][1]["reason"], "scene_word");
        let held: Vec<usize> =
            serde_json::from_value(answer["units"][2]["alone"]["instructions"].clone()).unwrap();
        let answer = ask(&json!({"action": "shift", "config": config, "ddl": ddl,
            "score": parent, "lines": [2], "to": {"dx": 0.2, "dy": -0.1}}));
        assert_eq!(answer["outcome"], "ok", "{answer}");
        let mut found = Vec::new();
        differences(&answer["score"], &parent, String::new(), &mut found);
        assert!(!found.is_empty());
        for path in &found {
            let index: usize = path.split('/').nth(2).unwrap().parse().unwrap();
            assert!(held.contains(&index), "{path}");
        }
        // The boat is where it was taken.
        map["ddl"] = answer["ddl"].clone();
        map["render"]["request"]["score"] = answer["score"].clone();
        map["point"] = json!([0.5, 0.6]);
        assert_eq!(ask(&map)["picked"], 2);
    }

    /// A sentence joined to the line before it has no numbers of its own, and
    /// moves with that line. The compiler keeps no relation to a numeric place,
    /// so the saved relation is written here.
    #[test]
    fn a_shift_takes_a_related_sentence_with_its_line() {
        let config = config();
        let ddl = "画面の横0.2、縦0.3から横0.5、縦0.3まで、黒のペンの線を1個引く。\n\
            前の形につながる黒のペンの線を1個引く。\n\
            画面の横0.7、縦0.7の位置に、直径0.1の赤のガッシュの塗りの円を1個置く。";
        let mut parent = drawn(&config, ddl);
        let request = |score: &Value, lines: Value| {
            json!({"action": "shift", "config": config, "ddl": ddl, "score": score,
                "lines": lines, "to": {"dx": 0.1, "dy": 0.2}})
        };
        assert_eq!(
            ask(&request(&parent, json!([1])))["reason"],
            "no_numeric_place"
        );
        parent["instructions"][1]["relation"] =
            json!({"type": "connected", "target_instruction_index": 0});
        let answer = ask(&request(&parent, json!([1])));
        assert_eq!(answer["outcome"], "ok", "{answer}");
        assert_eq!(ask(&request(&parent, json!([0]))), answer);
        let [before, after] = [&parent, &answer["score"]].map(|score| &score["instructions"]);
        assert_eq!(after[0]["from"], json!([0.3, 0.5]));
        assert_ne!(after[1], before[1]);
        assert_eq!(after[1]["relation"], before[1]["relation"]);
        assert_eq!(after[2], before[2]);
        assert!(read_score(&answer["score"]).is_ok());
    }

    /// A saved work can hold a sentence that today's check finds a problem with;
    /// moving that sentence does not make the problem.
    #[test]
    fn a_shift_does_not_blame_the_move_for_a_problem_of_the_parent() {
        let config = config();
        let ddl = "画面の横0.3、縦0.3の位置に、直径0.1の黒の塗りの円を1個置く。\n\
            画面の横0.5、縦0.6の位置に、幅0.6、高さ0.08の赤と緑の太いガッシュの刷きの雲形を1個置く。";
        assert!(!problems_of(&config, &Doc::of(ddl)).is_empty());
        let answer = ask(&json!({"action": "shift", "config": config, "ddl": ddl,
            "score": drawn(&config, ddl), "lines": [1], "to": {"dx": 0.0, "dy": 0.1}}));
        assert_eq!(answer["outcome"], "ok", "{answer}");
    }
}
