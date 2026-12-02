//! 多流派策略集（增量包 M7）。
//!
//! 纪律：
//! - 策略只依赖 `StrategyContext`（含 `history` 历史访问），不触引擎内部状态；
//! - 样本不足时不产生信号（不伪造）；
//! - 数量整百对齐交给闸门层做最终校验，策略侧先自行对齐减少无效意图；
//! - 「整百对齐为 0」时不下单。

use super::engine::{OrderIntent, Side, Strategy, StrategyContext};
use super::indicators::*;
use crate::backtest::PositionState;
use chrono::NaiveDate;
use std::collections::BTreeMap;

/// 把股数向下对齐到整百；不足一手返回 0。
fn lot_align(qty: i64) -> i64 {
    if qty < 100 {
        0
    } else {
        qty / 100 * 100
    }
}

// ============================================================
// P1 · 海龟（唐奇安突破 + ATR 头寸）
// ============================================================

/// 海龟策略。
///
/// 经典海龟有多单元加仓与离场阶梯；本引擎是单标的多头日线模型，
/// 实现 1 号单元：20 日唐奇安上轨突破入场、10 日下轨出场、
/// 头寸按「1% 总资金风险 / 2N（ATR）」计算。
#[derive(Debug, Clone)]
pub struct TurtleStrategy {
    /// 入场回看窗口（默认 20）
    pub entry_n: usize,
    /// 出场回看窗口（默认 10）
    pub exit_n: usize,
    /// 单笔风险占总资金比例（默认 0.01）
    pub risk_pct: f64,
    /// 止损距离 = N 倍 ATR（默认 2.0）
    pub atr_multiple: f64,
    /// 委托数量上限占初始资金比例（默认 0.20，与风控单票上限一致）
    pub max_weight: f64,
}

impl Default for TurtleStrategy {
    fn default() -> Self {
        Self {
            entry_n: 20,
            exit_n: 10,
            risk_pct: 0.01,
            atr_multiple: 2.0,
            max_weight: 0.20,
        }
    }
}

impl TurtleStrategy {
    fn atr_for(&self, bars: &[HistoryBar]) -> Option<f64> {
        atr_last(&highs(bars), &lows(bars), &closes(bars), self.entry_n)
    }
}

impl Strategy for TurtleStrategy {
    fn name(&self) -> &str {
        "海龟（唐奇安突破）"
    }

    fn on_bar(
        &self,
        ctx: &StrategyContext,
        positions: &BTreeMap<String, PositionState>,
    ) -> Vec<OrderIntent> {
        let mut out = Vec::new();
        for (sym, q) in &ctx.quotes {
            if q.is_suspended {
                continue;
            }
            let prior = prior_bars(&ctx.history, sym, q.trade_date);
            let held = positions.get(sym).map(|p| p.total_qty).unwrap_or(0);

            if held > 0 {
                // 出场：收盘跌破前 exit_n 日最低价
                if let Some(lo) = lowest(prior, self.exit_n) {
                    if q.close < lo {
                        out.push(OrderIntent {
                            symbol: sym.clone(),
                            side: Side::Sell,
                            quantity: held,
                            limit_price: q.close,
                            stop_price: None,
                            source: "turtle".into(),
                        });
                    }
                }
            } else {
                // 入场：收盘突破前 entry_n 日最高价
                let (Some(hi), Some(atr)) =
                    (highest(prior, self.entry_n), self.atr_for(prior))
                else {
                    continue; // 样本不足，不伪造信号
                };
                if q.close > hi {
                    let stop_dist = self.atr_multiple * atr;
                    if stop_dist <= 0.0 || !stop_dist.is_finite() {
                        continue;
                    }
                    // 头寸：风险金额 / 止损距离；再与单票权重上限取小
                    let risk_qty =
                        ((ctx.initial_cash * self.risk_pct) / stop_dist).floor() as i64;
                    let weight_qty =
                        ((ctx.initial_cash * self.max_weight) / q.close).floor() as i64;
                    let qty = lot_align(risk_qty.min(weight_qty));
                    if qty > 0 {
                        out.push(OrderIntent {
                            symbol: sym.clone(),
                            side: Side::Buy,
                            quantity: qty,
                            limit_price: q.close,
                            stop_price: Some(q.close - self.atr_multiple * atr),
                            source: "turtle".into(),
                        });
                    }
                }
            }
        }
        out
    }
}

// ============================================================
// P1 · 葛兰碧（MA200 四类可量化信号）
// ============================================================

/// 葛兰碧策略：MA200 八法则的可量化子集。
///
/// 实现四类信号：金叉买入、死叉卖出、回踩支撑买入、反弹受阻卖出。
/// 其余四类依赖量价形态判读，**未实现**（见 CLI 对比报告的依赖登记）。
#[derive(Debug, Clone)]
pub struct GranvilleStrategy {
    /// 长周期均线（默认 200）
    pub ma_n: usize,
    /// 斜率回归窗口（默认 5）
    pub slope_k: usize,
    /// 「贴近均线」判定阈值（相对 MA 的比例，默认 0.02）
    pub near_pct: f64,
}

impl Default for GranvilleStrategy {
    fn default() -> Self {
        Self {
            ma_n: 200,
            slope_k: 5,
            near_pct: 0.02,
        }
    }
}

impl GranvilleStrategy {
    /// 计算截至今日的 MA 序列、今日值、昨日值与斜率。
    /// 返回 None 表示样本不足。
    fn ma_state(
        &self,
        prior: &[HistoryBar],
    ) -> Option<(Vec<f64>, f64, f64, f64)> {
        let c = closes(prior);
        if c.len() < self.ma_n + self.slope_k {
            return None; // 需要 ma_n 根算斜率序列
        }
        let series = sma_series(&c, self.ma_n);
        let ma_now = *series.last()?;
        let ma_prev = series[series.len() - 2];
        let slope = slope_last(&series, self.slope_k)?;
        if !ma_now.is_finite() || !ma_prev.is_finite() {
            return None;
        }
        Some((series, ma_now, ma_prev, slope))
    }
}

impl Strategy for GranvilleStrategy {
    fn name(&self) -> &str {
        "葛兰碧（MA200 四信号）"
    }

    fn on_bar(
        &self,
        ctx: &StrategyContext,
        positions: &BTreeMap<String, PositionState>,
    ) -> Vec<OrderIntent> {
        let mut out = Vec::new();
        for (sym, q) in &ctx.quotes {
            if q.is_suspended {
                continue;
            }
            let prior = prior_bars(&ctx.history, sym, q.trade_date);
            let Some((_, ma_now, ma_prev, slope)) = self.ma_state(prior) else {
                continue;
            };
            let held = positions.get(sym).map(|p| p.total_qty).unwrap_or(0);
            let prev_close = q.prev_close;
            let near = (q.close - ma_now).abs() <= ma_now * self.near_pct;

            // 金叉买入：昨日收在 MA 下方、今日收上方，且均线向上
            let golden_cross = prev_close < ma_prev && q.close > ma_now && slope >= 0.0;
            // 死叉卖出
            let death_cross = prev_close > ma_prev && q.close < ma_now;
            // 回踩支撑买入：多头排列（MA 向上、价在上）+ 贴近均线 + 收阳
            let pullback_buy =
                q.close > ma_now && slope >= 0.0 && near && q.close > q.open;
            // 反弹受阻卖出：空头排列（MA 向下、价在下）+ 贴近均线 + 收阴
            let rally_sell =
                q.close < ma_now && slope <= 0.0 && near && q.close < q.open;

            if held == 0 && (golden_cross || pullback_buy) {
                let qty = lot_align(((ctx.initial_cash * 0.20) / q.close).floor() as i64);
                if qty > 0 {
                    out.push(OrderIntent {
                        symbol: sym.clone(),
                        side: Side::Buy,
                        quantity: qty,
                        limit_price: q.close,
                        stop_price: None,
                        source: "granville".into(),
                    });
                }
            } else if held > 0 && (death_cross || rally_sell) {
                out.push(OrderIntent {
                    symbol: sym.clone(),
                    side: Side::Sell,
                    quantity: held,
                    limit_price: q.close,
                    stop_price: None,
                    source: "granville".into(),
                });
            }
        }
        out
    }
}

// ============================================================
// 测试
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backtest::QuoteSnapshot;

    /// 合成 K 线：从 base 起、每日涨 step（可带回调节奏）。
    fn bars(n: usize, base: f64, step: f64) -> Vec<HistoryBar> {
        (0..n)
            .map(|i| {
                let c = base + i as f64 * step;
                HistoryBar {
                    date: NaiveDate::from_ymd_opt(2025, 1, 1)
                        .unwrap()
                        .checked_add_signed(chrono::Duration::days(i as i64))
                        .unwrap(),
                    open: c,
                    high: c + 0.5,
                    low: c - 0.5,
                    close: c,
                    volume: 10_000.0,
                }
            })
            .collect()
    }

    fn snapshot(sym: &str, date: NaiveDate, close: f64, prev_close: f64) -> QuoteSnapshot {
        QuoteSnapshot {
            symbol: sym.into(),
            trade_date: date,
            open: close,
            high: close + 0.5,
            low: close - 0.5,
            close,
            prev_close,
            volume: 10_000.0,
            price_ceiling: None,
            price_floor: None,
            is_suspended: false,
            is_st: false,
        }
    }

    fn ctx_with<'a>(
        history: &'a SymbolHistory,
        sym: &str,
        date: NaiveDate,
        close: f64,
        prev_close: f64,
    ) -> StrategyContext {
        let mut quotes = BTreeMap::new();
        quotes.insert(sym.to_string(), snapshot(sym, date, close, prev_close));
        StrategyContext {
            trade_date: date,
            quotes,
            factors: BTreeMap::new(),
            cash: 1_000_000.0,
            initial_cash: 1_000_000.0,
            realized_pnl: 0.0,
            history: std::sync::Arc::new(history.clone()),
        }
    }

    #[test]
    fn turtle_buys_on_breakout() {
        let mut h = SymbolHistory::new();
        // 前 20 日横盘在 10 元附近，当日收盘 12 元 → 突破
        h.insert("sh600000".into(), bars(20, 10.0, 0.02));
        let date = NaiveDate::from_ymd_opt(2025, 2, 15).unwrap();
        let ctx = ctx_with(&h, "sh600000", date, 12.0, 11.0);
        let intents = TurtleStrategy::default().on_bar(&ctx, &BTreeMap::new());
        assert_eq!(intents.len(), 1, "突破应产生买入意图");
        assert_eq!(intents[0].side, Side::Buy);
        assert_eq!(intents[0].quantity % 100, 0, "数量应整百");
        assert!(intents[0].quantity > 0);
    }

    #[test]
    fn turtle_skips_on_insufficient_history() {
        let mut h = SymbolHistory::new();
        h.insert("sh600000".into(), bars(10, 10.0, 0.02)); // 只有 10 根 < 20
        let date = NaiveDate::from_ymd_opt(2025, 1, 20).unwrap();
        let ctx = ctx_with(&h, "sh600000", date, 12.0, 11.0);
        let intents = TurtleStrategy::default().on_bar(&ctx, &BTreeMap::new());
        assert!(intents.is_empty(), "样本不足不得伪造信号");
    }

    #[test]
    fn turtle_sells_on_exit_break() {
        let mut h = SymbolHistory::new();
        h.insert("sh600000".into(), bars(30, 10.0, 0.02));
        let date = NaiveDate::from_ymd_opt(2025, 2, 25).unwrap();
        // 当日收盘暴跌至 8 元 → 跌破 10 日最低
        let ctx = ctx_with(&h, "sh600000", date, 8.0, 10.5);
        let mut positions = BTreeMap::new();
        positions.insert(
            "sh600000".into(),
            PositionState {
                total_qty: 1000,
                available_qty: 1000,
                frozen_qty: 0,
                cost_basis: 10.0,
            },
        );
        let intents = TurtleStrategy::default().on_bar(&ctx, &positions);
        assert_eq!(intents.len(), 1, "跌破出场轨应产生卖出意图");
        assert_eq!(intents[0].side, Side::Sell);
        assert_eq!(intents[0].quantity, 1000);
    }

    #[test]
    fn granville_golden_cross_buy() {
        let mut h = SymbolHistory::new();
        // 205 根横盘在 12 元 → MA200 恒为 12、斜率为 0。
        // 当日昨收 11.8（均线下）→ 今收 12.3（均线上）= 金叉。
        h.insert("sh600000".into(), bars(205, 12.0, 0.0));
        let date = NaiveDate::from_ymd_opt(2025, 8, 1).unwrap();
        let ctx = ctx_with(&h, "sh600000", date, 12.3, 11.8);
        let intents = GranvilleStrategy::default().on_bar(&ctx, &BTreeMap::new());
        assert_eq!(intents.len(), 1, "金叉应产生买入意图");
        assert_eq!(intents[0].side, Side::Buy);
        assert_eq!(intents[0].source, "granville");
    }

    #[test]
    fn granville_death_cross_sell() {
        let mut h = SymbolHistory::new();
        // 同横盘构造：昨收 12.3（均线上）→ 今收 11.8（均线下）= 死叉。
        h.insert("sh600000".into(), bars(205, 12.0, 0.0));
        let date = NaiveDate::from_ymd_opt(2025, 8, 1).unwrap();
        let ctx = ctx_with(&h, "sh600000", date, 11.8, 12.3);
        let mut positions = BTreeMap::new();
        positions.insert(
            "sh600000".into(),
            PositionState {
                total_qty: 500,
                available_qty: 500,
                frozen_qty: 0,
                cost_basis: 12.0,
            },
        );
        let intents = GranvilleStrategy::default().on_bar(&ctx, &positions);
        assert_eq!(intents.len(), 1, "死叉应产生卖出意图");
        assert_eq!(intents[0].side, Side::Sell);
    }

    #[test]
    fn granville_insufficient_history_is_silent() {
        let mut h = SymbolHistory::new();
        h.insert("sh600000".into(), bars(100, 10.0, 0.02)); // < 205 根
        let date = NaiveDate::from_ymd_opt(2025, 4, 20).unwrap();
        let ctx = ctx_with(&h, "sh600000", date, 12.0, 11.0);
        let intents = GranvilleStrategy::default().on_bar(&ctx, &BTreeMap::new());
        assert!(intents.is_empty(), "MA200 样本不足不得伪造信号");
    }
}

// ============================================================
// P2 · 达瓦斯箱体
// ============================================================

/// 达瓦斯箱体策略。
///
/// 滚动 `box_n` 日（不含当日）形成箱体：最高收盘与最低收盘之差 ≥ `min_box_pct`
/// 才视为有效箱体（过窄箱体不参与，避免噪声突破）。收盘突破箱体上沿买入，
/// 收盘跌破箱体下沿（或入场后最近有效箱体下沿）卖出。
#[derive(Debug, Clone)]
pub struct DarvasStrategy {
    /// 箱体回看窗口（默认 20）
    pub box_n: usize,
    /// 最小箱体高度（占箱体下沿比例，默认 0.05）
    pub min_box_pct: f64,
}

impl Default for DarvasStrategy {
    fn default() -> Self {
        Self {
            box_n: 20,
            min_box_pct: 0.05,
        }
    }
}

impl DarvasStrategy {
    /// 计算有效箱体上下沿；箱体无效返回 None。
    fn box_bounds(&self, prior: &[HistoryBar]) -> Option<(f64, f64)> {
        let c = closes(prior);
        if c.len() < self.box_n {
            return None;
        }
        let hi = c[c.len() - self.box_n..]
            .iter()
            .cloned()
            .fold(None::<f64>, |acc, x| Some(acc.map_or(x, |m: f64| m.max(x))))?;
        let lo = c[c.len() - self.box_n..]
            .iter()
            .cloned()
            .fold(None::<f64>, |acc, x| Some(acc.map_or(x, |m: f64| m.min(x))))?;
        if lo <= 0.0 || (hi - lo) < lo * self.min_box_pct {
            return None;
        }
        Some((hi, lo))
    }
}

impl Strategy for DarvasStrategy {
    fn name(&self) -> &str {
        "达瓦斯（箱体突破）"
    }

    fn on_bar(
        &self,
        ctx: &StrategyContext,
        positions: &BTreeMap<String, PositionState>,
    ) -> Vec<OrderIntent> {
        let mut out = Vec::new();
        for (sym, q) in &ctx.quotes {
            if q.is_suspended {
                continue;
            }
            let prior = prior_bars(&ctx.history, sym, q.trade_date);
            let held = positions.get(sym).map(|p| p.total_qty).unwrap_or(0);

            if held > 0 {
                // 出场：跌破当前有效箱体下沿
                if let Some((_, lo)) = self.box_bounds(prior) {
                    if q.close < lo {
                        out.push(OrderIntent {
                            symbol: sym.clone(),
                            side: Side::Sell,
                            quantity: held,
                            limit_price: q.close,
                            stop_price: None,
                            source: "darvas".into(),
                        });
                    }
                }
            } else if let Some((hi, _)) = self.box_bounds(prior) {
                // 入场：收盘突破箱体上沿
                if q.close > hi {
                    let qty = lot_align(((ctx.initial_cash * 0.20) / q.close).floor() as i64);
                    if qty > 0 {
                        out.push(OrderIntent {
                            symbol: sym.clone(),
                            side: Side::Buy,
                            quantity: qty,
                            limit_price: q.close,
                            stop_price: Some(lo_of(prior).unwrap_or(q.close * 0.93)),
                            source: "darvas".into(),
                        });
                    }
                }
            }
        }
        out
    }
}

/// 箱体下沿（供止损价使用；样本不足回退 7% 止损价）。
fn lo_of(prior: &[HistoryBar]) -> Option<f64> {
    let c = closes(prior);
    let n = 20.min(c.len());
    if n == 0 {
        return None;
    }
    c[c.len() - n..]
        .iter()
        .cloned()
        .fold(None::<f64>, |acc, x| Some(acc.map_or(x, |m: f64| m.min(x))))
}

// ============================================================
// P2 · 埃尔德双滤网近似
// ============================================================

/// 埃尔德双滤网近似策略。
///
/// **诚实近似声明**：无小时线数据，完整三重滤网不可实现。
/// 本策略实现二重滤网：第一重用周线（由日线聚合）MA10 方向定趋势，
/// 第二重用日线 RSI(14) < 40 作回调买点。输出名称必须保留
/// 「双滤网近似」字样——不得声称完整三重滤网。
#[derive(Debug, Clone)]
pub struct ElderDualStrategy {
    /// 周线趋势均线（默认 10 周）
    pub week_ma_n: usize,
    /// 日线 RSI 窗口（默认 14）
    pub rsi_n: usize,
    /// 回调买点阈值（默认 40）
    pub rsi_buy_below: f64,
    /// 趋势破坏出场阈值（默认 70）
    pub rsi_exit_above: f64,
}

impl Default for ElderDualStrategy {
    fn default() -> Self {
        Self {
            week_ma_n: 10,
            rsi_n: 14,
            rsi_buy_below: 40.0,
            rsi_exit_above: 70.0,
        }
    }
}

/// 日线聚合周线：按 ISO 周分组，取每周最后一个交易日的收盘价。
///
/// **只保留完整周**（≥ 5 个交易日）——不完整周直接丢弃，不填 NaN。
/// 原因：NaN 会污染后续 `sma_series` 的末尾窗口，使周线趋势判定恒为 0，
/// 导致策略在不完整周（几乎每个回测末日都是）永久静默甚至误触发卖出。
pub fn weekly_closes(bars: &[HistoryBar]) -> Vec<f64> {
    use chrono::Datelike; // iso_week() 由该 trait 提供
    let mut out: Vec<f64> = Vec::new();
    let mut cur: Option<(i32, u32)> = None;
    let mut days: usize = 0;
    let mut week_close = 0.0;
    for b in bars {
        let key = (b.date.iso_week().year(), b.date.iso_week().week());
        match cur {
            Some(k) if k == key => {
                days += 1;
                week_close = b.close;
            }
            _ => {
                if cur.is_some() && days >= 5 {
                    out.push(week_close);
                }
                cur = Some(key);
                days = 1;
                week_close = b.close;
            }
        }
    }
    if cur.is_some() && days >= 5 {
        out.push(week_close);
    }
    out
}

impl ElderDualStrategy {
    /// 周线趋势方向：MA10 连续两根向上 → 1；向下 → -1；样本不足/NaN → 0。
    fn week_trend(&self, prior: &[HistoryBar]) -> i32 {
        let wc = weekly_closes(prior);
        if wc.len() < self.week_ma_n + 2 {
            return 0;
        }
        let ma = sma_series(&wc, self.week_ma_n);
        let now = ma[ma.len() - 1];
        let prev = ma[ma.len() - 2];
        if !now.is_finite() || !prev.is_finite() {
            return 0;
        }
        if now > prev {
            1
        } else if now < prev {
            -1
        } else {
            0
        }
    }

    fn rsi_now(&self, prior: &[HistoryBar]) -> Option<f64> {
        let c = closes(prior);
        if c.len() < self.rsi_n + 1 {
            return None;
        }
        Some(crate::factor::reference::rsi(&c, c.len(), self.rsi_n))
    }
}

impl Strategy for ElderDualStrategy {
    fn name(&self) -> &str {
        "埃尔德双滤网近似（周线+日线）"
    }

    fn on_bar(
        &self,
        ctx: &StrategyContext,
        positions: &BTreeMap<String, PositionState>,
    ) -> Vec<OrderIntent> {
        let mut out = Vec::new();
        for (sym, q) in &ctx.quotes {
            if q.is_suspended {
                continue;
            }
            let prior = prior_bars(&ctx.history, sym, q.trade_date);
            let trend = self.week_trend(prior);
            let held = positions.get(sym).map(|p| p.total_qty).unwrap_or(0);

            if held > 0 {
                // 出场：周线趋势破坏 或 日线 RSI 过热
                if trend <= 0 {
                    out.push(OrderIntent {
                        symbol: sym.clone(),
                        side: Side::Sell,
                        quantity: held,
                        limit_price: q.close,
                        stop_price: None,
                        source: "elder-dual".into(),
                    });
                    continue;
                }
                if let Some(r) = self.rsi_now(prior) {
                    if r > self.rsi_exit_above {
                        out.push(OrderIntent {
                            symbol: sym.clone(),
                            side: Side::Sell,
                            quantity: held,
                            limit_price: q.close,
                            stop_price: None,
                            source: "elder-dual".into(),
                        });
                    }
                }
            } else if trend > 0 {
                // 回调买点：周线向上 + 日线 RSI 超卖区
                if let Some(r) = self.rsi_now(prior) {
                    if r < self.rsi_buy_below {
                        let qty =
                            lot_align(((ctx.initial_cash * 0.20) / q.close).floor() as i64);
                        if qty > 0 {
                            out.push(OrderIntent {
                                symbol: sym.clone(),
                                side: Side::Buy,
                                quantity: qty,
                                limit_price: q.close,
                                stop_price: Some(q.close * 0.92),
                                source: "elder-dual".into(),
                            });
                        }
                    }
                }
            }
        }
        out
    }
}

// ============================================================
// P3 · CANSLIM 技术子集
// ============================================================

/// CANSLIM 技术子集策略。
///
/// 只实现 N（52 周新高附近）/ L（标的池相对强度前 20%）/ M（大盘方向）
/// 与 7% 止损。C / A / I 依赖财务数据源——**未实现**，由 CLI 对比报告登记。
#[derive(Debug, Clone)]
pub struct CanslimTechStrategy {
    /// N：距 52 周（250 交易日）最高收盘回撤不超过该比例（默认 0.05）
    pub near_high_pct: f64,
    /// L：相对强度排名进入标的池前 N% （默认 0.20）
    pub rs_top_pct: f64,
    /// L：排名回看窗口（默认 250 日涨幅）
    pub rs_window: usize,
    /// M：大盘均线窗口（默认 50 日）
    pub market_ma_n: usize,
    /// 欧奈尔 7% 止损比例
    pub stop_pct: f64,
}

impl Default for CanslimTechStrategy {
    fn default() -> Self {
        Self {
            near_high_pct: 0.05,
            rs_top_pct: 0.20,
            rs_window: 250,
            market_ma_n: 50,
            stop_pct: 0.07,
        }
    }
}

/// L 因子：各标的 `rs_window` 日涨幅在池内的排名分位（0~1，越大越强）。
///
/// 池 = `ctx.history` 中样本足够的标的。单标的池退化为分位 1.0（通过），
/// 排名信息缺失时诚实返回 None（不伪造）。
pub fn rs_percentiles(
    history: &SymbolHistory,
    as_of: NaiveDate,
    window: usize,
) -> BTreeMap<String, f64> {
    let mut gains: Vec<(String, f64)> = Vec::new();
    for (sym, _bars) in history {
        let prior = prior_bars(history, sym, as_of);
        let c = closes(prior);
        if c.len() < window + 1 || window == 0 || c[0] <= 0.0 {
            continue; // 样本不足的标的跳过（不填 0）
        }
        let g = c[c.len() - 1] / c[c.len() - 1 - window] - 1.0;
        if g.is_finite() {
            gains.push((sym.clone(), g));
        }
    }
    if gains.is_empty() {
        return BTreeMap::new();
    }
    gains.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let n = gains.len();
    let mut out = BTreeMap::new();
    for (i, (sym, _)) in gains.iter().enumerate() {
        out.insert(sym.clone(), (i + 1) as f64 / n as f64);
    }
    out
}

impl CanslimTechStrategy {
    /// M 因子：大盘方向。用标的池等权均值序列的 MA50 方向。
    /// （诚实降级：无独立指数数据时以池均值代替，报告须标注。）
    fn market_up(&self, history: &SymbolHistory, as_of: NaiveDate) -> Option<bool> {
        // 取池内样本最长标的的等权均值不可行（长度不一）——
        // 退化为逐日对齐的池均值：用所有标的各自收盘序列按日期对齐太重，
        // 这里用「样本最多标的」作为代理并注释说明（M 因子降级口径）。
        let mut best: Option<(&String, usize)> = None;
        for (sym, _bars) in history {
            let prior = prior_bars(history, sym, as_of);
            if best.map_or(true, |(_, l)| prior.len() > l) {
                best = Some((sym, prior.len()));
            }
        }
        let (sym, _) = best?;
        let prior = prior_bars(history, sym, as_of);
        let c = closes(prior);
        if c.len() < self.market_ma_n + 2 {
            return None;
        }
        let ma = sma_series(&c, self.market_ma_n);
        let now = ma[ma.len() - 1];
        let prev = ma[ma.len() - 2];
        if !now.is_finite() || !prev.is_finite() {
            return None;
        }
        Some(now > prev)
    }
}

impl Strategy for CanslimTechStrategy {
    fn name(&self) -> &str {
        "CANSLIM 技术子集（N/L/M/7% 止损）"
    }

    fn on_bar(
        &self,
        ctx: &StrategyContext,
        positions: &BTreeMap<String, PositionState>,
    ) -> Vec<OrderIntent> {
        let mut out = Vec::new();
        let rs = rs_percentiles(&ctx.history, ctx.trade_date, self.rs_window);
        let market_up = self.market_up(&ctx.history, ctx.trade_date);

        for (sym, q) in &ctx.quotes {
            if q.is_suspended {
                continue;
            }
            let prior = prior_bars(&ctx.history, sym, q.trade_date);
            let held = positions.get(sym).map(|p| p.total_qty).unwrap_or(0);
            let c = closes(prior);

            if held > 0 {
                // 7% 止损：收盘跌破买入成本 × (1 - stop_pct)
                // （成本取持仓均价 cost_basis / total_qty）
                let pos = &positions[sym];
                let avg_cost = if pos.total_qty > 0 {
                    pos.cost_basis / pos.total_qty as f64
                } else {
                    0.0
                };
                if avg_cost > 0.0 && q.close < avg_cost * (1.0 - self.stop_pct) {
                    out.push(OrderIntent {
                        symbol: sym.clone(),
                        side: Side::Sell,
                        quantity: held,
                        limit_price: q.close,
                        stop_price: None,
                        source: "canslim-tech".into(),
                    });
                    continue;
                }
                // N 失效出场：距 52 周高点回撤超过 15%
                if let Some(dd) = drawdown_from_high(&c, 250) {
                    if dd > 0.15 {
                        out.push(OrderIntent {
                            symbol: sym.clone(),
                            side: Side::Sell,
                            quantity: held,
                            limit_price: q.close,
                            stop_price: None,
                            source: "canslim-tech".into(),
                        });
                    }
                }
            } else {
                // M：大盘向上（降级口径 None 时观望）
                if market_up != Some(true) {
                    continue;
                }
                // N：距 52 周新高 ≤ 5%
                let Some(dd) = drawdown_from_high(&c, 250) else {
                    continue;
                };
                if dd > self.near_high_pct {
                    continue;
                }
                // L：相对强度进入池内前 20%
                let Some(pct) = rs.get(sym) else {
                    continue;
                };
                if *pct < 1.0 - self.rs_top_pct {
                    continue;
                }
                let qty = lot_align(((ctx.initial_cash * 0.20) / q.close).floor() as i64);
                if qty > 0 {
                    out.push(OrderIntent {
                        symbol: sym.clone(),
                        side: Side::Buy,
                        quantity: qty,
                        limit_price: q.close,
                        stop_price: Some(q.close * (1.0 - self.stop_pct)),
                        source: "canslim-tech".into(),
                    });
                }
            }
        }
        out
    }
}
