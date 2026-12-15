use crate::{ResolvedInstructionLanguage as Language, numeric_range::measure};
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PlanPhrase {
    pub kind: String,
    pub words: String,
    pub numbers: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub core_name: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub solved: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub law: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partner: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<String>,
}
impl PlanPhrase {
    pub fn valid(&self, lang: Language) -> bool {
        !self.words.trim().is_empty()
            && !self.words.contains(['「', '」', '“', '”', '"', '\n', '\r'])
            && (self.numbers.is_empty()
                || self
                    .numbers
                    .iter()
                    .map(|s| measure(s, lang))
                    .collect::<Option<Vec<_>>>()
                    .is_some_and(|v| crate::placement_record::valid(&self.kind, &v)))
    }
    pub fn written(&self, ja: bool) -> String {
        let n = &self.numbers;
        let count = match self.kind.as_str() {
            "point" => 2,
            "angle" => 1,
            _ => 4,
        };
        let text = if n.len() == count {
            body(&self.kind, n, ja)
        } else {
            String::new()
        };
        if self.words.is_empty() && self.solved {
            return match (ja, self.kind.as_str()) {
                (true, "point") => format!("画面の{text}の位置に、"),
                (true, "segment") => format!("画面の{text}、"),
                (false, "segment") => format!(" {text}"),
                _ => format!(" at {text}"),
            };
        }
        match (ja, self.kind.as_str()) {
            (true, "angle") => format!("「{}」（{text}）の", self.words),
            (true, _) => format!("「{}」（{text}）に、", self.words),
            (false, "angle") => format!("with orientation \"{}\" ({text})", self.words),
            (false, _) => format!(" at \"{}\" ({text})", self.words),
        }
    }
}
pub fn body(kind: &str, n: &[String], ja: bool) -> String {
    match (kind, ja) {
        ("path", _) => {
            let points = n
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| {
                    if ja {
                        format!("横{}、縦{}", p[0], p[1])
                    } else {
                        format!("horizontal {}, vertical {}", p[0], p[1])
                    }
                })
                .collect::<Vec<_>>();
            if ja {
                format!("{}まで", points.join("から"))
            } else {
                format!("from {}", points.join(" to "))
            }
        }
        ("angle", true) => format!("回転{}度", n[0]),
        ("angle", false) => format!(
            "rotated {} degree{}",
            n[0],
            if n[0] == "1" { "" } else { "s" }
        ),
        ("point", true) => format!("横{}、縦{}", n[0], n[1]),
        ("range", true) => format!("横{}〜{}、縦{}〜{}", n[0], n[1], n[2], n[3]),
        (_, true) => format!("横{}、縦{}から横{}、縦{}まで", n[0], n[1], n[2], n[3]),
        ("point", false) => format!("horizontal {}, vertical {}", n[0], n[1]),
        ("range", false) => format!(
            "horizontal {} to {}, vertical {} to {}",
            n[0], n[1], n[2], n[3]
        ),
        (_, false) => format!(
            "from horizontal {}, vertical {} to horizontal {}, vertical {}",
            n[0], n[1], n[2], n[3]
        ),
    }
}
