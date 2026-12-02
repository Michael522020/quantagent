//! 快照机制与点时三元组。
//!
//! 纪律（`PRD.md` FR-1.4）：
//!   FR-1.4.1 每条采集记录保存三元组：采集时间 / 事件时间 / 可见时间
//!   FR-1.4.2 回测读取时只允许可见时间 ≤ 决策时间的记录
//!   FR-1.4.3 财务数据按首次披露日入库
//!
//! 快照是「防止前视偏差」的唯一保障：一次决策绑定一份冻结的数据上下文，
//! 事后回放时能精确还原当时看到的信息。

use anyhow::Result;
use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::store::Store;

/// 点时三元组。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PointInTime {
    /// 事件时间：数据描述的事件本身发生的时间
    pub event_at: String,
    /// 采集时间：本系统实际抓取到该数据的时间
    pub fetched_at: String,
    /// 可见时间：该数据对使用者可见的最早时间（回测中用它做过滤）
    pub visible_at: String,
}

impl PointInTime {
    /// 构造：可见时间默认等于事件时间。
    ///
    /// 只有「披露滞后」的数据（如财报）才需要显式指定更晚的可见时间。
    pub fn new(event_at: impl Into<String>, fetched_at: impl Into<String>) -> Self {
        let event_at = event_at.into();
        PointInTime {
            visible_at: event_at.clone(),
            event_at,
            fetched_at: fetched_at.into(),
        }
    }

    /// 指定可见时间（用于披露滞后数据）。
    pub fn with_visible_at(
        event_at: impl Into<String>,
        fetched_at: impl Into<String>,
        visible_at: impl Into<String>,
    ) -> Self {
        PointInTime {
            event_at: event_at.into(),
            fetched_at: fetched_at.into(),
            visible_at: visible_at.into(),
        }
    }

    /// 该记录在给定决策时刻是否可见。
    pub fn is_visible_at(&self, decision_time: &str) -> bool {
        // 字符串比较在 ISO 8601 格式下等价于时间比较
        self.visible_at.as_str() <= decision_time
    }
}

/// 快照上下文：冻结一次决策所需的全部输入。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub snapshot_id: String,
    pub created_at: String,
    /// 决策时刻
    pub decision_time: String,
    /// 标的池
    pub universe: Vec<String>,
    /// 每个标的的行情截止日
    pub bar_dates: BTreeMap<String, String>,
    /// 因子值（按标的 × 因子）
    pub factors: BTreeMap<String, BTreeMap<String, Option<f64>>>,
    /// 相关舆情记录数
    pub sentiment_counts: BTreeMap<String, usize>,
    /// 市场概览
    pub market_overview: Option<serde_json::Value>,
}

impl Snapshot {
    /// 生成快照 ID。
    ///
    /// 同一上下文两次生成必须得到**不同**的 ID（快照是不可变的历史记录），
    /// 但内容一致。
    pub fn new(
        decision_time: &str,
        universe: Vec<String>,
        bar_dates: BTreeMap<String, String>,
        factors: BTreeMap<String, BTreeMap<String, Option<f64>>>,
        sentiment_counts: BTreeMap<String, usize>,
        market_overview: Option<serde_json::Value>,
    ) -> Self {
        // 内容哈希用于可追溯，不作为 ID
        let content = serde_json::to_string(&(
            &universe, &bar_dates, &factors, &sentiment_counts,
        ))
        .unwrap_or_default();
        let hash = simple_hash(&content);

        let now = Utc::now();
        let snapshot_id = format!(
            "snap_{}_{}_{:x}",
            now.format("%Y%m%d%H%M%S"),
            now.timestamp_subsec_nanos(),
            hash
        );

        Snapshot {
            snapshot_id,
            created_at: now.to_rfc3339(),
            decision_time: decision_time.to_string(),
            universe,
            bar_dates,
            factors,
            sentiment_counts,
            market_overview,
        }
    }

    /// 取某标的某因子的值。
    pub fn factor(&self, symbol: &str, factor_id: &str) -> Option<f64> {
        self.factors
            .get(symbol)
            .and_then(|m| m.get(factor_id))
            .copied()
            .flatten()
    }

    /// 落库。
    pub fn save(&self, store: &Store) -> Result<()> {
        let conn = store.conn();
        let payload = serde_json::to_string(self)?;
        conn.execute(
            "INSERT INTO audit_log (audit_id, event_type, occurred_at, payload)
             VALUES (?1, 'SNAPSHOT', ?2, ?3)",
            params![
                self.snapshot_id,
                self.created_at,
                payload
            ],
        )?;
        Ok(())
    }

    /// 按 ID 读取快照。
    pub fn load(store: &Store, snapshot_id: &str) -> Result<Option<Snapshot>> {
        let conn = store.conn();
        let mut stmt = conn.prepare(
            "SELECT payload FROM audit_log WHERE audit_id = ?1 AND event_type = 'SNAPSHOT'",
        )?;
        let mut rows = stmt.query(params![snapshot_id])?;
        match rows.next()? {
            Some(row) => {
                let payload: String = row.get(0)?;
                Ok(Some(serde_json::from_str(&payload)?))
            }
            None => Ok(None),
        }
    }
}

/// 简单内容哈希（FNV-1a 变体）。
///
/// 不用于安全性，只用于快照 ID 的可追溯区分。
fn simple_hash(s: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// 点时过滤：只返回可见时间 ≤ 决策时间的记录。
pub fn filter_by_visibility<'a, T>(
    records: &'a [T],
    decision_time: &str,
    get_visible: impl Fn(&T) -> &str,
) -> Vec<&'a T> {
    records
        .iter()
        .filter(|r| get_visible(r) <= decision_time)
        .collect()
}

/// 从数据库读取可见时间 ≤ 决策时刻的日线。
pub fn read_visible_bars(
    store: &Store,
    symbol: &str,
    decision_date: NaiveDate,
) -> Result<Vec<crate::data::cache::DailyBar>> {
    let conn = store.conn();
    let mut stmt = conn.prepare(
        "SELECT trade_date, open, high, low, close, volume, amount
         FROM bars_daily
         WHERE symbol = ?1 AND adjust = 1 AND trade_date <= ?2
         ORDER BY trade_date ASC",
    )?;
    let rows = stmt.query_map(
        params![symbol, decision_date.format("%Y-%m-%d").to_string()],
        |r| {
            let date: String = r.get(0)?;
            Ok(crate::data::cache::DailyBar {
                trade_date: NaiveDate::parse_from_str(&date, "%Y-%m-%d")
                    .unwrap_or_else(|_| NaiveDate::from_ymd_opt(1970, 1, 1).unwrap()),
                open: r.get(1)?,
                high: r.get(2)?,
                low: r.get(3)?,
                close: r.get(4)?,
                volume: r.get(5)?,
                amount: r.get(6)?,
            })
        },
    )?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// 当前 UTC 时间的 ISO 字符串。
pub fn now_iso() -> String {
    DateTime::<Utc>::from(std::time::SystemTime::now())
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visibility_filter_excludes_future() {
        let records = vec![
            PointInTime::new("2026-01-01T00:00:00Z", "2026-01-01T01:00:00Z"),
            PointInTime::new("2026-06-01T00:00:00Z", "2026-06-01T01:00:00Z"),
        ];
        let visible = filter_by_visibility(&records, "2026-03-01T00:00:00Z", |r| {
            r.visible_at.as_str()
        });
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].event_at, "2026-01-01T00:00:00Z");
    }

    #[test]
    fn visible_at_defaults_to_event_at() {
        let p = PointInTime::new("2026-01-01", "2026-01-02");
        assert_eq!(p.visible_at, "2026-01-01");
    }

    #[test]
    fn disclosed_later_is_not_visible_early() {
        // 财报：报告期 2025-12-31，但 2026-03-20 才披露
        let p = PointInTime::with_visible_at(
            "2025-12-31",
            "2026-03-20T10:00:00Z",
            "2026-03-20T00:00:00Z",
        );
        assert!(!p.is_visible_at("2026-03-01T00:00:00Z"));
        assert!(p.is_visible_at("2026-03-21T00:00:00Z"));
    }

    #[test]
    fn snapshot_ids_differ_but_content_same() {
        let mut m1 = BTreeMap::new();
        m1.insert("sh600519".to_string(), "2026-01-05".to_string());
        let mut f1 = BTreeMap::new();
        let mut inner = BTreeMap::new();
        inner.insert("ma_5".to_string(), Some(1.0));
        f1.insert("sh600519".to_string(), inner);

        let s1 = Snapshot::new(
            "2026-01-05T15:00:00Z",
            vec!["sh600519".into()],
            m1.clone(),
            f1.clone(),
            BTreeMap::new(),
            None,
        );
        let s2 = Snapshot::new(
            "2026-01-05T15:00:00Z",
            vec!["sh600519".into()],
            m1,
            f1,
            BTreeMap::new(),
            None,
        );

        assert_ne!(s1.snapshot_id, s2.snapshot_id, "两次快照 ID 必须不同");
        assert_eq!(s1.universe, s2.universe);
        assert_eq!(s1.factor("sh600519", "ma_5"), Some(1.0));
    }

    #[test]
    fn snapshot_roundtrip() {
        let store = Store::open_in_memory().unwrap();
        let mut m = BTreeMap::new();
        m.insert("sh600519".to_string(), "2026-01-05".to_string());
        let s = Snapshot::new(
            "2026-01-05T15:00:00Z",
            vec!["sh600519".into()],
            m,
            BTreeMap::new(),
            BTreeMap::new(),
            None,
        );
        s.save(&store).unwrap();

        let loaded = Snapshot::load(&store, &s.snapshot_id).unwrap().expect("快照未找到");
        assert_eq!(loaded.snapshot_id, s.snapshot_id);
        assert_eq!(loaded.universe, s.universe);
    }
}
