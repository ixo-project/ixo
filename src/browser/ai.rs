use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::{AiConfig, AiSkillConfig};

/// Maximum UTF-8 characters kept per extracted webpage context so memory and token usage stay lean.
pub const MAX_PAGE_CONTEXT_CHARS: usize = 12_000;
/// Maximum total characters across multi-tab contexts.
pub const MAX_TOTAL_CONTEXT_CHARS: usize = 24_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiProviderPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub endpoint: &'static str,
    pub default_model: &'static str,
    pub requires_api_key: bool,
    pub hint: &'static str,
    pub setup_url: &'static str,
    pub setup_cta: &'static str,
    pub setup_steps: &'static [&'static str],
}

pub const PROVIDER_PRESETS: &[AiProviderPreset] = &[
    AiProviderPreset {
        id: "gemini",
        label: "Google Gemini",
        endpoint: "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions",
        default_model: "gemini-2.5-flash",
        requires_api_key: true,
        hint: "Free tier available via Google AI Studio",
        setup_url: "https://aistudio.google.com/apikey",
        setup_cta: "Open Google AI Studio ↗",
        setup_steps: &[
            "Sign in with Google",
            "Click \"Create API key\" (Free tier)",
            "Paste key above and click Save Key",
        ],
    },
    AiProviderPreset {
        id: "ollama",
        label: "Local Ollama",
        endpoint: "http://127.0.0.1:11434/v1/chat/completions",
        default_model: "llama3.2",
        requires_api_key: false,
        hint: "100% local & free (no API key needed)",
        setup_url: "https://ollama.com/download",
        setup_cta: "Download Ollama ↗",
        setup_steps: &[
            "Install Ollama on your PC",
            "Run `ollama run llama3.2` in terminal",
            "No API key needed — start chatting locally",
        ],
    },
    AiProviderPreset {
        id: "groq",
        label: "Groq",
        endpoint: "https://api.groq.com/openai/v1/chat/completions",
        default_model: "llama-3.3-70b-versatile",
        requires_api_key: true,
        hint: "Ultra-fast inference with free tier",
        setup_url: "https://console.groq.com/keys",
        setup_cta: "Open Groq Console ↗",
        setup_steps: &[
            "Sign in at console.groq.com",
            "Create a free API key",
            "Paste above and click Save Key",
        ],
    },
    AiProviderPreset {
        id: "openrouter",
        label: "OpenRouter",
        endpoint: "https://openrouter.ai/api/v1/chat/completions",
        default_model: "google/gemini-2.5-flash",
        requires_api_key: true,
        hint: "Access multiple models with one key",
        setup_url: "https://openrouter.ai/keys",
        setup_cta: "Open OpenRouter Keys ↗",
        setup_steps: &[
            "Sign in at openrouter.ai",
            "Create an API key (supports free `:free` models)",
            "Paste above and click Save Key",
        ],
    },
    AiProviderPreset {
        id: "openai",
        label: "OpenAI",
        endpoint: "https://api.openai.com/v1/chat/completions",
        default_model: "gpt-4o-mini",
        requires_api_key: true,
        hint: "OpenAI API platform",
        setup_url: "https://platform.openai.com/api-keys",
        setup_cta: "Open OpenAI Keys ↗",
        setup_steps: &[
            "Sign in at platform.openai.com",
            "Create a new secret key",
            "Paste above and click Save Key",
        ],
    },
    AiProviderPreset {
        id: "deepseek",
        label: "DeepSeek",
        endpoint: "https://api.deepseek.com/chat/completions",
        default_model: "deepseek-chat",
        requires_api_key: true,
        hint: "DeepSeek API platform",
        setup_url: "https://platform.deepseek.com/api_keys",
        setup_cta: "Open DeepSeek Platform ↗",
        setup_steps: &[
            "Sign in at platform.deepseek.com",
            "Create an API key",
            "Paste above and click Save Key",
        ],
    },
    AiProviderPreset {
        id: "custom",
        label: "Custom OpenAI-Compatible",
        endpoint: "",
        default_model: "",
        requires_api_key: false,
        hint: "Any OpenAI-compatible /chat/completions URL (e.g. LM Studio)",
        setup_url: "",
        setup_cta: "",
        setup_steps: &[
            "Enter any OpenAI-compatible `/v1/chat/completions` URL below",
            "Add API key if your server requires one",
        ],
    },
];

pub fn preset_for(provider_id: &str) -> &'static AiProviderPreset {
    PROVIDER_PRESETS
        .iter()
        .find(|p| p.id.eq_ignore_ascii_case(provider_id.trim()))
        .unwrap_or(&PROVIDER_PRESETS[0])
}

pub fn resolved_endpoint(cfg: &AiConfig) -> String {
    let custom = cfg.endpoint.trim();
    if !custom.is_empty() {
        custom.to_string()
    } else {
        preset_for(&cfg.provider).endpoint.to_string()
    }
}

pub fn resolved_model(cfg: &AiConfig) -> String {
    let custom = cfg.model.trim();
    if !custom.is_empty() {
        custom.to_string()
    } else {
        preset_for(&cfg.provider).default_model.to_string()
    }
}

/// Built-in Dia-style quick prompt skills available in the AI side panel & Command Palette.
pub fn builtin_skills() -> Vec<AiSkillConfig> {
    vec![
        AiSkillConfig {
            command: "/tldr".into(),
            label: "Summarize".into(),
            prompt: "Give a concise bullet-point summary (TL;DR) of the key takeaways from this page."
                .into(),
        },
        AiSkillConfig {
            command: "/explain".into(),
            label: "Explain".into(),
            prompt: "Explain the main concept on this page simply and clearly, avoiding jargon."
                .into(),
        },
        AiSkillConfig {
            command: "/email".into(),
            label: "Draft Reply".into(),
            prompt: "Draft a clear, polite, concise reply or message based on the content of this page."
                .into(),
        },
        AiSkillConfig {
            command: "/translate".into(),
            label: "Translate".into(),
            prompt: "Translate the main content or selected text cleanly into natural Indonesian (or English if it is already Indonesian)."
                .into(),
        },
    ]
}

/// Expand leading slash-command skills (e.g. `/tldr`, `/explain extra note`) into full prompts.
pub fn expand_skill_prompt(input: &str, custom_skills: &[AiSkillConfig]) -> String {
    let trimmed = input.trim();
    if !trimmed.starts_with('/') {
        return trimmed.to_string();
    }
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let cmd = parts.next().unwrap_or("");
    let rest = parts.next().map(str::trim).unwrap_or("");

    let all = custom_skills
        .iter()
        .cloned()
        .chain(builtin_skills().into_iter());
    for skill in all {
        if skill.command.eq_ignore_ascii_case(cmd) {
            return if rest.is_empty() {
                skill.prompt
            } else {
                format!("{}\n\nAdditional instruction: {}", skill.prompt, rest)
            };
        }
    }
    trimmed.to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageContext {
    pub title: String,
    pub url: String,
    pub text: String,
    pub selection: Option<String>,
}

/// Safely truncate text to at most `max_chars` Unicode scalar values.
pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars).collect();
    out.push_str("\n[truncated]");
    out
}

/// Format one or more extracted browser tabs into a compact, token-efficient system context block.
pub fn format_page_contexts(contexts: &[PageContext]) -> String {
    if contexts.is_empty() {
        return String::new();
    }
    let per_tab = (MAX_TOTAL_CONTEXT_CHARS / contexts.len()).min(MAX_PAGE_CONTEXT_CHARS);
    let mut out = String::from("Browser page context (user-approved, on-demand):\n");
    for (i, ctx) in contexts.iter().enumerate() {
        out.push_str(&format!(
            "\n--- Tab {}: {} ({}) ---\n",
            i + 1,
            ctx.title.trim(),
            ctx.url.trim()
        ));
        if let Some(ref sel) = ctx.selection {
            let sel_t = sel.trim();
            if !sel_t.is_empty() {
                out.push_str("Selected text:\n");
                out.push_str(&truncate_chars(sel_t, 3000));
                out.push_str("\n\n");
            }
        }
        let body = ctx.text.trim();
        if !body.is_empty() {
            out.push_str(&truncate_chars(body, per_tab));
            out.push('\n');
        }
    }
    out
}

fn build_request_body(
    model: &str,
    history: &[ChatMessage],
    contexts: &[PageContext],
) -> serde_json::Value {
    let mut messages: Vec<serde_json::Value> = Vec::with_capacity(history.len() + 2);
    let mut system_prompt = String::from(
        "You are Ixo AI, a concise, helpful assistant built into Ixo Browser. \
         Answer directly and clearly. Match the user's language (Indonesian or English).",
    );
    let ctx_block = format_page_contexts(contexts);
    if !ctx_block.is_empty() {
        system_prompt.push_str("\n\n");
        system_prompt.push_str(&ctx_block);
    }
    messages.push(serde_json::json!({
        "role": "system",
        "content": system_prompt,
    }));
    // Keep the last 16 turns to bound memory & prompt tokens cleanly.
    let start = history.len().saturating_sub(16);
    for msg in &history[start..] {
        messages.push(serde_json::json!({
            "role": msg.role,
            "content": msg.content,
        }));
    }
    serde_json::json!({
        "model": model,
        "messages": messages,
        "temperature": 0.4,
    })
}

fn parse_completion_response(raw: &str) -> Result<String, String> {
    let v: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("Invalid AI response JSON: {e}"))?;
    if let Some(err) = v.get("error") {
        let msg = err
            .get("message")
            .and_then(|m| m.as_str())
            .or_else(|| err.as_str())
            .unwrap_or("Provider returned an error");
        return Err(msg.to_string());
    }
    if let Some(content) = v
        .pointer("/choices/0/message/content")
        .and_then(|c| c.as_str())
    {
        let trimmed = content.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.to_string());
        }
    }
    Err("AI response contained no message content".to_string())
}

/// Execute a single OpenAI-compatible `/chat/completions` request synchronously (intended to run
/// on an on-demand worker thread so the Iced UI stays 100% responsive and 0 background threads
/// stay alive when idle).
pub fn send_chat_completion(
    cfg: &AiConfig,
    api_key: Option<&str>,
    history: &[ChatMessage],
    contexts: &[PageContext],
) -> Result<String, String> {
    let preset = preset_for(&cfg.provider);
    let endpoint = resolved_endpoint(cfg);
    if endpoint.is_empty() {
        return Err("AI endpoint URL is empty. Configure it in Settings -> AI Assistant.".into());
    }
    if !endpoint.starts_with("https://")
        && !endpoint.starts_with("http://127.0.0.1")
        && !endpoint.starts_with("http://localhost")
    {
        return Err("AI endpoint must use https:// (or http://localhost / 127.0.0.1 for local models).".into());
    }
    let model = resolved_model(cfg);
    if model.is_empty() {
        return Err("AI model name is empty. Configure it in Settings -> AI Assistant.".into());
    }
    let key = api_key.map(str::trim).unwrap_or("");
    if preset.requires_api_key && key.is_empty() {
        return Err(format!(
            "No API key configured for {}. Add one in Settings -> AI Assistant (or switch to Local Ollama).",
            preset.label
        ));
    }

    let body = build_request_body(&model, history, contexts);
    let body_str = serde_json::to_string(&body).map_err(|e| format!("JSON encode error: {e}"))?;

    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(45))
        .build();

    let mut req = agent
        .post(&endpoint)
        .set("Content-Type", "application/json")
        .set("User-Agent", concat!("Ixo/", env!("CARGO_PKG_VERSION")));
    if !key.is_empty() {
        req = req.set("Authorization", &format!("Bearer {key}"));
    }

    let (status, text) = match req.send_string(&body_str) {
        Ok(resp) => {
            let code = resp.status();
            let text = resp
                .into_string()
                .map_err(|e| format!("Failed reading AI response: {e}"))?;
            (code, text)
        }
        Err(ureq::Error::Status(code, resp)) => {
            let text = resp.into_string().unwrap_or_default();
            (code, text)
        }
        Err(ureq::Error::Transport(e)) => {
            return Err(if endpoint.contains("127.0.0.1") || endpoint.contains("localhost") {
                format!(
                    "Could not reach local AI server ({endpoint}). Is Ollama / LM Studio running? ({e})"
                )
            } else {
                format!("AI network request failed: {e}")
            });
        }
    };

    if status == 401 || status == 403 {
        return Err(format!("Authentication failed (HTTP {status}). Check your API key in Settings."));
    }
    if status == 429 {
        return Err("Rate limit exceeded (HTTP 429). Wait a moment or switch provider/model.".into());
    }
    if status >= 400 {
        if let Err(provider_msg) = parse_completion_response(&text) {
            return Err(format!("HTTP {status}: {provider_msg}"));
        }
        return Err(format!("AI provider error (HTTP {status})"));
    }

    parse_completion_response(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_presets_and_overrides_resolve_cleanly() {
        let mut cfg = AiConfig::default();
        assert!(!cfg.enabled);
        assert_eq!(
            resolved_endpoint(&cfg),
            "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions"
        );
        assert_eq!(resolved_model(&cfg), "gemini-2.5-flash");

        cfg.provider = "ollama".into();
        assert!(!preset_for(&cfg.provider).requires_api_key);
        assert_eq!(resolved_endpoint(&cfg), "http://127.0.0.1:11434/v1/chat/completions");

        cfg.endpoint = "http://localhost:1234/v1/chat/completions".into();
        cfg.model = "qwen2.5:7b".into();
        assert_eq!(resolved_endpoint(&cfg), "http://localhost:1234/v1/chat/completions");
        assert_eq!(resolved_model(&cfg), "qwen2.5:7b");
    }

    #[test]
    fn slash_skill_expansion_handles_builtin_and_custom() {
        let custom = vec![AiSkillConfig {
            command: "/bug".into(),
            label: "Bug Report".into(),
            prompt: "Summarize this page as a GitHub bug report.".into(),
        }];
        let expanded = expand_skill_prompt("/tldr", &custom);
        assert!(expanded.contains("TL;DR"));
        let expanded_custom = expand_skill_prompt("/bug keep it short", &custom);
        assert!(expanded_custom.contains("GitHub bug report"));
        assert!(expanded_custom.contains("keep it short"));
        assert_eq!(expand_skill_prompt("hello world", &custom), "hello world");
    }

    #[test]
    fn page_context_truncates_utf8_safely() {
        let text = "halo dunia 🚀 ".repeat(2000);
        let truncated = truncate_chars(&text, 100);
        assert!(truncated.ends_with("\n[truncated]"));
        assert!(truncated.chars().count() <= 115);
    }

    #[test]
    fn parses_openai_compatible_completion_and_errors() {
        let ok_json = r#"{"choices":[{"message":{"role":"assistant","content":"  Ringkasan singkat.  "}}]}"#;
        assert_eq!(parse_completion_response(ok_json).unwrap(), "Ringkasan singkat.");

        let err_json = r#"{"error":{"message":"Invalid API key"}}"#;
        assert_eq!(parse_completion_response(err_json).unwrap_err(), "Invalid API key");
    }

    #[test]
    fn provider_presets_include_beginner_setup_guides() {
        assert_eq!(PROVIDER_PRESETS.len(), 7);
        for preset in PROVIDER_PRESETS {
            if preset.id == "custom" {
                assert!(preset.setup_url.is_empty());
                assert!(preset.setup_cta.is_empty());
                assert_eq!(preset.setup_steps.len(), 2);
            } else {
                assert!(
                    preset.setup_url.starts_with("https://"),
                    "preset {} should have https setup_url",
                    preset.id
                );
                assert!(
                    !preset.setup_cta.is_empty(),
                    "preset {} should have setup_cta",
                    preset.id
                );
                assert_eq!(
                    preset.setup_steps.len(),
                    3,
                    "preset {} should have 3 setup steps",
                    preset.id
                );
            }
            for step in preset.setup_steps {
                assert!(!step.trim().is_empty());
            }
        }
        assert_eq!(preset_for("gemini").setup_url, "https://aistudio.google.com/apikey");
        assert_eq!(preset_for("ollama").setup_url, "https://ollama.com/download");
        assert_eq!(preset_for("groq").setup_url, "https://console.groq.com/keys");
        assert_eq!(preset_for("openrouter").setup_url, "https://openrouter.ai/keys");
        assert_eq!(preset_for("openai").setup_url, "https://platform.openai.com/api-keys");
        assert_eq!(preset_for("deepseek").setup_url, "https://platform.deepseek.com/api_keys");
    }

    #[test]
    fn encrypted_secret_string_roundtrips_with_aes_gcm() {
        let mut key = [0u8; 32];
        crate::storage::vault::fill_os_random(&mut key);
        let enc = crate::storage::vault::encrypt_secret_string(&key, "sk-test-secret-12345").unwrap();
        assert_ne!(enc.ciphertext_b64, "sk-test-secret-12345");
        let dec = crate::storage::vault::decrypt_secret_string(&key, &enc).unwrap();
        assert_eq!(dec.as_str(), "sk-test-secret-12345");
    }
}
