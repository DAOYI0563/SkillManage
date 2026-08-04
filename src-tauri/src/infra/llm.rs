use crate::contracts::Skill;
use crate::error::{AppError, AppResult};
use crate::infra::config::ConfigStore;
use crate::infra::db::SqliteRepository;
use chrono::Utc;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const CATEGORIES: &[&str] = &[
    "图像与多媒体生成",
    "文档/PPT/排版",
    "学术论文与研究",
    "代码开发与调试",
    "云服务与基础设施",
    "浏览器与自动化",
    "思维视角与顾问",
    "数据分析与科研工具",
    "Agent/工作流编排",
    "其他",
];

#[derive(Clone)]
pub struct LlmService {
    repo: SqliteRepository,
    config: ConfigStore,
    client: reqwest::Client,
}

impl LlmService {
    pub fn new(repo: SqliteRepository, config: ConfigStore) -> Self {
        Self {
            repo,
            config,
            client: reqwest::Client::new(),
        }
    }

    pub async fn analyze_skill(&self, skill_id: i64) -> AppResult<Skill> {
        let skill = self.repo.get_skill(skill_id)?;
        let path = Path::new(&skill.path).join("SKILL.md");
        let body = if path.is_file() {
            fs::read_to_string(path)?
                .chars()
                .take(12_000)
                .collect::<String>()
        } else {
            String::new()
        };
        let cfg = self.config.load(true)?;
        if !cfg.configured {
            return Err(AppError::InvalidInput(
                "LLM 未配置：请填写 Base URL、API Key 和模型".into(),
            ));
        }
        let api_key = cfg.api_key.unwrap_or_default();
        let url = chat_url(&cfg.base_url);
        let prompt = prompt(&skill.name, &skill.description, &body);
        let mut payload = json!({
            "model": cfg.model,
            "messages": [
                {"role":"system","content":"You return strict JSON only."},
                {"role":"user","content":prompt}
            ],
            "temperature": 0.2,
            "response_format": {"type":"json_object"}
        });
        let mut response = self
            .client
            .post(&url)
            .bearer_auth(&api_key)
            .timeout(std::time::Duration::from_secs_f64(cfg.timeout))
            .json(&payload)
            .send()
            .await
            .map_err(|e| AppError::Llm(e.to_string()))?;
        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            if text.contains("response_format") {
                payload
                    .as_object_mut()
                    .map(|object| object.remove("response_format"));
                response = self
                    .client
                    .post(&url)
                    .bearer_auth(&api_key)
                    .timeout(std::time::Duration::from_secs_f64(cfg.timeout))
                    .json(&payload)
                    .send()
                    .await
                    .map_err(|e| AppError::Llm(e.to_string()))?;
            } else {
                return Err(AppError::Llm(format!(
                    "HTTP {status}: {}",
                    truncate(&text, 500)
                )));
            }
        }
        let status = response.status();
        let response_json: Value = response
            .json()
            .await
            .map_err(|e| AppError::Llm(format!("响应不是 JSON: {e}")))?;
        if !status.is_success() {
            return Err(AppError::Llm(format!(
                "HTTP {status}: {}",
                truncate(&response_json.to_string(), 500)
            )));
        }
        let content = response_json
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .ok_or_else(|| AppError::Llm("响应缺少 choices[0].message.content".into()))?;
        let parsed = extract_json(content)?;
        let zh = limit_chinese_summary(
            parsed
                .get("summary_zh")
                .or_else(|| parsed.get("function_summary_zh"))
                .and_then(Value::as_str)
                .unwrap_or(""),
        );
        let en = truncate(
            parsed
                .get("summary_en")
                .or_else(|| parsed.get("function_summary_en"))
                .and_then(Value::as_str)
                .unwrap_or(""),
            1200,
        );
        let category = canonical_category(
            parsed
                .get("category")
                .and_then(Value::as_str)
                .unwrap_or("其他"),
        );
        let tags = normalize_tags(
            &category,
            parsed
                .get("tags")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[]),
        );
        self.repo.update_analysis(
            skill_id,
            &zh,
            &en,
            &category,
            &serde_json::to_string(&tags)?,
            &Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        )
    }
}

fn chat_url(base: &str) -> String {
    let base = base.trim_end_matches('/');
    if base.ends_with("/chat/completions") {
        base.to_owned()
    } else if base.ends_with("/v1") {
        format!("{base}/chat/completions")
    } else {
        format!("{base}/v1/chat/completions")
    }
}

fn prompt(name: &str, description: &str, body: &str) -> String {
    format!(
        "你是本地 Agent Skill 管理器的分析服务。用一句简体中文总结功能，生成英文总结。\n分类是唯一的高层主领域，只能从以下选项选择一个：{}。标签是分类之下的细粒度能力、技术、对象或使用场景，可以有 0-6 个；不要重复分类名称、分类中的宽泛词或分类的同义改写，也不要为了凑数生成标签。\n只返回 JSON：{{\"summary_zh\":\"...\",\"summary_en\":\"...\",\"category\":\"...\",\"tags\":[\"...\"]}}。\nSkill 名称：{name}\n原始 description：{description}\nSKILL.md：\n{body}",
        CATEGORIES.join("、")
    )
}

fn canonical_category(value: &str) -> String {
    let normalized = value.trim();
    CATEGORIES
        .iter()
        .find(|candidate| candidate.eq_ignore_ascii_case(normalized))
        .copied()
        .unwrap_or("其他")
        .to_owned()
}

fn normalize_tags(category: &str, values: &[Value]) -> Vec<String> {
    let category_key = normalize_label(category);
    let mut tags = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for value in values {
        let Some(raw) = value.as_str() else {
            continue;
        };
        let tag = truncate(raw.trim(), 24);
        let tag_key = normalize_label(&tag);
        if tag_key.is_empty()
            || tag_key == category_key
            || (tag_key.chars().count() >= 2
                && (category_key.contains(&tag_key) || tag_key.contains(&category_key)))
            || !seen.insert(tag_key)
        {
            continue;
        }
        tags.push(tag);
        if tags.len() == 6 {
            break;
        }
    }
    tags
}

fn normalize_label(value: &str) -> String {
    value.split_whitespace().collect::<String>().to_lowercase()
}

fn extract_json(text: &str) -> AppResult<Value> {
    if let Ok(value) = serde_json::from_str::<Value>(text.trim()) {
        return Ok(value);
    }
    let start = text
        .find('{')
        .ok_or_else(|| AppError::Llm("LLM 未返回 JSON".into()))?;
    let end = text
        .rfind('}')
        .ok_or_else(|| AppError::Llm("LLM 未返回完整 JSON".into()))?;
    serde_json::from_str(&text[start..=end])
        .map_err(|e| AppError::Llm(format!("JSON 解析失败: {e}")))
}

fn limit_chinese_summary(text: &str) -> String {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = normalized.chars();
    let mut result = String::new();
    for _ in 0..90 {
        if let Some(ch) = chars.next() {
            result.push(ch);
            if "。！？!?".contains(ch) {
                break;
            }
        } else {
            break;
        }
    }
    let trimmed = result.trim_end_matches(['，', ',', '；', ';', '：', ':', '、', ' ']);
    if trimmed.is_empty() {
        String::new()
    } else if trimmed
        .chars()
        .last()
        .is_some_and(|ch| "。！？!?".contains(ch))
    {
        trimmed.to_owned()
    } else {
        format!("{trimmed}。")
    }
}

fn truncate(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_compatible_chat_url() {
        assert_eq!(
            chat_url("https://api.example.com"),
            "https://api.example.com/v1/chat/completions"
        );
        assert_eq!(
            chat_url("https://api.example.com/v1"),
            "https://api.example.com/v1/chat/completions"
        );
    }

    #[test]
    fn extracts_embedded_json() {
        assert_eq!(
            extract_json("```json\n{\"category\":\"其他\"}\n```").unwrap()["category"],
            "其他"
        );
    }

    #[test]
    fn canonicalizes_categories_and_removes_category_like_tags() {
        assert_eq!(canonical_category("  代码开发与调试 "), "代码开发与调试");
        assert_eq!(canonical_category("一个未知分类"), "其他");

        let tags = normalize_tags(
            "代码开发与调试",
            &[
                Value::String("代码开发与调试".into()),
                Value::String("代码开发".into()),
                Value::String(" Rust ".into()),
                Value::String("rust".into()),
                Value::String("自动化测试".into()),
                Value::Null,
            ],
        );
        assert_eq!(tags, vec!["Rust", "自动化测试"]);
    }

    #[test]
    fn prompt_explains_the_category_and_tag_boundary() {
        let text = prompt("demo", "description", "body");
        assert!(text.contains("唯一的高层主领域"));
        assert!(text.contains("0-6 个"));
        assert!(text.contains("不要重复分类名称"));
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn analyzes_real_fixture_when_explicitly_enabled() {
        let Ok(root) = std::env::var("SKILLMANAGE_REAL_LLM_ROOT") else {
            return;
        };
        let Ok(env_path) = std::env::var("SKILLMANAGE_REAL_LLM_ENV") else {
            return;
        };
        let temp = tempfile::tempdir().unwrap();
        let repo = SqliteRepository::new(temp.path().join("db.sqlite"));
        repo.initialize().unwrap();
        let agent = repo.create_agent("LLM", Path::new(&root)).unwrap();
        crate::infra::scanner::SkillEngine::new(repo.clone())
            .sync_agent(agent.id)
            .unwrap();
        let skill = repo
            .list_skills("active", Some(agent.id))
            .unwrap()
            .remove(0);
        let config = ConfigStore::new(
            temp.path().join("settings.json"),
            Some(Path::new(&env_path).to_path_buf()),
        );
        let analyzed = LlmService::new(repo, config)
            .analyze_skill(skill.id)
            .await
            .unwrap();
        assert!(!analyzed.function_summary_zh.unwrap_or_default().is_empty());
        assert!(!analyzed.function_category.unwrap_or_default().is_empty());
    }
}
