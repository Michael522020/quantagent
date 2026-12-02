//! 回测引擎端到端测试。
//!
//! 核心验收：
//!   AC-06 T+1、停牌、涨跌停
//!   AC-07 涨跌停与价格笼子
//!   AC-08 申报数量规则
//!   确定性：同输入两次回测**逐笔一致**（FR-3.2）

use chrono::NaiveDate;
use quantagent_core::backtest::{
    export_csv, export_html, BacktestConfig, BacktestEngine, FactorTable, FactorTableByDate,
    OrderStatus, QuoteSnapshot, QuoteTableByDate, Side,
};
use std::collections::BTreeMap;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn quote(symbol: &str, date: &str, prev: f64, close: f64) -> QuoteSnapshot {
    QuoteSnapshot {
        symbol: symbol.into(),
        trade_date: d(date),
        open: prev,
        high: close.max(prev) * 1.005,
        low: close.min(prev) * 0.995,
        close,
        prev_close: prev,
        volume: 1_000_000.0,
        price_ceiling: None,
        price_floor: None,
        is_suspended: false,
        is_st: false,
    }
}

/// 构造 10 个交易日的行情与因子。
fn build_scenario() -> (Vec<NaiveDate>, QuoteTableByDate, FactorTableByDate) {
    let dates: Vec<NaiveDate> = (0..10)
        .map(|i| d("2026-01-05") + chrono::Duration::days(i))
        .collect();

    let mut quotes = QuoteTableByDate::new();
    let mut factors = FactorTableByDate::new();

    for (i, date) in dates.iter().enumerate() {
        let day = date.format("%Y-%m-%d").to_string();

        // 价格先涨后跌，制造金叉与死叉
        let closes: Vec<f64> = if i < 5 {
            vec![10.0, 10.5, 11.0, 11.5, 12.0]
        } else {
            vec![12.0, 11.5, 11.0, 10.5, 10.0]
        };
        let mut day_quotes = BTreeMap::new();
        let mut day_factors = BTreeMap::new();

        for (j, &c) in closes.iter().enumerate() {
            let sym = format!("sh60{:04}", j);
            let prev = if j == 0 { c } else { closes[j - 1] };
            day_quotes.insert(sym.clone(), quote(&sym, &day, prev, c));

            // 因子随**日期**变化：前 5 天金叉（ma_5 > ma_20），后 5 天死叉。
            // 前 4 天因子不可算 → None（用于验证「缺失即 None」纪律）。
            let mut f = BTreeMap::new();
            if i >= 4 {
                let (fast, slow) = if i < 5 {
                    (c + 0.5, c - 0.5)
                } else {
                    (c - 0.5, c + 0.5)
                };
                f.insert("ma_5".to_string(), Some(fast));
                f.insert("ma_20".to_string(), Some(slow));
            }
            day_factors.insert(sym, f);
        }

        quotes.insert(*date, day_quotes);
        factors.insert(*date, day_factors);
    }

    (dates, quotes, factors)
}

/// 简单策略：MA5 > MA20 买，反之卖。
struct TestStrategy;

impl quantagent_core::backtest::Strategy for TestStrategy {
    fn name(&self) -> &str {
        "测试策略"
    }

    fn on_bar(
        &self,
        ctx: &quantagent_core::backtest::StrategyContext,
        positions: &BTreeMap<String, quantagent_core::backtest::PositionState>,
    ) -> Vec<quantagent_core::backtest::OrderIntent> {
        let mut out = Vec::new();
        for (sym, q) in &ctx.quotes {
            let (Some(fast), Some(slow)) = (
                ctx.factor(sym, "ma_5"),
                ctx.factor(sym, "ma_20"),
            ) else {
                continue;
            };
            let held = positions.get(sym).map(|p| p.total_qty).unwrap_or(0);
            if fast > slow && held == 0 {
                out.push(quantagent_core::backtest::OrderIntent {
                    symbol: sym.clone(),
                    side: Side::Buy,
                    quantity: 100,
                    limit_price: q.close,
                    stop_price: None,
                    source: "test".into(),
                });
            } else if fast < slow && held > 0 {
                out.push(quantagent_core::backtest::OrderIntent {
                    symbol: sym.clone(),
                    side: Side::Sell,
                    quantity: held,
                    limit_price: q.close,
                    stop_price: None,
                    source: "test".into(),
                });
            }
        }
        out
    }
}

#[test]
fn backtest_is_deterministic() {
    // FR-3.2：同输入两次回测必须逐笔一致
    let (dates, quotes, factors) = build_scenario();
    let engine = BacktestEngine::new(BacktestConfig::default());

    let r1 = engine.run("run1", &TestStrategy, &dates, &quotes, &factors);
    let r2 = engine.run("run1", &TestStrategy, &dates, &quotes, &factors);

    assert_eq!(r1.fills.len(), r2.fills.len(), "成交笔数应一致");
    for (a, b) in r1.fills.iter().zip(r2.fills.iter()) {
        assert_eq!(a.fill_id, b.fill_id);
        assert_eq!(a.symbol, b.symbol);
        assert_eq!(a.price, b.price, "成交价应逐笔一致");
        assert_eq!(a.quantity, b.quantity);
        assert_eq!(a.trade_date, b.trade_date);
        assert!((a.fee.total() - b.fee.total()).abs() < 1e-12, "费用应一致");
    }
    assert_eq!(r1.orders.len(), r2.orders.len());
    assert_eq!(r1.final_cash, r2.final_cash, "期末现金应一致");
    assert_eq!(r1.equity_curve.len(), r2.equity_curve.len());
}

#[test]
fn backtest_produces_fills_and_equity_curve() {
    let (dates, quotes, factors) = build_scenario();
    let engine = BacktestEngine::new(BacktestConfig::default());
    let r = engine.run("run1", &TestStrategy, &dates, &quotes, &factors);

    println!("成交笔数：{}", r.fills.len());
    println!("期末现金：{:.2}", r.final_cash);
    println!("净值点：{}", r.equity_curve.len());

    assert!(!r.fills.is_empty(), "应产生成交");
    assert_eq!(r.equity_curve.len(), dates.len(), "净值曲线每个交易日一点");

    // 第一次买入 + 后续卖出
    let buys = r.fills.iter().filter(|f| f.side == Side::Buy).count();
    let sells = r.fills.iter().filter(|f| f.side == Side::Sell).count();
    assert!(buys > 0, "应有买入");
    assert!(sells > 0, "应有卖出");
}

#[test]
fn t_plus_one_blocks_same_day_sell() {
    // 构造一个策略：当天买入当天卖出
    struct BuySellSameDay;

    impl quantagent_core::backtest::Strategy for BuySellSameDay {
        fn name(&self) -> &str {
            "当日买卖"
        }
        fn on_bar(
            &self,
            ctx: &quantagent_core::backtest::StrategyContext,
            _positions: &BTreeMap<String, quantagent_core::backtest::PositionState>,
        ) -> Vec<quantagent_core::backtest::OrderIntent> {
            let mut out = Vec::new();
            for (sym, q) in &ctx.quotes {
                out.push(quantagent_core::backtest::OrderIntent {
                    symbol: sym.clone(),
                    side: Side::Buy,
                    quantity: 100,
                    limit_price: q.close,
                    stop_price: None,
                    source: "same_day".into(),
                });
                out.push(quantagent_core::backtest::OrderIntent {
                    symbol: sym.clone(),
                    side: Side::Sell,
                    quantity: 100,
                    limit_price: q.close,
                    stop_price: None,
                    source: "same_day".into(),
                });
            }
            out
        }
    }

    let (dates, quotes, factors) = build_scenario();
    let engine = BacktestEngine::new(BacktestConfig::default());
    let r = engine.run("t1", &BuySellSameDay, &dates, &quotes, &factors);

    // 当日买入的卖出委托必须被拒（T+1）
    let rejected = r
        .orders
        .iter()
        .filter(|o| o.status == OrderStatus::Rejected)
        .count();
    assert!(rejected > 0, "T+1 约束应导致当日卖出被拒");

    // 被拒订单的理由须提到 T+1 或可卖数量
    let reasons: Vec<&str> = r
        .orders
        .iter()
        .filter(|o| o.status == OrderStatus::Rejected)
        .filter_map(|o| o.reason.as_deref())
        .collect();
    assert!(
        reasons.iter().any(|r| r.contains("T+1") || r.contains("可卖")),
        "拒绝理由须说明 T+1 约束，实际：{reasons:?}"
    );
}

#[test]
fn suspended_symbol_is_not_traded() {
    let (dates, mut quotes, factors) = build_scenario();
    // 把第一天的所有标的设为停牌
    if let Some(day) = quotes.get_mut(&dates[0]) {
        for q in day.values_mut() {
            q.is_suspended = true;
        }
    }

    let engine = BacktestEngine::new(BacktestConfig::default());
    let r = engine.run("s1", &TestStrategy, &dates, &quotes, &factors);

    // 第一天不应有成交
    let first_day_fills = r
        .fills
        .iter()
        .filter(|f| f.trade_date == dates[0])
        .count();
    assert_eq!(first_day_fills, 0, "停牌日不应成交");
}

#[test]
fn order_above_limit_is_rejected_in_backtest() {
    struct OverLimitStrategy;

    impl quantagent_core::backtest::Strategy for OverLimitStrategy {
        fn name(&self) -> &str {
            "超涨停"
        }
        fn on_bar(
            &self,
            ctx: &quantagent_core::backtest::StrategyContext,
            _positions: &BTreeMap<String, quantagent_core::backtest::PositionState>,
        ) -> Vec<quantagent_core::backtest::OrderIntent> {
            let mut out = Vec::new();
            for (sym, q) in &ctx.quotes {
                out.push(quantagent_core::backtest::OrderIntent {
                    symbol: sym.clone(),
                    side: Side::Buy,
                    quantity: 100,
                    limit_price: q.close * 1.5, // 远超涨停
                    source: "over".into(),
                    stop_price: None,
                });
            }
            out
        }
    }

    let (dates, quotes, factors) = build_scenario();
    let engine = BacktestEngine::new(BacktestConfig::default());
    let r = engine.run("o1", &OverLimitStrategy, &dates, &quotes, &factors);

    assert!(r.fills.is_empty(), "超涨停不应成交");
    let rejected = r
        .orders
        .iter()
        .filter(|o| o.status == OrderStatus::Rejected)
        .count();
    assert_eq!(rejected, r.orders.len(), "全部委托应被拒");
}

#[test]
fn quantity_is_trimmed_to_round_lot() {
    struct OddLotStrategy;

    impl quantagent_core::backtest::Strategy for OddLotStrategy {
        fn name(&self) -> &str {
            "零股"
        }
        fn on_bar(
            &self,
            ctx: &quantagent_core::backtest::StrategyContext,
            _positions: &BTreeMap<String, quantagent_core::backtest::PositionState>,
        ) -> Vec<quantagent_core::backtest::OrderIntent> {
            let mut out = Vec::new();
            for (sym, q) in &ctx.quotes {
                out.push(quantagent_core::backtest::OrderIntent {
                    symbol: sym.clone(),
                    side: Side::Buy,
                    quantity: 150, // 非整百
                    limit_price: q.close,
                    source: "odd".into(),
                    stop_price: None,
                });
            }
            out
        }
    }

    let (dates, quotes, factors) = build_scenario();
    let engine = BacktestEngine::new(BacktestConfig::default());
    let r = engine.run("q1", &OddLotStrategy, &dates, &quotes, &factors);

    for f in &r.fills {
        assert_eq!(f.quantity % 100, 0, "成交数量须为整百，实际 {}", f.quantity);
    }
}

#[test]
fn reports_export_correctly() {
    let (dates, quotes, factors) = build_scenario();
    let engine = BacktestEngine::new(BacktestConfig::default());
    let r = engine.run("rep1", &TestStrategy, &dates, &quotes, &factors);

    let dir = tempfile::tempdir().unwrap();
    let csv_path = dir.path().join("fills.csv");
    let html_path = dir.path().join("report.html");

    export_csv(&r, &csv_path).unwrap();
    export_html(&r, &html_path).unwrap();

    let csv = std::fs::read_to_string(&csv_path).unwrap();
    assert!(csv.contains("成交编号"), "CSV 应有表头");
    assert!(csv.lines().count() >= r.fills.len() + 1);

    let html = std::fs::read_to_string(&html_path).unwrap();
    assert!(html.contains("回测报告"));
    assert!(html.contains("绩效指标"));
    assert!(html.contains("逐笔明细"));
    assert!(html.contains("不构成任何投资建议"), "须含免责声明");
    // 涨跌色须符合 A 股惯例
    assert!(html.contains("#F5465C"), "买入须为红");
    assert!(html.contains("#2EBD85"), "卖出须为绿");
}

#[test]
fn insufficient_sample_is_marked_not_zero() {
    // 样本不足时绩效指标须显示「样本不足」而非 0
    let (dates, quotes, factors) = build_scenario();
    let engine = BacktestEngine::new(BacktestConfig::default());
    let r = engine.run("p1", &TestStrategy, &dates, &quotes, &factors);

    if r.performance.trade_count < 30 {
        assert!(
            r.performance.sharpe.is_insufficient(),
            "样本不足时夏普须标记为样本不足"
        );
        assert!(r.performance.sharpe.display().contains("样本不足"));
    }
}
