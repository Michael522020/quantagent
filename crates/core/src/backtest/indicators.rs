//! 策略侧指标库（增量包 M7，T-55.1）。
//!
//! 纪律说明：这批指标**只服务于策略层**（回测策略的 `on_bar` 决策），
//! 不进入因子注册表、不下沉 C++ 内核——因子注册表的 13 因子布局是已验证契约
//! （`FACTOR_LAYOUT` + C++ `qk_compute_factors`），扩布局影响面大。
//! 若未来需要把 ATR 等纳入因子层，走独立增量包做布局扩展。
//!
//! 所有函数对样本不足返回 `None`（不填 0），与因子层的「不伪造」纪律一致。

use crate::backtest::QuoteTableByDate;
use chrono::NaiveDate;
use std::collections::BTreeMap;

/// 单根历史 K 线（按日期升序存放）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HistoryBar {
    pub date: NaiveDate,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

/// 标的历史：symbol → 按日期升序的 K 线序列。
pub type SymbolHistory = BTreeMap<String, Vec<HistoryBar>>;

/// 从按日索引的行情表构建标的历史（供策略层使用）。
///
/// 仅收录 `dates` 中出现的交易日（按传入顺序，约定升序）。
pub fn build_history(quotes_by_date: &QuoteTableByDate, dates: &[NaiveDate]) -> SymbolHistory {
    let mut hist: SymbolHistory = BTreeMap::new();
    for &d in dates {
        if let Some(day) = quotes_by_date.get(&d) {
            for (sym, q) in day {
                hist.entry(sym.clone()).or_default().push(HistoryBar {
                    date: q.trade_date,
                    open: q.open,
                    high: q.high,
                    low: q.low,
                    close: q.close,
                    volume: q.volume,
                });
            }
        }
    }
    hist
}

/// 取某标的「截至 `as_of` 前一交易日」的历史切片（不含当日）。
///
/// 标的不存在时返回空切片——策略据此判定样本不足。
pub fn prior_bars<'a>(h: &'a SymbolHistory, symbol: &str, as_of: NaiveDate) -> &'a [HistoryBar] {
    match h.get(symbol) {
        None => &[],
        Some(bars) => {
            let idx = bars.partition_point(|b| b.date < as_of);
            &bars[..idx]
        }
    }
}

/// 收盘价序列。
pub fn closes(bars: &[HistoryBar]) -> Vec<f64> {
    bars.iter().map(|b| b.close).collect()
}

/// 最高价序列。
pub fn highs(bars: &[HistoryBar]) -> Vec<f64> {
    bars.iter().map(|b| b.high).collect()
}

/// 最低价序列。
pub fn lows(bars: &[HistoryBar]) -> Vec<f64> {
    bars.iter().map(|b| b.low).collect()
}

/// 最近 `n` 根的简单均线；样本不足返回 `None`。
pub fn sma_last(v: &[f64], n: usize) -> Option<f64> {
    if v.len() < n || n == 0 {
        return None;
    }
    let s: f64 = v[v.len() - n..].iter().sum();
    Some(s / n as f64)
}

/// 简单均线序列：第 i 项为 `v[..=i]` 最近 n 项均值，样本不足为 NaN。
pub fn sma_series(v: &[f64], n: usize) -> Vec<f64> {
    v.iter()
        .enumerate()
        .map(|(i, _)| {
            if i + 1 >= n {
                let s: f64 = v[i + 1 - n..=i].iter().sum();
                s / n as f64
            } else {
                f64::NAN
            }
        })
        .collect()
}

/// 序列最后 `k` 个有效值的线性回归斜率；不足或非有限返回 `None`。
pub fn slope_last(vals: &[f64], k: usize) -> Option<f64> {
    let start = vals.len().checked_sub(k)?;
    let seg = &vals[start..];
    if seg.len() < 2 || seg.iter().any(|x| !x.is_finite()) {
        return None;
    }
    let n = seg.len() as f64;
    let mean_x = (n - 1.0) / 2.0;
    let mean_y = seg.iter().sum::<f64>() / n;
    let mut num = 0.0;
    let mut den = 0.0;
    for (i, y) in seg.iter().enumerate() {
        let dx = i as f64 - mean_x;
        num += dx * (y - mean_y);
        den += dx * dx;
    }
    if den.abs() < f64::EPSILON {
        return Some(0.0);
    }
    Some(num / den)
}

/// 最近 `n` 根最高价；样本不足返回 `None`。
pub fn highest(bars: &[HistoryBar], n: usize) -> Option<f64> {
    if bars.len() < n || n == 0 {
        return None;
    }
    bars[bars.len() - n..]
        .iter()
        .map(|b| b.high)
        .fold(None::<f64>, |acc, x| Some(acc.map_or(x, |m: f64| m.max(x))))
}

/// 最近 `n` 根最低价；样本不足返回 `None`。
pub fn lowest(bars: &[HistoryBar], n: usize) -> Option<f64> {
    if bars.len() < n || n == 0 {
        return None;
    }
    bars[bars.len() - n..]
        .iter()
        .map(|b| b.low)
        .fold(None::<f64>, |acc, x| Some(acc.map_or(x, |m: f64| m.min(x))))
}

/// ATR（真实波幅均值，Wilder 简化版：N 日简单均值）。
///
/// 真实波幅 TR_i = max(高_i−低_i, |高_i−收_{i−1}|, |低_i−收_{i−1}|)；
/// 首根 TR 退化为高−低。样本不足（少于 n 根）返回 `None`。
pub fn atr_last(highs: &[f64], lows: &[f64], closes: &[f64], n: usize) -> Option<f64> {
    if closes.len() < n || highs.len() != closes.len() || lows.len() != closes.len() {
        return None;
    }
    let mut trs = Vec::with_capacity(closes.len());
    trs.push(highs[0] - lows[0]);
    for i in 1..closes.len() {
        let pc = closes[i - 1];
        let tr = (highs[i] - lows[i])
            .max((highs[i] - pc).abs())
            .max((lows[i] - pc).abs());
        trs.push(tr);
    }
    sma_last(&trs, n)
}

/// 距最近 `n` 日最高收盘价的回撤比例（0.03 = 距新高 3%）。
/// 样本不足返回 `None`；`n == 0` 视为无效。
pub fn drawdown_from_high(closes: &[f64], n: usize) -> Option<f64> {
    if closes.len() < n || n == 0 {
        return None;
    }
    let hi = closes[closes.len() - n..]
        .iter()
        .cloned()
        .fold(None::<f64>, |acc, x| Some(acc.map_or(x, |m: f64| m.max(x))))?;
    if hi <= 0.0 || !hi.is_finite() {
        return None;
    }
    let last = *closes.last()?;
    Some(1.0 - last / hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(d: u32, c: f64) -> HistoryBar {
        HistoryBar {
            date: NaiveDate::from_ymd_opt(2025, 1, d).unwrap(),
            open: c,
            high: c + 1.0,
            low: c - 1.0,
            close: c,
            volume: 1000.0,
        }
    }

    #[test]
    fn prior_bars_excludes_current_day() {
        let mut h = SymbolHistory::new();
        h.insert(
            "sh600000".into(),
            vec![bar(1, 10.0), bar(2, 11.0), bar(3, 12.0)],
        );
        let as_of = NaiveDate::from_ymd_opt(2025, 1, 3).unwrap();
        let prior = prior_bars(&h, "sh600000", as_of);
        assert_eq!(prior.len(), 2);
        assert_eq!(prior[1].close, 11.0);
        // 未知标的返回空切片（不 panic）
        assert!(prior_bars(&h, "sz000001", as_of).is_empty());
    }

    #[test]
    fn sma_and_slope() {
        let v = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_eq!(sma_last(&v, 3), Some(4.0));
        assert_eq!(sma_last(&v, 6), None);
        let s = sma_series(&v, 3);
        assert!(s[1].is_nan());
        assert!((s[2] - 2.0).abs() < 1e-12);
        // 线性递增序列斜率 = 1
        let slope = slope_last(&s, 3).unwrap();
        assert!((slope - 1.0).abs() < 1e-9);
    }

    #[test]
    fn atr_basic() {
        // 稳定 K 线：高=收+1、低=收-1 → TR 恒为 2
        let c: Vec<f64> = (0..25).map(|i| 10.0 + i as f64 * 0.1).collect();
        let h: Vec<f64> = c.iter().map(|x| x + 1.0).collect();
        let l: Vec<f64> = c.iter().map(|x| x - 1.0).collect();
        let atr = atr_last(&h, &l, &c, 20).unwrap();
        assert!((atr - 2.0).abs() < 1e-9);
        // 样本不足
        assert!(atr_last(&h[..5], &l[..5], &c[..5], 20).is_none());
    }

    #[test]
    fn donchian_and_drawdown() {
        let bars: Vec<HistoryBar> = (1..=25)
            .map(|d| bar(d, 10.0 + d as f64 * 0.2))
            .collect();
        let hi = highest(&bars, 20).unwrap();
        let lo = lowest(&bars, 10).unwrap();
        // 20 日最高 = 第 25 日高（收+1，区间 1..=25）
        assert!((hi - (10.0 + 25.0 * 0.2 + 1.0)).abs() < 1e-9);
        // 10 日最低 = 第 16 日低（收-1）
        assert!((lo - (10.0 + 16.0 * 0.2 - 1.0)).abs() < 1e-9);
        let dd = drawdown_from_high(&closes(&bars), 25).unwrap();
        // 最后收盘就是最高 → 回撤 0
        assert!(dd.abs() < 1e-12);
        // 样本不足
        assert!(highest(&bars[..3], 20).is_none());
    }
}
