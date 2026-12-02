//! M7 增量包策略测试：达瓦斯箱体 / 埃尔德双滤网 / CANSLIM 技术子集。

use chrono::{Duration, NaiveDate};
use quantagent_core::backtest::{
    CanslimTechStrategy, DarvasStrategy, ElderDualStrategy, HistoryBar, Side, Strategy,
    StrategyContext, SymbolHistory, weekly_closes,
};
use std::collections::BTreeMap;
use std::sync::Arc;

fn bars_from(start_day: u32, n: usize, gen: impl Fn(usize) -> f64) -> Vec<HistoryBar> {
    (0..n)
        .map(|i| {
            let c = gen(i);
            HistoryBar {
                date: NaiveDate::from_ymd_opt(2025, 1, start_day)
                    .unwrap()
                    .checked_add_signed(Duration::days(i as i64))
                    .unwrap(),
                open: c,
                high: c + 0.3,
                low: c - 0.3,
                close: c,
                volume: 10_000.0,
            }
        })
        .collect()
}

fn snapshot(sym: &str, date: NaiveDate, close: f64, prev_close: f64) -> quantagent_core::backtest::QuoteSnapshot {
    quantagent_core::backtest::QuoteSnapshot {
        symbol: sym.into(),
        trade_date: date,
        open: close,
        high: close + 0.3,
        low: close - 0.3,
        close,
        prev_close,
        volume: 10_000.0,
        price_ceiling: None,
        price_floor: None,
        is_suspended: false,
        is_st: false,
    }
}

fn ctx_with(history: &SymbolHistory, sym: &str, date: NaiveDate, close: f64, prev_close: f64) -> StrategyContext {
    let mut quotes = BTreeMap::new();
    quotes.insert(sym.to_string(), snapshot(sym, date, close, prev_close));
    StrategyContext {
        trade_date: date,
        quotes,
        factors: BTreeMap::new(),
        cash: 1_000_000.0,
        initial_cash: 1_000_000.0,
        realized_pnl: 0.0,
        history: Arc::new(history.clone()),
    }
}

#[test]
fn darvas_buys_on_box_breakout() {
    let mut h = SymbolHistory::new();
    // 25 根横盘箱体 10~11（高度 1 ≥ 10×5%），当日收 12 突破
    h.insert("sh600000".into(), bars_from(1, 25, |i| if i % 2 == 0 { 10.0 } else { 11.0 }));
    let date = NaiveDate::from_ymd_opt(2025, 2, 1).unwrap();
    let ctx = ctx_with(&h, "sh600000", date, 12.0, 11.0);
    let intents = DarvasStrategy::default().on_bar(&ctx, &BTreeMap::new());
    assert_eq!(intents.len(), 1, "突破箱体上沿应买入");
    assert_eq!(intents[0].side, Side::Buy);
    assert!(intents[0].stop_price.is_some(), "应携带止损价（箱体下沿）");
}

#[test]
fn darvas_ignores_narrow_box() {
    let mut h = SymbolHistory::new();
    // 恒定 10 元 → 箱体高度 0 < 5% → 无效箱体，即使收盘 12 也不买
    h.insert("sh600000".into(), bars_from(1, 25, |_| 10.0));
    let date = NaiveDate::from_ymd_opt(2025, 2, 1).unwrap();
    let ctx = ctx_with(&h, "sh600000", date, 12.0, 11.0);
    let intents = DarvasStrategy::default().on_bar(&ctx, &BTreeMap::new());
    assert!(intents.is_empty(), "过窄箱体不参与突破判定");
}

#[test]
fn weekly_closes_aggregates_by_iso_week() {
    // 从周一开始连续 35 天 = 恰好 5 个完整 ISO 周
    let bars = bars_from(6, 35, |i| 10.0 + i as f64 * 0.1);
    let wc = weekly_closes(&bars);
    assert_eq!(wc.len(), 5, "35 天 = 5 个 ISO 周");
    assert!(wc.iter().all(|v| v.is_finite()), "完整周不应有 NaN");
}

#[test]
fn elder_dual_silent_without_enough_weeks() {
    let mut h = SymbolHistory::new();
    h.insert("sh600000".into(), bars_from(1, 30, |i| 10.0 + i as f64 * 0.05));
    let date = NaiveDate::from_ymd_opt(2025, 2, 10).unwrap();
    let ctx = ctx_with(&h, "sh600000", date, 12.0, 11.0);
    let intents = ElderDualStrategy::default().on_bar(&ctx, &BTreeMap::new());
    assert!(intents.is_empty(), "周线样本不足（<12 周）不得伪造信号");
}

#[test]
fn elder_dual_exits_when_trend_breaks() {
    let mut h = SymbolHistory::new();
    // 90 天：前 70 天稳步上行，后 20 天快速下跌（周线转跌）。
    // 注意：必须一次生成保证日期连续升序（分段拼接会重排日期导致 prior_bars 失准）。
    let last_close = 10.0 + 69.0 * 0.1;
    let all = bars_from(1, 90, |i| {
        if i < 70 {
            10.0 + i as f64 * 0.1
        } else {
            last_close - (i - 69) as f64 * 0.3
        }
    });
    h.insert("sh600000".into(), all);
    let date = NaiveDate::from_ymd_opt(2025, 4, 30).unwrap();
    let mut positions = BTreeMap::new();
    positions.insert(
        "sh600000".into(),
        quantagent_core::backtest::PositionState {
            total_qty: 500,
            available_qty: 500,
            frozen_qty: 0,
            cost_basis: 12.0,
        },
    );
    let ctx = ctx_with(&h, "sh600000", date, 8.0, 9.0);
    let intents = ElderDualStrategy::default().on_bar(&ctx, &positions);
    assert_eq!(intents.len(), 1, "周线趋势破坏应卖出");
    assert_eq!(intents[0].side, Side::Sell);
}

#[test]
fn canslim_buys_when_n_l_m_all_pass() {
    let mut h = SymbolHistory::new();
    // 260 根稳步上行：N（接近新高）、M（池均值 = 自身向上）、L（单标的池分位 1.0）
    h.insert("sh600000".into(), bars_from(1, 260, |i| 10.0 + i as f64 * 0.02));
    let date = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
    let ctx = ctx_with(&h, "sh600000", date, 15.0, 14.5);
    let intents = CanslimTechStrategy::default().on_bar(&ctx, &BTreeMap::new());
    assert_eq!(intents.len(), 1, "N/L/M 全过应买入");
    assert_eq!(intents[0].side, Side::Buy);
    // 7% 止损价
    let stop = intents[0].stop_price.unwrap();
    assert!((stop - 15.0 * 0.93).abs() < 1e-9, "止损价应为买入价 × 0.93");
}

#[test]
fn canslim_waits_when_market_down() {
    let mut h = SymbolHistory::new();
    // 260 根稳步下行 → M 因子（池均值 = 自身 MA50 向下）→ 观望
    h.insert("sh600000".into(), bars_from(1, 260, |i| 30.0 - i as f64 * 0.02));
    let date = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
    let ctx = ctx_with(&h, "sh600000", date, 15.0, 14.5);
    let intents = CanslimTechStrategy::default().on_bar(&ctx, &BTreeMap::new());
    assert!(intents.is_empty(), "大盘向下（M 不过）应观望");
}

#[test]
fn canslim_exits_on_7pct_stop() {
    let mut h = SymbolHistory::new();
    h.insert("sh600000".into(), bars_from(1, 260, |i| 10.0 + i as f64 * 0.02));
    let date = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
    let ctx = ctx_with(&h, "sh600000", date, 8.0, 10.0);
    let mut positions = BTreeMap::new();
    // 成本 10 元，7% 止损线 9.3 → 现价 8 触发止损
    positions.insert(
        "sh600000".into(),
        quantagent_core::backtest::PositionState {
            total_qty: 1000,
            available_qty: 1000,
            frozen_qty: 0,
            cost_basis: 10_000.0,
        },
    );
    let intents = CanslimTechStrategy::default().on_bar(&ctx, &positions);
    assert_eq!(intents.len(), 1, "跌破 7% 止损应卖出");
    assert_eq!(intents[0].side, Side::Sell);
}
