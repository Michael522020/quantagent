//! 审计模块。
//!
//! 纪律：
//!   - 决策四要素（快照 / 提示词版本 / 完整推理 / 风控链）缺一不可，缺则拒绝落库
//!   - 逐笔回放**只读不可编辑**——还原当时市场片段与决策链
//!   - 审计包导出支持断点续导（大文件不能因中断重头来）

pub mod eval;
pub mod exporter;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 市场快照（决策时刻的时点数据）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketSnapshot {
    pub symbol: String,
    pub as_of: DateTime<Utc>,
    /// 点时因子值（只含当时可见的数据）
    pub factors: BTreeMap<String, Option<f64>>,
    /// 点时行情
    pub last_price: f64,
    pub volume: f64,
}

/// 单个 Agent 的推理记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentReasoning {
    pub role: String,
    pub prompt_version: String,
    pub raw_output: String,
    pub cited_metrics: Vec<String>,
    pub confidence: f64,
}

/// 风控链记录（每一步判定）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GateRecord {
    pub rule: String,
    pub verdict: String,
    pub detail: String,
}

/// 决策四要素 —— 审计的核心单元。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionAudit {
    pub decision_id: String,
    pub created_at: DateTime<Utc>,
    /// 要素 1：市场快照
    pub snapshot: MarketSnapshot,
    /// 要素 2：提示词版本（每个 Agent 一个）
    pub prompt_versions: BTreeMap<String, String>,
    /// 要素 3：完整推理（原文，不截断）
    pub reasonings: Vec<AgentReasoning>,
    /// 要素 4：风控判定链
    pub risk_chain: Vec<GateRecord>,
    /// 聚合结论
    pub final_side: String,
    pub final_confidence: f64,
    /// 关联订单（可能为空——观望决策无订单）
    pub order_ids: Vec<String>,
}

impl DecisionAudit {
    /// 完整性校验：四要素缺一不可（FR-6.1）。
    ///
    /// fail-closed：任何要素缺失都返回错误，不得静默允许落库。
    pub fn validate(&self) -> Result<(), String> {
        let mut missing: Vec<String> = Vec::new();
        if self.snapshot.factors.is_empty() {
            missing.push("市场快照".into());
        }
        if self.prompt_versions.is_empty() {
            missing.push("提示词版本".into());
        }
        if self.reasonings.is_empty() {
            missing.push("完整推理".into());
        }
        if self.risk_chain.is_empty() {
            missing.push("风控链".into());
        }
        // 每条推理必须非空且引用具体指标
        for (i, r) in self.reasonings.iter().enumerate() {
            if r.raw_output.trim().is_empty() {
                missing.push(format!("推理[{i}]原文"));
            }
            if r.cited_metrics.is_empty() {
                missing.push(format!("推理[{i}]引用指标"));
            }
        }
        if missing.is_empty() {
            Ok(())
        } else {
            Err(format!("决策链不完整，缺失：{}", missing.join("、")))
        }
    }
}

/// 回放视图（只读）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayView {
    pub decision_id: String,
    pub as_of: DateTime<Utc>,
    /// 当时可见的市场片段（因子 + 行情）
    pub market_fragment: MarketSnapshot,
    /// 当时的推理链
    pub reasoning_chain: Vec<AgentReasoning>,
    /// 当时的风控判定
    pub risk_chain: Vec<GateRecord>,
    /// 结论
    pub conclusion: String,
}

/// 审计仓库（内存实现 + 可持久化扩展点）。
#[derive(Debug, Default)]
pub struct AuditStore {
    decisions: BTreeMap<String, DecisionAudit>,
}

impl AuditStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// 落库（先校验完整性，fail-closed）。
    pub fn record(&mut self, decision: DecisionAudit) -> Result<(), String> {
        decision.validate()?;
        self.decisions.insert(decision.decision_id.clone(), decision);
        Ok(())
    }

    /// 只读回放：还原决策当时的完整上下文。
    pub fn replay(&self, decision_id: &str) -> Result<ReplayView, String> {
        let d = self
            .decisions
            .get(decision_id)
            .ok_or_else(|| format!("决策不存在：{decision_id}"))?;
        // 再次校验——已损坏的记录不能回放
        d.validate()?;
        Ok(ReplayView {
            decision_id: d.decision_id.clone(),
            as_of: d.created_at,
            market_fragment: d.snapshot.clone(),
            reasoning_chain: d.reasonings.clone(),
            risk_chain: d.risk_chain.clone(),
            conclusion: format!("{}（置信度 {:.2}）", d.final_side, d.final_confidence),
        })
    }

    pub fn count(&self) -> usize {
        self.decisions.len()
    }

    /// 列出所有决策（供决策监控视图；按时间倒序）。
    pub fn list_decisions(&self) -> Vec<serde_json::Value> {
        let mut items: Vec<&DecisionAudit> = self.decisions.values().collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        items
            .into_iter()
            .map(|d| {
                // 把三 Agent 推理映射为前端期望的结构
                let agents: Vec<serde_json::Value> = d
                    .reasonings
                    .iter()
                    .map(|r| {
                        serde_json::json!({
                            "role": r.role,
                            "view": if r.confidence > 0.5 { "看涨" } else { "观望" },
                            "confidence": r.confidence,
                        })
                    })
                    .collect();
                let reasoning = d
                    .reasonings
                    .first()
                    .map(|r| r.raw_output.clone())
                    .unwrap_or_default();
                serde_json::json!({
                    "id": d.decision_id,
                    "time": d.created_at.format("%H:%M:%S").to_string(),
                    "symbol": d.snapshot.symbol,
                    "side": d.final_side,
                    "confidence": d.final_confidence,
                    "agents": agents,
                    "reasoning": reasoning,
                })
            })
            .collect()
    }

    /// 检查所有记录的完整性。
    pub fn integrity_check(&self) -> Result<usize, String> {
        for (id, d) in &self.decisions {
            d.validate().map_err(|e| format!("{id}: {e}"))?;
        }
        Ok(self.decisions.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn sample() -> DecisionAudit {
        let mut factors = BTreeMap::new();
        factors.insert("ma_5".to_string(), Some(1421.3));
        factors.insert("rsi_14".to_string(), Some(58.2));
        DecisionAudit {
            decision_id: "D-001".into(),
            created_at: Utc.with_ymd_and_hms(2026, 12, 1, 6, 30, 0).unwrap(),
            snapshot: MarketSnapshot {
                symbol: "sh600519".into(),
                as_of: Utc.with_ymd_and_hms(2026, 12, 1, 6, 30, 0).unwrap(),
                factors,
                last_price: 1423.5,
                volume: 1_000_000.0,
            },
            prompt_versions: BTreeMap::from([
                ("多头".to_string(), "agent_bull@1".to_string()),
                ("空头".to_string(), "agent_bear@1".to_string()),
            ]),
            reasonings: vec![AgentReasoning {
                role: "多头".into(),
                prompt_version: "agent_bull@1".into(),
                raw_output: "ma_5 上穿 ma_20，rsi_14 为 58.2".into(),
                cited_metrics: vec!["ma_5".into(), "rsi_14".into()],
                confidence: 0.68,
            }],
            risk_chain: vec![GateRecord {
                rule: "单票仓位".into(),
                verdict: "通过".into(),
                detail: "12% < 20%".into(),
            }],
            final_side: "买入".into(),
            final_confidence: 0.62,
            order_ids: vec!["O-001".into()],
        }
    }

    #[test]
    fn complete_decision_passes() {
        assert!(sample().validate().is_ok());
    }

    #[test]
    fn missing_snapshot_is_rejected() {
        let mut d = sample();
        d.snapshot.factors.clear();
        let err = d.validate().unwrap_err();
        assert!(err.contains("市场快照"));
    }

    #[test]
    fn missing_prompt_version_is_rejected() {
        let mut d = sample();
        d.prompt_versions.clear();
        assert!(d.validate().unwrap_err().contains("提示词版本"));
    }

    #[test]
    fn reasoning_without_metrics_is_rejected() {
        let mut d = sample();
        d.reasonings[0].cited_metrics.clear();
        assert!(d.validate().unwrap_err().contains("引用指标"));
    }

    #[test]
    fn record_and_replay() {
        let mut store = AuditStore::new();
        store.record(sample()).unwrap();
        assert_eq!(store.count(), 1);
        let view = store.replay("D-001").unwrap();
        assert_eq!(view.market_fragment.last_price, 1423.5);
        assert_eq!(view.reasoning_chain.len(), 1);
        assert!(view.conclusion.contains("买入"));
        assert!(store.integrity_check().is_ok());
    }

    #[test]
    fn replay_unknown_is_error() {
        let store = AuditStore::new();
        assert!(store.replay("不存在").is_err());
    }
}
