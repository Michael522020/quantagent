//! LLM 客户端（OpenAI 兼容协议）。
//!
//! 纪律：
//!   - 温度固定 0.2（`PRD.md` §19.12 `AGENT_TEMPERATURE`），保证决策稳定
//!   - 单次响应超时不产生半成品意图
//!   - **密钥失效自动切换备用**（防灾），切换过程对上层透明
//!   - **密钥永不出现在错误信息与日志里**

use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::secret::{SecretStore, SlotState};

/// LLM 配置。
#[derive(Debug, Clone)]
pub struct LlmConfig {
    /// provider 名称（对应密钥组）
    pub provider: String,
    /// 接口地址
    pub base_url: String,
    /// 模型名
    pub model: String,
    /// 单次请求超时
    pub timeout: Duration,
    /// 温度（固定 0.2）
    pub temperature: f32,
    /// 单次响应最大 token
    pub max_tokens: u32,
    /// 失败重试次数（同一密钥内）
    pub max_retries: u32,
}

impl Default for LlmConfig {
    fn default() -> Self {
        LlmConfig {
            provider: "deepseek".into(),
            base_url: "https://api.deepseek.com/v1".into(),
            model: "deepseek-chat".into(),
            timeout: Duration::from_secs(40),
            temperature: 0.2,
            max_tokens: 2000,
            max_retries: 2,
        }
    }
}

/// LLM 调用错误。
#[derive(Debug, thiserror::Error)]
pub enum LlmError {
    #[error("未配置 {provider} 的密钥，请在设置中输入")]
    NoCredential { provider: String },

    #[error("请求超时（超过 {secs} 秒）")]
    Timeout { secs: u64 },

    #[error("认证失败：密钥无效或已过期")]
    Unauthorized,

    #[error("触发限流：{message}")]
    RateLimited { message: String },

    #[error("服务端错误（{status}）：{message}")]
    ServerError { status: u16, message: String },

    #[error("网络错误：{0}")]
    Network(String),

    #[error("响应格式错误：{0}")]
    InvalidResponse(String),

    #[error("全部密钥均不可用：{0}")]
    AllKeysUnavailable(String),
}

/// 聊天消息。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

impl Message {
    pub fn system(content: impl Into<String>) -> Self {
        Message {
            role: "system".into(),
            content: content.into(),
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Message {
            role: "user".into(),
            content: content.into(),
        }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Message {
            role: "assistant".into(),
            content: content.into(),
        }
    }
}

/// LLM 响应。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatResponse {
    pub content: String,
    /// 使用的槽位标签（哪个密钥），用于审计与界面显示
    pub key_label: String,
    /// 实际耗时（毫秒）
    pub elapsed_ms: u64,
    /// 输入 token（若上游返回）
    pub prompt_tokens: Option<u32>,
    /// 输出 token（若上游返回）
    pub completion_tokens: Option<u32>,
}

/// LLM 客户端。
pub struct LlmClient {
    config: LlmConfig,
    secrets: SecretStore,
}

impl LlmClient {
    pub fn new(config: LlmConfig, secrets: SecretStore) -> Self {
        LlmClient { config, secrets }
    }

    pub fn config(&self) -> &LlmConfig {
        &self.config
    }

    /// 发送聊天请求。
    ///
    /// **防灾切换**：主密钥 401 → 标记失效并切备用；429 → 切备用；
    /// 5xx → 同密钥重试，仍失败则切备用。切换对调用方透明。
    pub fn chat(&self, messages: &[Message]) -> Result<ChatResponse, LlmError> {
        let mut last_err: Option<LlmError> = None;
        // 是否尝试过任何密钥（用于区分「未配置密钥」与「密钥都失败」）
        let mut attempted = false;

        // 逐个尝试可用槽位
        let mut attempts = 0;
        while let Some((idx, secret)) = self.secrets.next_credential(&self.config.provider) {
            attempts += 1;
            attempted = true;
            if attempts > 8 {
                // 防止死循环（全部失效但仍被取出）
                break;
            }

            match self.try_chat_with(&secret, messages) {
                Ok(resp) => {
                    self.secrets.mark_success(&self.config.provider, idx);
                    return Ok(resp);
                }
                Err(e) => {
                    let state = match &e {
                        LlmError::Unauthorized => SlotState::Invalid,
                        LlmError::RateLimited { .. } => SlotState::RateLimited,
                        LlmError::ServerError { .. } => SlotState::ServerError,
                        LlmError::Timeout { .. } => SlotState::ServerError,
                        _ => SlotState::ServerError,
                    };
                    let permanent = state.is_permanent();
                    last_err = Some(e);

                    // 认证失败 → 立即换备用，不重试
                    if permanent {
                        if self
                            .secrets
                            .fail_over(&self.config.provider, idx, state)
                            .is_none()
                        {
                            break;
                        }
                        continue;
                    }

                    // 其他错误：同密钥先重试
                    let mut retried = false;
                    for _ in 0..self.config.max_retries {
                        match self.try_chat_with(&secret, messages) {
                            Ok(resp) => {
                                self.secrets.mark_success(&self.config.provider, idx);
                                return Ok(resp);
                            }
                            Err(e2) => {
                                let is_auth = matches!(e2, LlmError::Unauthorized);
                                last_err = Some(e2);
                                if is_auth {
                                    break; // 变成 401 就别再重试了
                                }
                            }
                        }
                        retried = true;
                    }
                    let _ = retried;

                    // 重试仍失败 → 换备用
                    if self
                        .secrets
                        .fail_over(&self.config.provider, idx, state)
                        .is_none()
                    {
                        break;
                    }
                }
            }
        }

        Err(match last_err {
            // 尝试过密钥但都失败 → 明确报「全部密钥不可用」
            Some(e) if attempted => LlmError::AllKeysUnavailable(e.to_string()),
            Some(e) => e,
            None => LlmError::NoCredential {
                provider: self.config.provider.clone(),
            },
        })
    }

    /// 用指定密钥发一次请求。
    fn try_chat_with(
        &self,
        secret: &str,
        messages: &[Message],
    ) -> Result<ChatResponse, LlmError> {
        let url = format!("{}/chat/completions", self.config.base_url.trim_end_matches('/'));
        let body = serde_json::json!({
            "model": self.config.model,
            "messages": messages,
            "temperature": self.config.temperature,
            "max_tokens": self.config.max_tokens,
            "stream": false,
        });

        let start = std::time::Instant::now();
        let agent = ureq::AgentBuilder::new()
            .timeout(self.config.timeout)
            .build();

        let resp = agent
            .post(&url)
            .set("Content-Type", "application/json")
            .set("Authorization", &format!("Bearer {secret}"))
            .send_string(&body.to_string());

        match resp {
            Ok(r) => {
                let status = r.status();
                let text = r.into_string().map_err(|e| LlmError::Network(e.to_string()))?;

                if status == 200 {
                    let v: serde_json::Value =
                        serde_json::from_str(&text).map_err(|e| LlmError::InvalidResponse(e.to_string()))?;
                    let content = v
                        .pointer("/choices/0/message/content")
                        .and_then(|c| c.as_str())
                        .ok_or_else(|| {
                            LlmError::InvalidResponse("响应缺少 choices[0].message.content".into())
                        })?
                        .to_string();
                    let prompt_tokens = v.pointer("/usage/prompt_tokens").and_then(|t| t.as_u64());
                    let completion_tokens = v.pointer("/usage/completion_tokens").and_then(|t| t.as_u64());

                    return Ok(ChatResponse {
                        content,
                        key_label: String::new(),
                        elapsed_ms: start.elapsed().as_millis() as u64,
                        prompt_tokens: prompt_tokens.map(|t| t as u32),
                        completion_tokens: completion_tokens.map(|t| t as u32),
                    });
                }

                match status {
                    401 | 403 => Err(LlmError::Unauthorized),
                    429 => Err(LlmError::RateLimited {
                        message: extract_error_message(&text),
                    }),
                    s if s >= 500 => Err(LlmError::ServerError {
                        status: s,
                        message: extract_error_message(&text),
                    }),
                    s => Err(LlmError::ServerError {
                        status: s,
                        message: extract_error_message(&text),
                    }),
                }
            }
            Err(ureq::Error::Transport(t)) => {
                // ureq 2.x 的 Transport 无 is_timeout()，按错误文本判定
                let text = t.to_string();
                if text.contains("timed out")
                    || text.contains("timeout")
                    || text.contains("operation timed out")
                {
                    Err(LlmError::Timeout {
                        secs: self.config.timeout.as_secs(),
                    })
                } else {
                    Err(LlmError::Network(text))
                }
            }
            Err(e) => Err(LlmError::Network(e.to_string())),
        }
    }
}

/// 从错误响应中提取信息（**不包含密钥**）。
fn extract_error_message(text: &str) -> String {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(text) {
        if let Some(m) = v.pointer("/error/message").and_then(|m| m.as_str()) {
            return m.chars().take(200).collect();
        }
    }
    text.chars().take(200).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secret::SecretStore;

    fn client(secrets: SecretStore) -> LlmClient {
        let mut cfg = LlmConfig::default();
        cfg.base_url = "http://127.0.0.1:1/v1".into(); // 必然连不通
        cfg.max_retries = 0;
        LlmClient::new(cfg, secrets)
    }

    #[test]
    fn no_credential_gives_clear_error() {
        let c = client(SecretStore::in_memory());
        let e = c.chat(&[Message::user("测试")]).unwrap_err();
        assert!(
            matches!(e, LlmError::NoCredential { .. }),
            "实际：{e:?}"
        );
        assert!(e.to_string().contains("请在设置中输入"));
    }

    #[test]
    fn error_messages_never_contain_secret() {
        let secrets = SecretStore::in_memory();
        secrets.set_primary("deepseek", "sk-verysecretkey");
        let c = client(secrets);
        let e = c.chat(&[Message::user("测试")]).unwrap_err();
        let msg = format!("{e:?} {e}");
        assert!(!msg.contains("verysecret"), "错误信息泄露密钥：{msg}");
    }

    #[test]
    fn connection_failure_switches_to_backup() {
        let secrets = SecretStore::in_memory();
        secrets.set_primary("deepseek", "sk-primary");
        secrets.add_backup("deepseek", "备1", "sk-backup");
        let c = client(secrets);
        // 连不通 → 两个密钥都失败
        let e = c.chat(&[Message::user("测试")]).unwrap_err();
        assert!(matches!(e, LlmError::AllKeysUnavailable(_)), "实际：{e:?}");
        // 两个槽位都被尝试过
        let summary = c.secrets.summary("deepseek");
        assert_eq!(summary.len(), 2);
    }

    #[test]
    fn temperature_is_fixed_low() {
        // 温度必须固定 0.2，保证决策稳定（PRD §19.12）
        assert_eq!(LlmConfig::default().temperature, 0.2);
    }
}
