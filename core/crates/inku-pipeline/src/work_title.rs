//! A work's title (2026-11-28): the rule every host keeps a title by, and the
//! optional `generate_title` request that names a new work from its
//! description.
//!
//! A title is the author's and optional. It is one line, 1 to
//! [`MAX_WORK_TITLE_CHARS`] characters once the outer spaces are trimmed; an
//! empty title is no title. The request runs only when the author turned on
//! automatic titles, reads the description alone (its labels cut), and never
//! stops a run: a failed or unusable answer leaves the work without a title.

use inku_ddl::ResolvedInstructionLanguage;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::prompts::{LlmPrompt, LlmStage, PromptError, PromptLimits};

/// Distinct work-title prompt edition.
pub const WORK_TITLE_PROMPT_ID: &str = "inku.work-title-prompt.v1";

/// The longest title, in characters, after the outer spaces are trimmed.
pub const MAX_WORK_TITLE_CHARS: usize = 100;

/// Why a title cannot be kept.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkTitleError {
    /// Longer than [`MAX_WORK_TITLE_CHARS`].
    TooLong,
    /// A line break or another control character.
    ControlCharacter,
}

/// The title kept for `text`: trimmed, or `None` when nothing is left.
pub fn normalize_work_title(text: &str) -> Result<Option<String>, WorkTitleError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || c == '\u{2028}' || c == '\u{2029}')
    {
        return Err(WorkTitleError::ControlCharacter);
    }
    if trimmed.chars().count() > MAX_WORK_TITLE_CHARS {
        return Err(WorkTitleError::TooLong);
    }
    Ok(Some(trimmed.to_owned()))
}

const SYSTEM_JA: &str = r#"あなたは、言葉から絵を作るアプリ inku の作品に名を付ける者である。作者の記述を読み、その記述から描く作品に、作品名を一つだけ付ける。

# 付け方
- 記述の言葉から付ける。記述に無い主題、物語、感情を足さない。
- 1行で短く書く。おおむね2〜15字。
- 記述を丸ごと写さない。
- かぎかっこ、引用符、句点、番号、「無題」を付けない。"#;

const SYSTEM_EN: &str = r#"You name works for inku, an app that makes pictures from words. Read the author's description and give the work drawn from it exactly one title.

# How to name
- Take the title from the description's words. Add no subject, story, or feeling the description does not have.
- Write one short line, about one to six words.
- Do not copy the whole description.
- Add no quotation marks, final period, number, or "Untitled"."#;

/// Exact title response shape.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorkTitleResponse {
    pub title: String,
}

impl WorkTitleResponse {
    /// The title to keep, when the answer gives one the rule accepts. One
    /// pair of brackets or quotation marks around the whole answer is cut.
    pub fn title(&self) -> Option<String> {
        let mut text = self.title.trim();
        for (open, close) in [
            ('「', '」'),
            ('『', '』'),
            ('“', '”'),
            ('"', '"'),
            ('‘', '’'),
            ('\'', '\''),
        ] {
            if let Some(inner) = text
                .strip_prefix(open)
                .and_then(|rest| rest.strip_suffix(close))
            {
                text = inner;
                break;
            }
        }
        normalize_work_title(text).ok().flatten()
    }
}

/// Build the optional `generate_title` request from the description.
pub fn build_work_title_prompt(
    description: &str,
    language: ResolvedInstructionLanguage,
    limits: PromptLimits,
) -> Result<LlmPrompt, PromptError> {
    crate::prompts::require_nonempty("description", description)?;
    crate::prompts::require_within("description", description.len(), limits.max_source_bytes)?;
    let system = match language {
        ResolvedInstructionLanguage::Ja => SYSTEM_JA,
        ResolvedInstructionLanguage::En => SYSTEM_EN,
    }
    .to_owned();
    let message = serde_json::to_string(&json!({ "description": description }))
        .map_err(|_| PromptError::Serialization)?;
    crate::prompts::finish_prompt(LlmPrompt {
        schema_id: crate::prompts::LLM_PROMPT_SCHEMA_ID.to_owned(),
        prompt_id: WORK_TITLE_PROMPT_ID.to_owned(),
        stage: LlmStage::GenerateTitle,
        action_name: LlmStage::GenerateTitle.action_name().to_owned(),
        instruction_language: language,
        system,
        message,
        response_schema: json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["title"],
            "properties": { "title": { "type": "string" } }
        }),
        prompt_digest: String::new(),
        saijiki_asset_id: None,
        saijiki_asset_digest: None,
        macro_catalog_digest: None,
        base_source_digest: None,
        base_compiler_lock_digest: None,
        images: Vec::new(),
    })
}

/// Parse a title response, bounded like any response.
pub fn parse_work_title_response(
    response_text: &str,
    limits: PromptLimits,
) -> Result<WorkTitleResponse, PromptError> {
    crate::prompts::parse_bounded(response_text, limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_trimmed_and_an_empty_one_is_none() {
        assert_eq!(
            normalize_work_title("  灯台の夜　"),
            Ok(Some("灯台の夜".to_owned()))
        );
        assert_eq!(normalize_work_title(" \u{3000} "), Ok(None));
        assert_eq!(normalize_work_title(""), Ok(None));
    }

    #[test]
    fn a_title_is_one_line_of_at_most_a_hundred_characters() {
        assert_eq!(
            normalize_work_title("灯台\n夜"),
            Err(WorkTitleError::ControlCharacter)
        );
        assert_eq!(
            normalize_work_title("灯台\u{2028}夜"),
            Err(WorkTitleError::ControlCharacter)
        );
        let hundred = "字".repeat(MAX_WORK_TITLE_CHARS);
        assert_eq!(normalize_work_title(&hundred), Ok(Some(hundred.clone())));
        assert_eq!(
            normalize_work_title(&format!("{hundred}字")),
            Err(WorkTitleError::TooLong)
        );
    }

    #[test]
    fn an_answer_in_brackets_keeps_what_is_inside() {
        let answer = |title: &str| {
            WorkTitleResponse {
                title: title.to_owned(),
            }
            .title()
        };
        assert_eq!(answer("「灯台の夜」"), Some("灯台の夜".to_owned()));
        assert_eq!(
            answer("\"Night Lighthouse\""),
            Some("Night Lighthouse".to_owned())
        );
        assert_eq!(answer("「」"), None);
        assert_eq!(answer("灯台\n夜"), None);
    }
}
