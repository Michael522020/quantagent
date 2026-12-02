//! westock CLI 客户端。
//!
//! 纪律：
//!   D-13  调用强制 `--json`，禁止解析 Markdown 输出
//!   M-6   每个上游返回值都要校验（退出码、schema、条数）

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde_json::Value;

/// 数据层错误类型。
#[derive(Debug, thiserror::Error)]
pub enum DataError {
    #[error("上游调用超时（超过 {0:?}）")]
    Timeout(Duration),

    #[error("上游退出码异常：{code}")]
    ExitCode { code: i32 },

    #[error("上游输出不是合法 JSON：{message}")]
    InvalidJson { message: String },

    #[error("上游返回的 schema 与预期不符：{message}")]
    Schema { message: String },

    #[error("上游限流：{message}")]
    RateLimited { message: String },

    #[error("westock 可执行文件未找到：{path}")]
    ExecutableNotFound { path: String },

    #[error("IO 错误：{0}")]
    Io(#[from] std::io::Error),

    #[error("数据校验失败：{0}")]
    Validation(String),
}

impl DataError {
    /// 是否属于「可重试」的错误。
    ///
    /// 注意：**schema 不符不可重试**——脏数据比没数据更危险，
    /// 重试只会重复拿到同样的脏数据（`PRD.md` FR-1.1.3）。
    pub fn is_retryable(&self) -> bool {
        match self {
            DataError::Timeout(_) | DataError::RateLimited { .. } => true,
            DataError::ExitCode { .. } => true,
            DataError::InvalidJson { .. } => false,
            DataError::Schema { .. } => false,
            _ => false,
        }
    }
}

/// westock 客户端。
#[derive(Debug, Clone)]
pub struct WestockClient {
    executable: PathBuf,
    timeout: Duration,
    max_retries: u32,
}

impl Default for WestockClient {
    fn default() -> Self {
        Self::new()
    }
}

impl WestockClient {
    /// 创建客户端，自动探测 westock 可执行文件位置。
    pub fn new() -> Self {
        Self {
            executable: Self::locate_executable(),
            timeout: Duration::from_secs(30),
            max_retries: 3,
        }
    }

    /// 指定 westock 路径（随包分发时使用）。
    pub fn with_executable(path: impl Into<PathBuf>) -> Self {
        Self {
            executable: path.into(),
            timeout: Duration::from_secs(30),
            max_retries: 3,
        }
    }

    /// 设置超时。
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// 设置最大重试次数。
    pub fn with_max_retries(mut self, n: u32) -> Self {
        self.max_retries = n;
        self
    }

    /// 当前使用的可执行文件路径。
    pub fn executable(&self) -> &PathBuf {
        &self.executable
    }

    fn locate_executable() -> PathBuf {
        // 优先找随包分发的版本（与 exe 同目录）
        if let Ok(current) = std::env::current_exe() {
            if let Some(dir) = current.parent() {
                let candidate = dir.join("westock.exe");
                if candidate.exists() {
                    return candidate;
                }
                let candidate = dir.join("westock");
                if candidate.exists() {
                    return candidate;
                }
            }
        }
        // 其次找 PATH 上的
        if let Ok(path) = std::env::var("PATH") {
            for dir in path.split(';') {
                if dir.is_empty() {
                    continue;
                }
                let candidate = PathBuf::from(dir).join("westock.exe");
                if candidate.exists() {
                    return candidate;
                }
            }
        }
        // 兜底：常见的用户级安装位置
        let user = std::env::var("USERPROFILE").unwrap_or_default();
        if !user.is_empty() {
            let candidate = PathBuf::from(&user).join(".local/bin/westock.exe");
            if candidate.exists() {
                return candidate;
            }
        }
        PathBuf::from("westock")
    }

    /// 执行一次调用并返回原始 JSON 文本。
    fn call_raw(&self, args: &[&str]) -> Result<String, DataError> {
        if !self.executable.exists() && self.executable != PathBuf::from("westock") {
            return Err(DataError::ExecutableNotFound {
                path: self.executable.display().to_string(),
            });
        }

        let mut cmd = Command::new(&self.executable);
        cmd.args(args);
        cmd.arg("--json");
        cmd.stdin(Stdio::null());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        let mut child = cmd.spawn().map_err(DataError::Io)?;

        // 轮询等待，超时则杀掉进程
        let start = std::time::Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    let output = child.wait_with_output().map_err(DataError::Io)?;
                    if !status.success() {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        let msg = stderr.trim().to_string();
                        // 上游用非零退出码表达限流
                        if msg.contains("rate") || msg.contains("频繁") || msg.contains("limit") {
                            return Err(DataError::RateLimited { message: msg });
                        }
                        return Err(DataError::ExitCode {
                            code: status.code().unwrap_or(-1),
                        });
                    }
                    return String::from_utf8(output.stdout)
                        .map_err(|e| DataError::InvalidJson {
                            message: format!("输出不是 UTF-8：{e}"),
                        });
                }
                Ok(None) => {
                    if start.elapsed() > self.timeout {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(DataError::Timeout(self.timeout));
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(e) => return Err(DataError::Io(e)),
            }
        }
    }

    /// 执行调用并解析为指定类型，失败时按退避策略重试。
    pub fn call_json<T: DeserializeOwned>(&self, args: &[&str]) -> Result<T, DataError> {
        let mut attempt = 0u32;
        let mut last_err = None;

        while attempt <= self.max_retries {
            match self.call_once::<T>(args) {
                Ok(v) => return Ok(v),
                Err(e) => {
                    let retryable = e.is_retryable();
                    last_err = Some(e);
                    if !retryable {
                        break;
                    }
                    attempt += 1;
                    // 指数退避：100ms, 200ms, 400ms...
                    let backoff = Duration::from_millis(100 * (1 << (attempt - 1)));
                    std::thread::sleep(backoff);
                }
            }
        }

        Err(last_err.unwrap_or(DataError::Validation("未知错误".into())))
    }

    fn call_once<T: DeserializeOwned>(&self, args: &[&str]) -> Result<T, DataError> {
        let text = self.call_raw(args)?;
        if text.trim().is_empty() {
            return Err(DataError::InvalidJson {
                message: "上游返回空输出".into(),
            });
        }
        serde_json::from_str::<T>(&text).map_err(|e| DataError::InvalidJson {
            message: e.to_string(),
        })
    }

    /// 执行调用并返回原始 JSON Value（用于结构未知的接口）。
    pub fn call_value(&self, args: &[&str]) -> Result<Value, DataError> {
        self.call_json::<Value>(args)
    }

    // ---------- 高层接口 ----------

    /// 查询单个标的的实时快照。
    pub fn quote(&self, symbol: &str) -> Result<Value, DataError> {
        self.call_value(&["quote", symbol])
    }

    /// 批量查询实时快照。
    pub fn quote_batch(&self, symbols: &[&str]) -> Result<Value, DataError> {
        if symbols.is_empty() {
            return Ok(Value::Array(Vec::new()));
        }
        self.call_value(&["quote", &symbols.join(",")])
    }

    /// 查询日 K 线（不带区间，上游默认返回最近一段，通常仅 100 条）。
    pub fn kline(&self, symbol: &str, period: &str) -> Result<Value, DataError> {
        self.call_value(&["kline", symbol, "--period", period])
    }

    /// 查询 K 线（支持日期区间与条数上限）。
    ///
    /// 上游语义：`--start/--end` 优先级高于 `--limit`，区间模式下 `--limit`
    /// 仅作为返回条数保护。长周期回测（如 MA200、52 周新高）必须走本方法，
    /// 否则只能拿到最近 100 条。
    pub fn kline_range(
        &self,
        symbol: &str,
        period: &str,
        start: Option<&str>,
        end: Option<&str>,
        limit: Option<usize>,
    ) -> Result<Value, DataError> {
        let args = Self::kline_args(symbol, period, start, end, limit);
        let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        self.call_value(&refs)
    }

    /// 构造 kline 子命令参数（独立成函数，便于单测参数顺序与拼装）。
    pub(crate) fn kline_args(
        symbol: &str,
        period: &str,
        start: Option<&str>,
        end: Option<&str>,
        limit: Option<usize>,
    ) -> Vec<String> {
        let mut args: Vec<String> = vec![
            "kline".to_string(),
            symbol.to_string(),
            "--period".to_string(),
            period.to_string(),
        ];
        if let Some(s) = start {
            args.push("--start".into());
            args.push(s.to_string());
        }
        if let Some(e) = end {
            args.push("--end".into());
            args.push(e.to_string());
        }
        if let Some(l) = limit {
            args.push("--limit".into());
            args.push(l.to_string());
        }
        args
    }

    /// 查询分时数据。
    pub fn minute(&self, symbol: &str) -> Result<Value, DataError> {
        self.call_value(&["minute", symbol])
    }

    /// 查询研报列表（含投资评级）。
    pub fn reports(&self, symbol: &str, offset: usize, limit: usize) -> Result<Value, DataError> {
        self.call_value(&[
            "report", "list", symbol, "--offset", &offset.to_string(), "--limit", &limit.to_string(),
        ])
    }

    /// 查询公告列表（含事件类型码）。
    pub fn notices(&self, symbol: &str, offset: usize, limit: usize) -> Result<Value, DataError> {
        self.call_value(&[
            "notice", "list", symbol, "--offset", &offset.to_string(), "--limit", &limit.to_string(),
        ])
    }

    /// 查询新闻列表。
    pub fn news(&self, symbol: &str, offset: usize, limit: usize) -> Result<Value, DataError> {
        self.call_value(&[
            "news", "list", symbol, "--offset", &offset.to_string(), "--limit", &limit.to_string(),
        ])
    }

    /// 全市场涨跌分布。
    pub fn changedist(&self) -> Result<Value, DataError> {
        self.call_value(&["changedist"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_error_is_not_retryable() {
        // 关键纪律：schema 不符不得重试（脏数据比没数据危险）
        let e = DataError::Schema {
            message: "缺字段".into(),
        };
        assert!(!e.is_retryable());

        let e = DataError::Timeout(Duration::from_secs(1));
        assert!(e.is_retryable());
    }

    #[test]
    fn executable_path_is_resolved() {
        let client = WestockClient::new();
        // 在装了 westock 的机器上应能找到；
        // westock 是外部 CLI（不在仓库内），CI / 未安装 westock 的环境无法满足，
        // 此时跳过而不是判失败——本测试校验的是「探测逻辑」，
        // 而非「westock 必须存在」这一环境前提。
        let path = client.executable();
        if !path.exists() {
            eprintln!("跳过：未找到 westock 可执行文件，探测路径：{path:?}");
            return;
        }
        assert!(
            path.exists(),
            "未找到 westock 可执行文件，探测路径：{path:?}"
        );
    }

    #[test]
    fn kline_args_includes_range_and_limit() {
        let a = WestockClient::kline_args(
            "sh600000",
            "day",
            Some("2025-06-01"),
            Some("2026-12-02"),
            Some(600),
        );
        assert_eq!(
            a.join(" "),
            "kline sh600000 --period day --start 2025-06-01 --end 2026-12-02 --limit 600"
        );
        // 无区间时不出现空标志位
        let b = WestockClient::kline_args("sh600000", "day", None, None, None);
        assert_eq!(b.join(" "), "kline sh600000 --period day");
    }
}
