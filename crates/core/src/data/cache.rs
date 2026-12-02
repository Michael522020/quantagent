//! 缓存分片与断点续采。
//!
//! 纪律（`PRD.md` FR-1.3）：
//!   FR-1.3.1 已存在分片不重复拉取
//!   FR-1.3.2 失败保留已完成分片并记录断点
//!   FR-1.3.3 启动时检测缓存缺失或损坏分片并自动重拉

use anyhow::Result;
use chrono::NaiveDate;
use rusqlite::params;

use crate::store::Store;

/// 日线数据分片。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DailyBar {
    pub trade_date: NaiveDate,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
    pub amount: Option<f64>,
}

/// 缓存分片索引：一段连续区间的覆盖情况。
#[derive(Debug, Clone)]
pub struct ShardCoverage {
    pub symbol: String,
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub bar_count: usize,
}

/// 数据缓存。
pub struct Cache {
    store: Store,
}

impl Cache {
    pub fn new(store: Store) -> Self {
        Cache { store }
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    /// 查询某标的的日线覆盖区间。
    pub fn coverage(&self, symbol: &str) -> Result<Option<ShardCoverage>> {
        let conn = self.store.conn();
        let mut stmt = conn.prepare(
            "SELECT MIN(trade_date), MAX(trade_date), COUNT(*) FROM bars_daily WHERE symbol = ?1 AND adjust = 1",
        )?;
        let row = stmt.query_row(params![symbol], |r| {
            let min: Option<String> = r.get(0)?;
            let max: Option<String> = r.get(1)?;
            let cnt: i64 = r.get(2)?;
            Ok((min, max, cnt))
        })?;

        match (row.0, row.1) {
            (Some(min), Some(max)) => Ok(Some(ShardCoverage {
                symbol: symbol.to_string(),
                start: NaiveDate::parse_from_str(&min, "%Y-%m-%d")
                    .unwrap_or_else(|_| NaiveDate::from_ymd_opt(1970, 1, 1).unwrap()),
                end: NaiveDate::parse_from_str(&max, "%Y-%m-%d")
                    .unwrap_or_else(|_| NaiveDate::from_ymd_opt(1970, 1, 1).unwrap()),
                bar_count: row.2 as usize,
            })),
            _ => Ok(None),
        }
    }

    /// 覆盖区间是否已包含请求的区间。
    ///
    /// 这是「已存在分片不重复拉取」的核心判据。
    pub fn covers(&self, symbol: &str, start: NaiveDate, end: NaiveDate) -> Result<bool> {
        match self.coverage(symbol)? {
            Some(c) => Ok(c.start <= start && c.end >= end),
            None => Ok(false),
        }
    }

    /// 缺失的区间列表（用于断点续采）。
    pub fn missing_ranges(
        &self,
        symbol: &str,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<(NaiveDate, NaiveDate)>> {
        if start > end {
            return Ok(Vec::new());
        }
        match self.coverage(symbol)? {
            Some(c) => {
                let mut gaps = Vec::new();
                if start < c.start {
                    gaps.push((start, c.start.min(end)));
                }
                if end > c.end {
                    gaps.push((c.end.max(start), end));
                }
                gaps.retain(|(s, e)| s <= e);
                Ok(gaps)
            }
            None => Ok(vec![(start, end)]),
        }
    }

    /// 写入日线（幂等：主键冲突时覆盖）。
    ///
    /// **输入会按日期升序排序**——上游返回的日线通常是倒序（最新在前），
    /// 若不排序，数据库里的顺序会错乱。
    pub fn upsert_daily(&mut self, symbol: &str, bars: &[DailyBar]) -> Result<usize> {
        if bars.is_empty() {
            return Ok(0);
        }
        let mut sorted: Vec<&DailyBar> = bars.iter().collect();
        sorted.sort_by_key(|b| b.trade_date);

        let conn = self.store.conn_mut();
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO bars_daily
                 (symbol, trade_date, open, high, low, close, volume, amount, adjust)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1)
                 ON CONFLICT(symbol, trade_date, adjust) DO UPDATE SET
                   open = excluded.open, high = excluded.high, low = excluded.low,
                   close = excluded.close, volume = excluded.volume, amount = excluded.amount",
            )?;
            for b in sorted {
                stmt.execute(params![
                    symbol,
                    b.trade_date.format("%Y-%m-%d").to_string(),
                    b.open,
                    b.high,
                    b.low,
                    b.close,
                    b.volume,
                    b.amount,
                ])?;
            }
        }
        tx.commit()?;
        Ok(bars.len())
    }

    /// 读取日线（按日期升序）。
    pub fn read_daily(
        &self,
        symbol: &str,
        start: Option<NaiveDate>,
        end: Option<NaiveDate>,
    ) -> Result<Vec<DailyBar>> {
        let conn = self.store.conn();
        let mut stmt = conn.prepare(
            "SELECT trade_date, open, high, low, close, volume, amount
             FROM bars_daily
             WHERE symbol = ?1 AND adjust = 1
               AND (?2 IS NULL OR trade_date >= ?2)
               AND (?3 IS NULL OR trade_date <= ?3)
             ORDER BY trade_date ASC",
        )?;
        let s = start.map(|d| d.format("%Y-%m-%d").to_string());
        let e = end.map(|d| d.format("%Y-%m-%d").to_string());
        let rows = stmt.query_map(params![symbol, s, e], |r| {
            let date: String = r.get(0)?;
            Ok(DailyBar {
                trade_date: NaiveDate::parse_from_str(&date, "%Y-%m-%d")
                    .unwrap_or_else(|_| NaiveDate::from_ymd_opt(1970, 1, 1).unwrap()),
                open: r.get(1)?,
                high: r.get(2)?,
                low: r.get(3)?,
                close: r.get(4)?,
                volume: r.get(5)?,
                amount: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// 统计缓存的总条数与覆盖标的数。
    pub fn stats(&self) -> Result<(usize, usize)> {
        let conn = self.store.conn();
        let bars: i64 = conn.query_row("SELECT COUNT(*) FROM bars_daily", [], |r| r.get(0))?;
        let syms: i64 = conn.query_row(
            "SELECT COUNT(DISTINCT symbol) FROM bars_daily",
            [],
            |r| r.get(0),
        )?;
        Ok((bars as usize, syms as usize))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(d: &str, c: f64) -> DailyBar {
        DailyBar {
            trade_date: NaiveDate::parse_from_str(d, "%Y-%m-%d").unwrap(),
            open: c,
            high: c * 1.01,
            low: c * 0.99,
            close: c,
            volume: 1000.0,
            amount: Some(c * 1000.0),
        }
    }

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn upsert_and_read_roundtrip() {
        let store = Store::open_in_memory().unwrap();
        let mut cache = Cache::new(store);
        let bars = vec![bar("2026-01-05", 10.0), bar("2026-01-06", 10.5)];
        assert_eq!(cache.upsert_daily("sh600519", &bars).unwrap(), 2);

        let read = cache.read_daily("sh600519", None, None).unwrap();
        assert_eq!(read.len(), 2);
        assert_eq!(read[0].close, 10.0);
        assert_eq!(read[1].close, 10.5);
    }

    #[test]
    fn upsert_is_idempotent() {
        let store = Store::open_in_memory().unwrap();
        let mut cache = Cache::new(store);
        let bars = vec![bar("2026-01-05", 10.0)];
        cache.upsert_daily("sh600519", &bars).unwrap();
        cache.upsert_daily("sh600519", &bars).unwrap();
        // 重复写入不应产生重复行
        assert_eq!(cache.read_daily("sh600519", None, None).unwrap().len(), 1);
    }

    #[test]
    fn coverage_detection_works() {
        let store = Store::open_in_memory().unwrap();
        let mut cache = Cache::new(store);
        cache
            .upsert_daily(
                "sh600519",
                &[bar("2026-01-05", 10.0), bar("2026-01-09", 11.0)],
            )
            .unwrap();

        // 完全覆盖
        assert!(cache
            .covers("sh600519", d("2026-01-05"), d("2026-01-09"))
            .unwrap());
        // 区间过大 → 未覆盖
        assert!(!cache
            .covers("sh600519", d("2026-01-01"), d("2026-01-09"))
            .unwrap());
        // 无数据 → 未覆盖
        assert!(!cache.covers("sz000001", d("2026-01-01"), d("2026-01-09")).unwrap());
    }

    #[test]
    fn missing_ranges_splits_gaps() {
        let store = Store::open_in_memory().unwrap();
        let mut cache = Cache::new(store);
        cache
            .upsert_daily(
                "sh600519",
                &[bar("2026-01-05", 10.0), bar("2026-01-09", 11.0)],
            )
            .unwrap();

        let gaps = cache
            .missing_ranges("sh600519", d("2026-01-01"), d("2026-01-12"))
            .unwrap();
        assert_eq!(gaps.len(), 2, "应有前后两段缺口，实际 {gaps:?}");
        assert_eq!(gaps[0], (d("2026-01-01"), d("2026-01-05")));
        assert_eq!(gaps[1], (d("2026-01-09"), d("2026-01-12")));
    }

    #[test]
    fn missing_ranges_for_empty_cache() {
        let store = Store::open_in_memory().unwrap();
        let mut cache = Cache::new(store);
        let gaps = cache
            .missing_ranges("sz000001", d("2026-01-01"), d("2026-01-12"))
            .unwrap();
        assert_eq!(gaps, vec![(d("2026-01-01"), d("2026-01-12"))]);
    }
}
