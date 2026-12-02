//! 统一数据路径与运行结果持久化。
//!
//! 纪律：
//!   - CLI 与桌面端必须共享同一数据目录，否则一端落库另一端读不到。
//!   - 运行结果（净值曲线 / 风控判定）是「运行快照」，不是核心业务实体，
//!     用 JSON 文件持久化，不占用 SQLite 的 15 张核心表口径。
//!   - 读取失败一律返回空/Err，绝不伪造数据。

use anyhow::{Context, Result};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::path::PathBuf;

/// 统一数据目录。
///
/// 优先级：
///   1. `QUANTAGENT_HOME`（显式指定，测试/迁移用）
///   2. Windows：`%LOCALAPPDATA%\QuantAgent`（标准应用数据目录）
///   3. 其他：`~/.quantagent`
pub fn data_dir() -> PathBuf {
    if let Ok(base) = std::env::var("QUANTAGENT_HOME") {
        let p = PathBuf::from(base);
        let _ = std::fs::create_dir_all(&p);
        return p;
    }

    #[cfg(windows)]
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            std::env::var("USERPROFILE")
                .map(|h| PathBuf::from(h).join(".quantagent"))
                .unwrap_or_else(|_| PathBuf::from(".quantagent"))
        })
        .join("QuantAgent");

    #[cfg(not(windows))]
    let base = std::env::var("HOME")
        .map(|h| PathBuf::from(h).join(".quantagent"))
        .unwrap_or_else(|_| PathBuf::from(".quantagent"));

    let _ = std::fs::create_dir_all(&base);
    base
}

/// 数据库文件路径。
pub fn db_path() -> PathBuf {
    data_dir().join("quantagent.db")
}

/// 净值曲线快照路径。
pub fn equity_curve_path() -> PathBuf {
    data_dir().join("equity_curve.json")
}

/// 风控判定快照路径。
pub fn risk_decisions_path() -> PathBuf {
    data_dir().join("risk_decisions.json")
}

/// 原子写入 JSON：先写临时文件再改名，避免读到半截文件。
pub fn save_json<T: Serialize>(path: &PathBuf, value: &T) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("创建目录失败：{}", dir.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(value).context("序列化 JSON 失败")?;
    std::fs::write(&tmp, text).with_context(|| format!("写入临时文件失败：{}", tmp.display()))?;
    std::fs::rename(&tmp, path)
        .with_context(|| format!("提交结果文件失败：{}", path.display()))?;
    Ok(())
}

/// 读取 JSON；文件不存在或解析失败返回 Ok(None)（不伪造）。
pub fn load_json<T: DeserializeOwned>(path: &PathBuf) -> Result<Option<T>> {
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("读取结果文件失败：{}", path.display()))?;
    match serde_json::from_str(&text) {
        Ok(v) => Ok(Some(v)),
        Err(_) => Ok(None), // 损坏的快照视为无数据，不 panic
    }
}

// ============ 运行结果快照（供桌面端视图读取真实数据） ============

/// 净值曲线点（与前端 CurvePoint 字段一致）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EquityPoint {
    pub date: String,
    pub equity: f64,
    pub benchmark: f64,
}

/// 净值曲线快照。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EquityCurveSnapshot {
    pub strategy: String,
    pub points: Vec<EquityPoint>,
}

/// 风控判定记录（与前端 RiskRecord 字段一致）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RiskDecision {
    pub time: String,
    pub rule: String,
    pub action: String,
    pub detail: String,
}

/// 风控判定快照。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RiskDecisionSnapshot {
    pub records: Vec<RiskDecision>,
}

/// 保存净值曲线快照。
pub fn save_equity_curve(snapshot: &EquityCurveSnapshot) -> Result<()> {
    save_json(&equity_curve_path(), snapshot)
}

/// 读取净值曲线快照；无数据返回空快照。
pub fn load_equity_curve() -> EquityCurveSnapshot {
    load_json(&equity_curve_path())
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// 保存风控判定快照。
pub fn save_risk_decisions(snapshot: &RiskDecisionSnapshot) -> Result<()> {
    save_json(&risk_decisions_path(), snapshot)
}

/// 读取风控判定快照；无数据返回空快照。
pub fn load_risk_decisions() -> RiskDecisionSnapshot {
    load_json(&risk_decisions_path())
        .ok()
        .flatten()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Serialize, Deserialize, PartialEq)]
    struct Sample {
        a: i32,
        b: String,
    }

    #[test]
    fn save_load_json_roundtrip() {
        let dir = std::env::temp_dir().join("quantagent_paths_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sample.json");
        let v = Sample { a: 42, b: "净值".into() };
        save_json(&path, &v).unwrap();
        let loaded: Option<Sample> = load_json(&path).unwrap();
        assert_eq!(loaded, Some(v));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_file_returns_none() {
        let path = std::env::temp_dir().join("quantagent_definitely_missing.json");
        let _ = std::fs::remove_file(&path);
        let loaded: Option<Sample> = load_json(&path).unwrap();
        assert_eq!(loaded, None);
    }
}
