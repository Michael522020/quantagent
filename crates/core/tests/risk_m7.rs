//! M7 增量包风控规则测试（T-55.6）：埃尔德单笔风险 2% 与月度熔断 6%。
//! 纪律：fail-closed——无效止损直接拒绝；月度状态未接线（month_start_equity ≤ 0）不误伤。

use quantagent_core::risk::{GateVerdict, RiskContext, RiskEngine, RiskIntent, RiskLimits};

fn intent(side: &str, price: f64, qty: i64, stop: Option<f64>) -> RiskIntent {
    RiskIntent {
        symbol: "sh600519".into(),
        side: side.into(),
        price,
        quantity: qty,
        current_position_value: 0.0,
        total_position_value: 0.0,
        total_equity: 1_000_000.0,
        trades_today: 0,
        is_suspended: false,
        is_st: false,
        price_ceiling: price * 1.2,
        price_floor: price * 0.8,
        sellable_qty: 0,
        submitted_at_ms: 0,
        stop_price: stop,
    }
}

#[test]
fn elder_single_risk_trims_to_budget() {
    let e = RiskEngine::new(RiskLimits::default()).unwrap();
    let ctx = RiskContext::new(RiskLimits::default());
    // 价格 100、止损 50 → 每股风险 50；2% × 100 万 = 2 万 → 预算 400 股
    // 数量 450：单票仓位（45k ≤ 200k）与金额（45k ≤ 50k）均通过，仅单笔风险裁剪
    let i = intent("买入", 100.0, 450, Some(50.0));
    match e.evaluate(&i, &ctx) {
        GateVerdict::Trim { after, rule, .. } => {
            assert_eq!(rule, "单笔风险", "应短路在单笔风险规则");
            assert_eq!(after as i64, 400, "裁剪至风险预算股数");
        }
        _ => panic!("应裁剪至风险预算"),
    }
}

#[test]
fn elder_single_risk_passes_within_budget_and_without_stop() {
    let e = RiskEngine::new(RiskLimits::default()).unwrap();
    let ctx = RiskContext::new(RiskLimits::default());
    // 预算内：200 股 ≤ 400
    let i = intent("买入", 100.0, 200, Some(50.0));
    assert!(!e.evaluate(&i, &ctx).is_reject());
    // 未给止损价 → 规则不适用（不误伤）
    let i = intent("买入", 100.0, 100, None);
    assert!(!e.evaluate(&i, &ctx).is_reject());
}

#[test]
fn elder_single_risk_rejects_invalid_stop() {
    let e = RiskEngine::new(RiskLimits::default()).unwrap();
    let ctx = RiskContext::new(RiskLimits::default());
    let i = intent("买入", 100.0, 100, Some(110.0)); // 止损高于委托价 = 意图缺陷
    match e.evaluate(&i, &ctx) {
        GateVerdict::Reject { rule, .. } => assert_eq!(rule, "单笔风险"),
        _ => panic!("意图缺陷应直接拒绝（fail-closed）"),
    }
}

#[test]
fn elder_single_risk_rejects_zero_lot_budget() {
    let mut l = RiskLimits::default();
    l.max_single_risk_pct = 0.0005; // 预算 500 元，止损距离 10 元 → 50 股 → 整百对齐 0
    let e = RiskEngine::new(l.clone()).unwrap();
    let ctx = RiskContext::new(l);
    let i = intent("买入", 100.0, 100, Some(90.0));
    match e.evaluate(&i, &ctx) {
        GateVerdict::Reject { rule, .. } => assert_eq!(rule, "单笔风险"),
        _ => panic!("预算可买 0 股应拒绝"),
    }
}

#[test]
fn elder_month_breaker_rejects_buys_at_6pct_loss() {
    let e = RiskEngine::new(RiskLimits::default()).unwrap();
    let mut ctx = RiskContext::new(RiskLimits::default());
    ctx.month_start_equity = 1_000_000.0;
    ctx.month_pnl = -70_000.0; // -7%，超过 6% 熔断线

    let buy = intent("买入", 100.0, 100, None);
    match e.evaluate(&buy, &ctx) {
        GateVerdict::Reject { rule, .. } => assert_eq!(rule, "月度熔断"),
        _ => panic!("月度亏损达线后买入应拒绝"),
    }

    // 卖出不受熔断限制（减仓不新增敞口）
    let mut sell = intent("卖出", 100.0, 100, None);
    sell.sellable_qty = 100;
    assert!(!e.evaluate(&sell, &ctx).is_reject(), "熔断只禁买不禁卖");

    // 亏损 5% 未达线 → 放行
    ctx.month_pnl = -50_000.0;
    assert!(!e.evaluate(&buy, &ctx).is_reject());
}

#[test]
fn elder_rules_fail_closed_on_invalid_limits() {
    let mut l = RiskLimits::default();
    l.max_single_risk_pct = 0.0; // 非法：必须为正
    assert!(RiskEngine::new(l).is_err(), "单笔风险阈值 0 应创建失败");

    let mut l = RiskLimits::default();
    l.max_month_loss_pct = 1.5; // 超硬顶 1.0
    assert!(RiskEngine::new(l).is_err(), "月度熔断阈值超 1.0 应创建失败");
}
