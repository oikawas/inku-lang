//! Provider budgets. The host owns the clock, persistence and waiting.
use crate::identity::{Value as PythonValue, python_loads};
use jiff::{Timestamp, tz::TimeZone};
use serde_json::{Value, json};
use std::sync::OnceLock;
use std::time::UNIX_EPOCH;

const WINDOW: f64 = 62.0;
/// How long after its expected turn a request over the budget keeps that turn.
const TURN_GRACE: f64 = 5.0;
const TZIF: &[u8] = include_bytes!("../data/los_angeles.tzif");

fn day(now: f64, kind: &str) -> Result<String, &'static str> {
    if !now.is_finite() || now < i64::MIN as f64 || now >= i64::MAX as f64 {
        return Err("corrupt_state");
    }
    let timestamp = Timestamp::from_second(now.floor() as i64).map_err(|_| "corrupt_state")?;
    let tz = if kind == "gemini" {
        static LA: OnceLock<TimeZone> = OnceLock::new();
        LA.get_or_init(|| TimeZone::tzif("America/Los_Angeles", TZIF).expect("embedded timezone"))
            .clone()
    } else {
        TimeZone::UTC
    };
    Ok(timestamp.to_zoned(tz).date().to_string())
}
fn num(value: &Value) -> Result<f64, &'static str> {
    value
        .as_f64()
        .filter(|x| x.is_finite())
        .ok_or("corrupt_state")
}
fn uint(value: &Value) -> Result<u64, &'static str> {
    value.as_u64().ok_or("corrupt_state")
}
fn limit(value: &Value) -> Result<u64, &'static str> {
    let n = uint(value)?;
    Ok(if n == 0 {
        0
    } else {
        (n / 10 * 9 + n % 10 * 9 / 10).max(1)
    })
}
fn json_body(request: &Value) -> Option<Value> {
    let bytes: Vec<u8> = if request["raw_bytes"].is_array() {
        serde_json::from_value(request["raw_bytes"].clone()).ok()?
    } else {
        request["raw"].as_str().unwrap_or("").as_bytes().to_vec()
    };
    if let Ok(value) = serde_json::from_slice(&bytes) {
        return Some(value);
    }
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes);
    if let Ok(value) = serde_json::from_slice(bytes) {
        return Some(value);
    }
    let (width, little, offset) = if bytes.starts_with(&[0xff, 0xfe, 0, 0]) {
        (4, true, 4)
    } else if bytes.starts_with(&[0, 0, 0xfe, 0xff]) {
        (4, false, 4)
    } else if bytes.starts_with(&[0xff, 0xfe]) {
        (2, true, 2)
    } else if bytes.starts_with(&[0xfe, 0xff]) {
        (2, false, 2)
    } else if bytes.starts_with(&[0, 0, 0]) {
        (4, false, 0)
    } else if bytes.len() >= 4 && bytes[1..4] == [0, 0, 0] {
        (4, true, 0)
    } else if bytes.first() == Some(&0) {
        (2, false, 0)
    } else if bytes.get(1) == Some(&0) {
        (2, true, 0)
    } else {
        return None;
    };
    let input = &bytes[offset..];
    if !input.len().is_multiple_of(width) {
        return None;
    }
    let decoded = if width == 2 {
        let words: Vec<u16> = input
            .as_chunks::<2>()
            .0
            .iter()
            .map(|v| {
                if little {
                    u16::from_le_bytes([v[0], v[1]])
                } else {
                    u16::from_be_bytes([v[0], v[1]])
                }
            })
            .collect();
        String::from_utf16(&words).ok()?
    } else {
        input
            .as_chunks::<4>()
            .0
            .iter()
            .map(|v| {
                let b = [v[0], v[1], v[2], v[3]];
                char::from_u32(if little {
                    u32::from_le_bytes(b)
                } else {
                    u32::from_be_bytes(b)
                })
            })
            .collect::<Option<String>>()?
    };
    serde_json::from_str(&decoded).ok()
}

fn retry(request: &Value) -> f64 {
    let now = request["now"].as_f64().unwrap_or(0.0);
    let mut wait = WINDOW;
    if let Some(header) = request["retry_after"].as_str().filter(|s| !s.is_empty()) {
        let seconds = header.trim().parse::<f64>().ok().or_else(|| {
            httpdate::parse_http_date(header)
                .ok()
                .map(|t| match t.duration_since(UNIX_EPOCH) {
                    Ok(d) => d.as_secs_f64() - now,
                    Err(e) => -e.duration().as_secs_f64() - now,
                })
                .or_else(|| {
                    jiff::fmt::strtime::parse("%a, %d %b %Y %H:%M:%S %z", header)
                        .ok()
                        .and_then(|value| value.to_timestamp().ok())
                        .map(|value| value.as_second() as f64 - now)
                })
        });
        if let Some(s) = seconds.filter(|s| s.is_finite()) {
            wait = wait.max(s);
        }
    }
    if let Some(body) = json_body(request)
        && let Some(details) = body["error"]["details"].as_array()
    {
        for detail in details {
            if detail["@type"] == "type.googleapis.com/google.rpc.RetryInfo"
                && let Some(delay) = detail["retryDelay"]
                    .as_str()
                    .and_then(|s| s.strip_suffix('s'))
            {
                match delay.trim().parse::<f64>() {
                    Ok(s) if s.is_finite() => wait = wait.max(s),
                    Ok(_) => (),
                    Err(_) => break,
                }
            }
        }
    }
    wait.min(86400.0)
}
/// The stored state names the turns only while somebody waits.
fn keep_turns(state: &mut Value, turns: Vec<Value>) {
    if let Some(state) = state.as_object_mut() {
        if turns.is_empty() {
            state.remove("turns");
        } else {
            state.insert("turns".into(), json!(turns));
        }
    }
}
fn process(r: &Value) -> Result<Value, &'static str> {
    let action = r["action"].as_str().ok_or("invalid_request")?;
    if action == "retry" {
        return Ok(json!({"seconds": retry(r)}));
    }
    if action == "estimate" {
        let tpm = uint(&r["tpm"])?;
        if tpm == 0 {
            return Ok(json!({"decision":"estimate","input_tokens":0}));
        }
        if r["kind"] != "gemini" {
            let bytes = uint(&r["body_bytes"])?;
            let tokens = bytes.checked_add(128).ok_or("corrupt_state")?;
            return Ok(json!({"decision":"estimate","input_tokens":tokens}));
        }
        let Some(response) = r.get("count_response") else {
            return Ok(json!({"decision":"need_count"}));
        };
        if !response.is_object() {
            return Ok(
                json!({"decision":"invalid_response","reason":"token count response is not an object"}),
            );
        }
        let count = response
            .as_object()
            .and_then(|obj| obj.get("totalTokens"))
            .and_then(Value::as_u64);
        let Some(count) = count else {
            return Ok(json!({"decision":"reject","reason":"input token count is unavailable"}));
        };
        if let Some(tokens) = (count / 10)
            .checked_mul(11)
            .and_then(|n| n.checked_add((count % 10 * 11).div_ceil(10)))
        {
            return Ok(json!({"decision":"estimate","input_tokens":tokens}));
        }
        return Ok(json!({"decision":"reject","reason":"input token count is unavailable"}));
    }
    if action == "preflight" {
        let tpm = limit(&r["limits"]["tpm"])?;
        let input = uint(&r["input_tokens"])?;
        // A request over the budget is sent by itself (I-797, 2026-12-26), and
        // the host names a refusal of it apart from one that may pass.
        return Ok(if tpm != 0 && input > tpm {
            json!({"decision":"continue", "alone":true})
        } else {
            json!({"decision":"continue"})
        });
    }
    if action == "limits" {
        return Ok(json!({"rpm":limit(&r["limits"]["rpm"])?, "tpm":limit(&r["limits"]["tpm"])?}));
    }
    if action == "leave" {
        // A request that stops waiting gives its turn back at once.
        let mut state = r["state"].clone();
        if !state.is_object() {
            return Err("corrupt_state");
        }
        let mut turns = match state.get("turns") {
            Some(kept) => kept.as_array().ok_or("corrupt_state")?.clone(),
            None => Vec::new(),
        };
        turns.retain(|turn| turn["id"] != r["id"]);
        keep_turns(&mut state, turns);
        return Ok(json!({"state":state}));
    }
    let now = num(&r["now"])?;
    if action == "day" {
        return Ok(json!({"day":day(now, r["kind"].as_str().unwrap_or(""))?}));
    }
    let mut state = r["state"].clone();
    if !state.is_object() || !state["events"].is_array() {
        return Err("corrupt_state");
    }
    if action == "settle" || action == "pause" {
        let not_before = num(&state["not_before"])?;
        if action == "pause" || r["input_tokens"].is_null() {
            let seconds = if action == "pause" {
                num(&r["seconds"])?
            } else {
                WINDOW
            };
            let until = now + seconds;
            if !until.is_finite() {
                return Err("corrupt_state");
            }
            if until > not_before {
                state["not_before"] = json!(until);
            }
        } else {
            let tokens = uint(&r["input_tokens"])?;
            for event in state["events"].as_array_mut().ok_or("corrupt_state")? {
                if event["id"] == r["id"] {
                    event["tokens"] = json!(tokens);
                }
            }
        }
        return Ok(json!({"state":state}));
    }
    if action != "admit" {
        return Err("invalid_request");
    }
    let rpm = limit(&r["limits"]["rpm"])?;
    let tpm = limit(&r["limits"]["tpm"])?;
    let rpd = uint(&r["limits"]["rpd"])?;
    let input = uint(&r["input_tokens"])?;
    // The budget paces the sends; it is not the provider's own limit. No wait
    // makes room for a request over it, so it goes once nothing else counts in
    // the window, and the provider decides (I-797, 2026-12-26).
    let alone = tpm != 0 && input > tpm;
    let id = r["id"].as_str().ok_or("invalid_request")?;
    let current_day = day(now, r["kind"].as_str().unwrap_or(""))?;
    let mut events = Vec::new();
    for event in state["events"].as_array().ok_or("corrupt_state")? {
        let at = num(&event["at"])?;
        uint(&event["tokens"])?;
        if event["id"].as_str().is_none() {
            return Err("corrupt_state");
        }
        if at + WINDOW > now {
            events.push(event.clone());
        }
    }
    state["events"] = json!(events);
    if state["day"].as_str().ok_or("corrupt_state")? != current_day {
        state["day"] = json!(current_day);
        state["daily"] = json!(0);
    }
    let daily = uint(&state["daily"])?;
    if rpd != 0 && daily >= rpd {
        return Ok(
            json!({"decision":"reject", "reason":"provider daily request budget exhausted"}),
        );
    }
    let mut delay = (num(&state["not_before"])? - now).max(0.0);
    // Who waits, in the order they came (I-797). A request over the budget
    // needs the window empty, so it lets those before it go first; the others
    // wait only for such a request. Without the turns smaller requests would
    // keep filling the window. An entry nobody came back for runs out.
    let mut turns = Vec::new();
    if let Some(kept) = state.get("turns") {
        for turn in kept.as_array().ok_or("corrupt_state")? {
            turn["id"].as_str().ok_or("corrupt_state")?;
            turn["alone"].as_bool().ok_or("corrupt_state")?;
            if num(&turn["until"])? > now {
                turns.push(turn.clone());
            }
        }
    }
    let place = turns
        .iter()
        .position(|turn| turn["id"] == id)
        .unwrap_or(turns.len());
    for turn in &turns[..place] {
        if alone || turn["alone"] == true {
            delay = delay.max(num(&turn["until"])? - now);
        }
    }
    let events = state["events"].as_array().ok_or("corrupt_state")?;
    let mut total = input;
    for event in events {
        let tokens = uint(&event["tokens"])?;
        total = total.checked_add(tokens).ok_or("corrupt_state")?;
        if alone && tokens > 0 {
            delay = delay.max(num(&event["at"])? + WINDOW - now);
        }
    }
    if (rpm != 0 && events.len() as u64 >= rpm) || (tpm != 0 && !alone && total > tpm) {
        let oldest = events
            .iter()
            .map(|event| num(&event["at"]))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .reduce(f64::min)
            .ok_or("corrupt_state")?;
        delay = delay.max(oldest + WINDOW - now);
    }
    if delay > 0.0 {
        let turn = json!({"id":id, "until":now + delay + TURN_GRACE, "alone":alone});
        match turns.get_mut(place) {
            Some(kept) => *kept = turn,
            None => turns.push(turn),
        }
        keep_turns(&mut state, turns);
        return Ok(json!({"decision":"wait", "seconds":delay, "state":state}));
    }
    turns.retain(|turn| turn["id"] != id);
    keep_turns(&mut state, turns);
    let daily = daily.checked_add(1).ok_or("corrupt_state")?;
    state["events"]
        .as_array_mut()
        .ok_or("corrupt_state")?
        .push(json!({"id":id,"at":r["now"],"tokens":input}));
    state["daily"] = json!(daily);
    Ok(json!({"decision":"admit", "state":state}))
}

fn exact_member<'a>(value: &'a PythonValue, key: &str) -> Option<&'a PythonValue> {
    match value {
        PythonValue::Object(fields) => fields
            .iter()
            .rev()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value),
        _ => None,
    }
}

// JSON integers may be larger than a machine word. Keep their digits as Python
// does, rather than rounding them to floats or treating a valid count as absent.
fn wide_integer_response(input: &[u8]) -> Option<Vec<u8>> {
    let request = python_loads(std::str::from_utf8(input).ok()?).ok()?;
    let PythonValue::String(action) = exact_member(&request, "action")? else {
        return None;
    };
    if action == "preflight" {
        let PythonValue::Integer(input_tokens) = exact_member(&request, "input_tokens")? else {
            return None;
        };
        if input_tokens.starts_with('-') || input_tokens.parse::<u64>().is_ok() {
            return None;
        }
        let limits = exact_member(&request, "limits")?;
        let PythonValue::Integer(tpm) = exact_member(limits, "tpm")? else {
            return None;
        };
        let tpm = tpm.parse::<u64>().ok()?;
        return Some(if tpm == 0 {
            br#"{"decision":"continue"}"#.to_vec()
        } else {
            br#"{"decision":"reject","reason":"request exceeds the configured input-token budget"}"#
                .to_vec()
        });
    }
    if action != "estimate"
        || exact_member(&request, "kind") != Some(&PythonValue::String("gemini".into()))
    {
        return None;
    }
    let PythonValue::Integer(tpm) = exact_member(&request, "tpm")? else {
        return None;
    };
    if tpm.parse::<u64>().ok()? == 0 {
        return None;
    }
    let response = exact_member(&request, "count_response")?;
    let PythonValue::Integer(digits) = exact_member(response, "totalTokens")? else {
        return None;
    };
    if digits.starts_with('-') {
        return None;
    }
    if digits
        .parse::<u64>()
        .ok()
        .and_then(|n| {
            (n / 10)
                .checked_mul(11)
                .and_then(|q| q.checked_add((n % 10 * 11).div_ceil(10)))
        })
        .is_some()
    {
        return None;
    }
    let mut carry = 9_u32;
    let mut product = Vec::with_capacity(digits.len() + 3);
    for digit in digits.bytes().rev() {
        let n = u32::from(digit.checked_sub(b'0')?) * 11 + carry;
        product.push((n % 10) as u8 + b'0');
        carry = n / 10;
    }
    while carry > 0 {
        product.push((carry % 10) as u8 + b'0');
        carry /= 10;
    }
    if !product.is_empty() {
        product.remove(0);
    }
    while product.len() > 1 && product.last() == Some(&b'0') {
        product.pop();
    }
    if product.is_empty() {
        product.push(b'0');
    }
    product.reverse();
    let value = std::str::from_utf8(&product).ok()?;
    Some(format!(r#"{{"decision":"estimate","input_tokens":{value}}}"#).into_bytes())
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

// `wide_integer_response` answers only for an action spelled "preflight" or
// "estimate". Without a backslash a JSON string is its raw bytes, so when
// neither word appears (and no escape could spell one) it cannot answer.
fn may_hold_wide_integer(input: &[u8]) -> bool {
    input.contains(&b'\\')
        || contains_bytes(input, b"preflight")
        || contains_bytes(input, b"estimate")
}

pub fn provider_admission_json(input: &[u8]) -> Vec<u8> {
    if may_hold_wide_integer(input)
        && let Some(answer) = wide_integer_response(input)
    {
        return answer;
    }
    let result = serde_json::from_slice::<Value>(input)
        .map_err(|_| "invalid_request")
        .and_then(|r| process(&r));
    serde_json::to_vec(&match result {
        Ok(v) => v,
        Err(e) => json!({"error":e}),
    })
    .expect("JSON response")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn p0_retry_delay_is_bounded() {
        assert_eq!(retry(&json!({"retry_after":"1e300"})), 86400.0);
        assert_eq!(
            retry(
                &json!({"raw":r#"{"error":{"details":[{"@type":"type.googleapis.com/google.rpc.RetryInfo","retryDelay":"1e300s"}]}}"#})
            ),
            86400.0
        );
    }
    #[test]
    fn estimate_keeps_large_integer_exact_without_wrapping() {
        let request = br#"{"action":"estimate","kind":"gemini","tpm":1,"body_bytes":1,"count_response":{"totalTokens":18446744073709551615}}"#;
        assert_eq!(
            provider_admission_json(request),
            br#"{"decision":"estimate","input_tokens":20291418481080506777}"#
        );
        let request = br#"{"action":"estimate","kind":"gemini","tpm":1,"body_bytes":1,"count_response":{"totalTokens":18446744073709551616}}"#;
        assert_eq!(
            provider_admission_json(request),
            br#"{"decision":"estimate","input_tokens":20291418481080506778}"#
        );
        let request =
            br#"{"action":"preflight","limits":{"tpm":1},"input_tokens":20291418481080506777}"#;
        let answer: Value = serde_json::from_slice(&provider_admission_json(request)).unwrap();
        assert_eq!(
            answer["reason"],
            "request exceeds the configured input-token budget"
        );
    }
    #[test]
    fn escaped_action_spelling_keeps_the_wide_integer_answer() {
        let request =
            br#"{"action":"preflight","limits":{"tpm":1},"input_tokens":20291418481080506777}"#;
        assert_eq!(
            provider_admission_json(request),
            br#"{"decision":"reject","reason":"request exceeds the configured input-token budget"}"#
        );
        let request = br#"{"action":"limits","limits":{"rpm":1,"tpm":3}}"#;
        assert!(!may_hold_wide_integer(request));
    }
    #[test]
    fn matches_shared_admission_cases() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../server/tests/data/provider-admission-cases.json"
        ))
        .unwrap();
        for case in fixture["cases"].as_array().unwrap() {
            let actual: Value = serde_json::from_slice(&provider_admission_json(
                &serde_json::to_vec(&case["request"]).unwrap(),
            ))
            .unwrap();
            assert_eq!(actual, case["expected"], "{}", case["name"]);
        }
    }
    fn ask(state: &Value, now: f64, id: &str, input: u64) -> Value {
        let request = json!({"action":"admit", "kind":"gemini", "now":now, "id":id, "input_tokens":input,
            "limits":{"rpm":30,"tpm":16000,"rpd":100}, "state":state});
        serde_json::from_slice(&provider_admission_json(
            &serde_json::to_vec(&request).unwrap(),
        ))
        .unwrap()
    }

    /// I-797: a request over the budget waits for an empty window, keeps its
    /// turn from smaller requests, and is sent by itself.
    #[test]
    fn a_request_over_the_budget_is_sent_by_itself_in_its_turn() {
        let empty = json!({"events":[],"day":"","daily":0,"not_before":0});
        let start = 1_790_917_200.0;
        let first = ask(&empty, start, "a", 5000);
        let second = ask(&first["state"], start + 10.0, "b", 5000);
        assert_eq!(second["decision"], "admit");

        // The last send, not the oldest, has to leave the window.
        let waits = ask(&second["state"], start + 20.0, "long", 15000);
        assert_eq!(
            (&waits["decision"], &waits["seconds"]),
            (&json!("wait"), &json!(52.0))
        );
        // A small request that would fit waits for the long one's turn.
        let small = ask(&waits["state"], start + 63.0, "c", 100);
        assert_eq!(
            (&small["decision"], &small["seconds"]),
            (&json!("wait"), &json!(14.0))
        );
        let sent = ask(&small["state"], start + 72.0, "long", 15000);
        assert_eq!(sent["decision"], "admit");
        assert_eq!(sent["state"]["turns"].as_array().unwrap().len(), 1);
        assert_eq!(sent["state"]["turns"][0]["id"], "c");
        // It fills the window by itself.
        let after = ask(&sent["state"], start + 77.0, "c", 100);
        assert_eq!(
            (&after["decision"], &after["seconds"]),
            (&json!("wait"), &json!(57.0))
        );

        // A turn nobody took passes on.
        let left = ask(&waits["state"], start + 78.0, "c", 100);
        assert_eq!(left["decision"], "admit");
        assert!(left["state"].get("turns").is_none());
        // One given back frees the others at once.
        let request = json!({"action":"leave", "state":waits["state"], "id":"long"});
        let state = process(&request).unwrap()["state"].clone();
        assert!(state.get("turns").is_none());
        assert_eq!(ask(&state, start + 21.0, "c", 100)["decision"], "admit");
    }

    /// Each waiting request goes in the order it came, however many wait.
    #[test]
    fn waiting_requests_go_in_the_order_they_came() {
        let mut state = json!({"events":[],"day":"","daily":0,"not_before":0});
        // Wakes: when, who, input; a wait puts its request back at its time.
        let mut due = vec![
            (0.0, "first", 5000),
            (2.0, "long", 15000),
            (3.0, "small", 3000),
            (4.0, "small too", 3000),
            (5.0, "long too", 15000),
        ];
        let mut sent = Vec::new();
        while !due.is_empty() {
            due.sort_by(|a, b| f64::total_cmp(&a.0, &b.0));
            let (now, id, input) = due.remove(0);
            let answer = ask(&state, now, id, input);
            state = answer["state"].clone();
            match answer["decision"].as_str() {
                Some("admit") => sent.push((id, now)),
                _ => due.push((now + answer["seconds"].as_f64().unwrap(), id, input)),
            }
            assert!(now < 400.0);
        }
        assert_eq!(
            sent,
            [
                ("first", 0.0),
                ("long", 62.0),
                ("small", 124.0),
                ("small too", 124.0),
                ("long too", 186.0)
            ]
        );
        assert!(state.get("turns").is_none());

        // A small request already waiting goes before a long one that came later.
        let full = ask(
            &json!({"events":[],"day":"","daily":0,"not_before":0}),
            0.0,
            "full",
            12000,
        );
        let small = ask(&full["state"], 2.0, "small", 3000);
        let long = ask(&small["state"], 30.0, "long", 15000);
        assert_eq!(long["seconds"], 37.0);
        let sent = ask(&long["state"], 62.0, "small", 3000);
        assert_eq!(sent["decision"], "admit");
        let long = ask(&sent["state"], 67.0, "long", 15000);
        assert_eq!(long["seconds"], 57.0);
    }

    #[test]
    fn preflight_marks_a_request_over_the_budget() {
        for (input, answer) in [
            (14400, json!({"decision":"continue"})),
            (14401, json!({"decision":"continue","alone":true})),
        ] {
            let request = json!({"action":"preflight","limits":{"tpm":16000},"input_tokens":input});
            assert_eq!(process(&request).unwrap(), answer);
        }
    }

    #[test]
    fn effective_limits_need_no_clock_and_do_not_overflow() {
        let request = json!({"action":"limits","limits":{"rpm":1,"tpm":u64::MAX}});
        let actual: Value = serde_json::from_slice(&provider_admission_json(
            &serde_json::to_vec(&request).unwrap(),
        ))
        .unwrap();
        assert_eq!(actual, json!({"rpm":1,"tpm":16602069666338596453_u64}));
    }
    #[test]
    fn retry_after_accepts_numeric_timezone() {
        let request = json!({"action":"retry","now":0,"retry_after":"Thu, 01 Jan 1970 00:02:00 +0000","raw":""});
        let actual: Value = serde_json::from_slice(&provider_admission_json(
            &serde_json::to_vec(&request).unwrap(),
        ))
        .unwrap();
        assert_eq!(actual["seconds"], 120.0);
    }
}
