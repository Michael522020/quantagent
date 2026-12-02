//! 模拟盘。
//!
//! 纪律（D-6）：**撮合与费用复用回测的同一实现**，不写两套逻辑——
//! 两套逻辑漂移是量化工具最常见的失效模式（回测好、模拟差）。
//!
//! 关键约束：
//!   - 所有下单**必须**过八类风控闸门
//!   - 账本余额守恒（V-1）
//!   - T+1 可用/冻结分区

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::backtest::cost::{FeeBreakdown, FeeModel};
use crate::backtest::engine::{Order, OrderStatus, Side};
use crate::backtest::rules::{Board, PositionState, QuoteSnapshot, RuleEngine, RuleVerdict};
use crate::risk::{GateVerdict, RiskContext, RiskEngine, RiskIntent, RiskLimits};

/// 模拟盘配置。
#[derive(Debug, Clone)]
pub struct PaperConfig {
    /// 初始资金
    pub initial_cash: f64,
    /// 风控阈值
    pub risk_limits: RiskLimits,
    /// 费用模型
    pub fee: FeeModel,
}

impl Default for PaperConfig {
    fn default() -> Self {
        PaperConfig {
            initial_cash: 1_000_000.0,
            risk_limits: RiskLimits::default(),
            fee: FeeModel::default(),
        }
    }
}

/// 账本条目。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub entry_id: String,
    pub occurred_at: String,
    pub kind: String,
    pub symbol: String,
    pub side: String,
    pub quantity: i64,
    pub price: f64,
    pub amount: f64,
    pub fee: f64,
    pub cash_after: f64,
    pub realized_pnl: f64,
    pub note: Option<String>,
}

/// 账本。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ledger {
    pub run_id: String,
    pub cash: f64,
    pub initial_cash: f64,
    /// 各标的持仓
    pub positions: BTreeMap<String, PositionState>,
    /// 逐笔流水
    pub entries: Vec<LedgerEntry>,
    /// 每日净值
    pub equity_curve: Vec<(NaiveDate, f64)>,
    /// 已实现盈亏累计
    pub realized_pnl: f64,
}

impl Ledger {
    /// 总资产（现金 + 持仓市值）。
    pub fn total_equity(&self, quotes: &BTreeMap<String, QuoteSnapshot>) -> f64 {
        let market_value: f64 = self
            .positions
            .iter()
            .filter(|(_, p)| p.total_qty > 0)
            .map(|(sym, p)| {
                quotes
                    .get(sym)
                    .map(|q| q.close * p.total_qty as f64)
                    .unwrap_or(0.0)
            })
            .sum();
        self.cash + market_value
    }

    /// 持仓市值合计。
    pub fn position_value(&self, quotes: &BTreeMap<String, QuoteSnapshot>) -> f64 {
        self.positions
            .iter()
            .filter(|(_, p)| p.total_qty > 0)
            .map(|(sym, p)| {
                quotes
                    .get(sym)
                    .map(|q| q.close * p.total_qty as f64)
                    .unwrap_or(0.0)
            })
            .sum()
    }

    /// 余额守恒校验（V-1）。
    ///
    /// 恒等式：`现金 + 持仓成本调整 = 初始资金 + 累计已实现盈亏`
    /// 即：卖出的盈亏必须体现在现金里，买入不能凭空改变总资产（只扣费用）。
    pub fn verify_conservation(&self) -> Result<(), String> {
        let expected = self.initial_cash + self.realized_pnl;
        // 现金允许有浮盈（卖出已实现），但不应偏离超过费用累计
        let fee_total: f64 = self.entries.iter().map(|e| e.fee).sum();
        let diff = (self.cash - expected).abs();
        // 允许的偏差 = 累计费用（费用是现金的实际减少）
        if diff > fee_total + 0.01 {
            return Err(format!(
                "账本不守恒：现金 {:.2}，期望 {:.2}（初始 {:.2} + 已实现盈亏 {:.2}），偏差 {:.2} > 累计费用 {:.2}",
                self.cash, expected, self.initial_cash, self.realized_pnl, diff, fee_total
            ));
        }
        Ok(())
    }
}

/// 模拟盘引擎。
pub struct PaperEngine {
    config: PaperConfig,
    risk: RiskEngine,
    ledger: Ledger,
    orders: Vec<Order>,
    /// 今日已成交笔数
    trades_today: u32,
    /// 序号
    order_seq: usize,
    fill_seq: usize,
    entry_seq: usize,
    /// 最后结算日
    last_date: Option<NaiveDate>,
    /// 当前月（年, 月）——月度熔断跟踪（T-55.6）
    cur_month: Option<(i32, u32)>,
    /// 当月起始权益（≤ 0 表示尚未观测到权益）
    month_start_equity: f64,
    /// 最近一次权益快照
    last_equity: f64,
}

impl PaperEngine {
    /// 创建引擎。风控配置不合法则**创建失败**（fail-closed）。
    pub fn new(run_id: impl Into<String>, config: PaperConfig) -> Result<Self, String> {
        let risk = RiskEngine::new(config.risk_limits.clone())
            .map_err(|e| format!("风控配置不合法：{e}"))?;
        let ledger = Ledger {
            run_id: run_id.into(),
            cash: config.initial_cash,
            initial_cash: config.initial_cash,
            positions: BTreeMap::new(),
            entries: Vec::new(),
            equity_curve: Vec::new(),
            realized_pnl: 0.0,
        };
        Ok(PaperEngine {
            config,
            risk,
            ledger,
            orders: Vec::new(),
            trades_today: 0,
            order_seq: 0,
            fill_seq: 0,
            entry_seq: 0,
            last_date: None,
            cur_month: None,
            month_start_equity: 0.0,
            last_equity: 0.0,
        })
    }

    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    pub fn orders(&self) -> &[Order] {
        &self.orders
    }

    /// 跨日结算：T+1 解禁 + 记录净值。
    pub fn on_new_day(
        &mut self,
        date: NaiveDate,
        quotes: &BTreeMap<String, QuoteSnapshot>,
    ) {
        if self.last_date.is_some() {
            for pos in self.ledger.positions.values_mut() {
                pos.settle_next_day();
            }
            self.trades_today = 0;
        }
        self.last_date = Some(date);

        let equity = self.ledger.total_equity(quotes);

        // 月度熔断跟踪（T-55.6）：跨月时以上一交易日权益为当月起点
        let mk = (date.year(), date.month());
        if self.cur_month != Some(mk) {
            self.cur_month = Some(mk);
            self.month_start_equity = if self.last_equity > 0.0 {
                self.last_equity
            } else {
                equity
            };
        }
        self.last_equity = equity;
        self.ledger.equity_curve.push((date, equity));
    }

    /// 提交一笔委托意图。
    ///
    /// 流程：**风控闸门 → 规则校验 → 撮合 → 账本更新**。
    /// 任一环节拒绝都返回 `Rejected` 订单并留痕。
    pub fn submit(
        &mut self,
        date: NaiveDate,
        symbol: &str,
        side: Side,
        quantity: i64,
        limit_price: f64,
        quotes: &BTreeMap<String, QuoteSnapshot>,
    ) -> Order {
        self.order_seq += 1;
        let order_id = format!("{}_p{:06}", self.ledger.run_id, self.order_seq);

        let Some(quote) = quotes.get(symbol) else {
            return self.reject(order_id, symbol, side, quantity, limit_price, date, "无行情数据");
        };

        // ---------- 1. 风控闸门（唯一入口，不可绕过）----------
        let risk_intent = RiskIntent {
            symbol: symbol.to_string(),
            side: side.label().to_string(),
            price: limit_price,
            quantity,
            current_position_value: self
                .ledger
                .positions
                .get(symbol)
                .map(|p| p.ledger_market_value(quote))
                .unwrap_or(0.0),
            total_position_value: self.ledger.position_value(quotes),
            total_equity: self.ledger.total_equity(quotes),
            trades_today: self.trades_today,
            is_suspended: quote.is_suspended,
            is_st: quote.is_st,
            price_ceiling: quote.ceiling(),
            price_floor: quote.floor(),
            sellable_qty: self
                .ledger
                .positions
                .get(symbol)
                .map(|p| p.available_qty)
                .unwrap_or(0),
            submitted_at_ms: 0,                stop_price: None,
        };

        let risk_ctx = RiskContext {
            limits: self.config.risk_limits.clone(),
            recent_order_count: 0,
            orders_today: self.trades_today,
            trades_today: self.trades_today,
            window_start_ms: 0,
            month_pnl: self.last_equity - self.month_start_equity,
            month_start_equity: self.month_start_equity,
        };

        let mut final_qty = quantity;
        // 记录风控裁剪后的数量：整百对齐为 0 时要说明是风控拦的（可追溯）
        let mut risk_trimmed: Option<i64> = None;
        match self.risk.evaluate(&risk_intent, &risk_ctx) {
            GateVerdict::Reject { rule, reason } => {
                return self.reject(
                    order_id,
                    symbol,
                    side,
                    quantity,
                    limit_price,
                    date,
                    &format!("风控[{rule}]拒绝：{reason}"),
                );
            }
            GateVerdict::Trim { after, rule, .. } => {
                final_qty = after as i64;
                risk_trimmed = Some(final_qty);
                if final_qty <= 0 {
                    return self.reject(
                        order_id,
                        symbol,
                        side,
                        quantity,
                        limit_price,
                        date,
                        &format!("风控[{rule}]裁剪后数量为 0"),
                    );
                }
            }
            GateVerdict::Pass => {}
        }

        // ---------- 2. A 股交易规则（复用回测实现）----------
        let sellable = self
            .ledger
            .positions
            .get(symbol)
            .map(|p| p.available_qty)
            .unwrap_or(0);
        let qty_verdict = RuleEngine::check_quantity(symbol, final_qty, side.is_buy(), sellable);
        final_qty = match qty_verdict {
            RuleVerdict::Pass => final_qty,
            RuleVerdict::Trim { adjusted, .. } => {
                let aligned = adjusted.min(final_qty);
                if aligned <= 0 {
                    let reason = match risk_trimmed {
                        Some(n) => format!("风控裁剪至 {n} 股后整百对齐为 0"),
                        None => "整百对齐后数量为 0".to_string(),
                    };
                    return self.reject(
                        order_id,
                        symbol,
                        side,
                        quantity,
                        limit_price,
                        date,
                        &reason,
                    );
                }
                aligned
            }
            RuleVerdict::Reject(reason) => {
                return self.reject(order_id, symbol, side, quantity, limit_price, date, &reason);
            }
        };

        let price_verdict =
            RuleEngine::check_price(quote, side.is_buy(), limit_price, self.config.cage_pct());
        if let RuleVerdict::Reject(reason) = price_verdict {
            return self.reject(order_id, symbol, side, quantity, limit_price, date, &reason);
        }

        // ---------- 3. 撮合（复用回测的成交价规则）----------
        let Some(fill_price) = crate::backtest::rules::match_price(quote, side.is_buy(), limit_price)
        else {
            return self.reject(
                order_id,
                symbol,
                side,
                quantity,
                limit_price,
                date,
                "无流动性（一字板或价格未触及）",
            );
        };

        // ---------- 4. 资金校验与账本更新 ----------
        let fee = self.config.fee.compute(fill_price, final_qty, side.is_buy());

        if side.is_buy() {
            let cost = fill_price * final_qty as f64 + fee.total();
            if cost > self.ledger.cash {
                let affordable = ((self.ledger.cash - fee.total()) / fill_price).floor() as i64;
                let allowed = match Board::of(symbol) {
                    Board::MainBoard | Board::ChiNext => (affordable / 100) * 100,
                    _ => affordable,
                };
                if allowed <= 0 {
                    return self.reject(
                        order_id,
                        symbol,
                        side,
                        quantity,
                        limit_price,
                        date,
                        "可用资金不足",
                    );
                }
                let fee2 = self.config.fee.compute(fill_price, allowed, true);
                self.apply_buy(symbol, fill_price, allowed, fee2, date, &order_id);
                self.trades_today += 1;
                let order = Order {
                    order_id,
                    symbol: symbol.to_string(),
                    side,
                    limit_price,
                    quantity,
                    filled_quantity: allowed,
                    status: OrderStatus::PartialFilled,
                    source: "paper".into(),
                    created_date: date,
                    reason: Some("按可用资金裁剪".into()),
                };
                self.orders.push(order.clone());
                return order;
            }

            // 单票仓位上限
            let pos_value = self
                .ledger
                .positions
                .get(symbol)
                .map(|p| p.ledger_market_value(quote))
                .unwrap_or(0.0);
            let max_value =
                self.ledger.total_equity(quotes) * self.config.risk_limits.single_position_max;
            if pos_value + fill_price * final_qty as f64 > max_value {
                let max_qty = ((max_value - pos_value) / fill_price).floor() as i64;
                let allowed = match Board::of(symbol) {
                    Board::MainBoard | Board::ChiNext => (max_qty / 100) * 100,
                    _ => max_qty,
                };
                if allowed <= 0 {
                    return self.reject(
                        order_id,
                        symbol,
                        side,
                        quantity,
                        limit_price,
                        date,
                        "已达单票仓位上限",
                    );
                }
                let fee2 = self.config.fee.compute(fill_price, allowed, true);
                self.apply_buy(symbol, fill_price, allowed, fee2, date, &order_id);
                self.trades_today += 1;
                let order = Order {
                    order_id,
                    symbol: symbol.to_string(),
                    side,
                    limit_price,
                    quantity,
                    filled_quantity: allowed,
                    status: OrderStatus::PartialFilled,
                    source: "paper".into(),
                    created_date: date,
                    reason: Some("按单票仓位上限裁剪".into()),
                };
                self.orders.push(order.clone());
                return order;
            }

            self.apply_buy(symbol, fill_price, final_qty, fee, date, &order_id);
            self.trades_today += 1;
            // 风控裁剪过的订单必须标记 PartialFilled 并留痕——否则审计看不出
            // 「委托 1000 股、只成交 500 股」是谁裁的
            let (status, reason) = if let Some(n) = risk_trimmed {
                (OrderStatus::PartialFilled, Some(format!("风控裁剪至 {n} 股")))
            } else {
                (OrderStatus::Filled, None)
            };
            let order = Order {
                order_id,
                symbol: symbol.to_string(),
                side,
                limit_price,
                quantity,
                filled_quantity: final_qty,
                status,
                source: "paper".into(),
                created_date: date,
                reason,
            };
            self.orders.push(order.clone());
            order
        } else {
            // 卖出
            let pos = self.ledger.positions.get(symbol);
            let available = pos.map(|p| p.available_qty).unwrap_or(0);
            if final_qty > available {
                return self.reject(
                    order_id,
                    symbol,
                    side,
                    quantity,
                    limit_price,
                    date,
                    &format!("T+1 约束：可卖 {available} < 卖出 {final_qty}"),
                );
            }

            let avg_cost = pos.map(|p| p.avg_cost()).unwrap_or(fill_price);
            let pnl = (fill_price - avg_cost) * final_qty as f64 - fee.total();
            self.ledger.realized_pnl += pnl;
            self.ledger.cash += fill_price * final_qty as f64 - fee.total();

            if let Some(p) = self.ledger.positions.get_mut(symbol) {
                p.cost_basis -= avg_cost * final_qty as f64;
                let _ = p.apply_sell(final_qty);
            }
            self.push_entry(
                date,
                "卖出",
                symbol,
                side,
                final_qty,
                fill_price,
                fee,
                pnl,
                Some(order_id.clone()),
            );
            self.fill_seq += 1;
            self.trades_today += 1;

            let order = Order {
                order_id,
                symbol: symbol.to_string(),
                side,
                limit_price,
                quantity,
                filled_quantity: final_qty,
                status: OrderStatus::Filled,
                source: "paper".into(),
                created_date: date,
                reason: None,
            };
            self.orders.push(order.clone());
            order
        }
    }

    /// 记录买入。
    fn apply_buy(
        &mut self,
        symbol: &str,
        price: f64,
        qty: i64,
        fee: FeeBreakdown,
        date: NaiveDate,
        order_id: &str,
    ) {
        let amount = price * qty as f64;
        self.ledger.cash -= amount + fee.total();
        let pos = self
            .ledger
            .positions
            .entry(symbol.to_string())
            .or_insert_with(PositionState::new);
        pos.apply_buy(qty, amount + fee.total());
        self.push_entry(
            date,
            "买入",
            symbol,
            Side::Buy,
            qty,
            price,
            fee,
            0.0,
            Some(order_id.to_string()),
        );
        self.fill_seq += 1;
    }

    /// 记录一条流水。
    fn push_entry(
        &mut self,
        date: NaiveDate,
        kind: &str,
        symbol: &str,
        side: Side,
        qty: i64,
        price: f64,
        fee: FeeBreakdown,
        realized_pnl: f64,
        note: Option<String>,
    ) {
        self.entry_seq += 1;
        self.ledger.entries.push(LedgerEntry {
            entry_id: format!("{}_e{:06}", self.ledger.run_id, self.entry_seq),
            occurred_at: date.format("%Y-%m-%dT15:00:00+08:00").to_string(),
            kind: kind.to_string(),
            symbol: symbol.to_string(),
            side: side.label().to_string(),
            quantity: qty,
            price,
            amount: price * qty as f64,
            fee: fee.total(),
            cash_after: self.ledger.cash,
            realized_pnl,
            note,
        });
    }

    /// 记录一笔被拒订单。
    fn reject(
        &mut self,
        order_id: String,
        symbol: &str,
        side: Side,
        quantity: i64,
        limit_price: f64,
        date: NaiveDate,
        reason: &str,
    ) -> Order {
        let order = Order {
            order_id,
            symbol: symbol.to_string(),
            side,
            limit_price,
            quantity,
            filled_quantity: 0,
            status: OrderStatus::Rejected,
            source: "paper".into(),
            created_date: date,
            reason: Some(reason.to_string()),
        };
        self.orders.push(order.clone());
        order
    }
}

impl PaperConfig {
    /// 价格笼子偏离比例（%）。
    fn cage_pct(&self) -> f64 {
        // 主板/创业板 ±2%，北交所 ±5%（`PRD.md` §19.12）
        2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn quote(symbol: &str, date: &str, close: f64) -> QuoteSnapshot {
        QuoteSnapshot {
            symbol: symbol.into(),
            trade_date: d(date),
            open: close,
            high: close * 1.01,
            low: close * 0.99,
            close,
            prev_close: close,
            volume: 1_000_000.0,
            price_ceiling: None,
            price_floor: None,
            is_suspended: false,
            is_st: false,
        }
    }

    fn quotes(symbol: &str, date: &str, close: f64) -> BTreeMap<String, QuoteSnapshot> {
        let mut m = BTreeMap::new();
        m.insert(symbol.to_string(), quote(symbol, date, close));
        m
    }

    fn engine() -> PaperEngine {
        // 用真实默认风控（单笔 5 万 / 单票 20%），不做宽限覆盖
        PaperEngine::new("test", PaperConfig::default()).unwrap()
    }

    #[test]
    fn buy_then_sell_updates_ledger() {
        let mut e = engine();
        let q = quotes("sh600519", "2026-01-05", 100.0);

        e.on_new_day(d("2026-01-05"), &q);
        let order = e.submit(d("2026-01-05"), "sh600519", Side::Buy, 100, 100.0, &q);
        assert_eq!(order.status, OrderStatus::Filled);
        assert_eq!(e.ledger().cash, 1_000_000.0 - 10_000.0 - fee_of(100.0, 100, true));
        assert_eq!(e.ledger().positions["sh600519"].total_qty, 100);
        assert_eq!(e.ledger().positions["sh600519"].available_qty, 0, "当日买入不可卖");

        // 次日解禁后可卖
        e.on_new_day(d("2026-01-06"), &q);
        assert_eq!(e.ledger().positions["sh600519"].available_qty, 100);

        let order = e.submit(d("2026-01-06"), "sh600519", Side::Sell, 100, 100.0, &q);
        assert_eq!(order.status, OrderStatus::Filled);
        assert_eq!(e.ledger().positions["sh600519"].total_qty, 0);
        assert!(e.ledger().realized_pnl < 0.0, "含费用的卖出应为负盈亏");
    }

    fn fee_of(price: f64, qty: i64, is_buy: bool) -> f64 {
        FeeModel::default().compute(price, qty, is_buy).total()
    }

    #[test]
    fn t_plus_one_blocks_same_day_sell() {
        let mut e = engine();
        let q = quotes("sh600519", "2026-01-05", 100.0);
        e.on_new_day(d("2026-01-05"), &q);
        e.submit(d("2026-01-05"), "sh600519", Side::Buy, 100, 100.0, &q);

        let order = e.submit(d("2026-01-05"), "sh600519", Side::Sell, 100, 100.0, &q);
        assert_eq!(order.status, OrderStatus::Rejected);
        assert!(order.reason.unwrap().contains("T+1"));
    }

    #[test]
    fn risk_rejects_oversized_order() {
        let mut e = engine();
        // 默认单笔上限 5 万；1000 元 × 1000 股 = 100 万 → 裁到 50 股 → 整百对齐为 0 → 拒绝
        let q = quotes("sh600519", "2026-01-05", 1000.0);
        e.on_new_day(d("2026-01-05"), &q);
        let order = e.submit(d("2026-01-05"), "sh600519", Side::Buy, 1000, 1000.0, &q);
        assert_eq!(order.status, OrderStatus::Rejected);
        assert!(order.reason.unwrap().contains("风控"), "拒绝原因须可追溯至风控");
    }

    #[test]
    fn risk_trims_to_single_order_limit() {
        let mut e = engine();
        let q = quotes("sh600519", "2026-01-05", 100.0);
        e.on_new_day(d("2026-01-05"), &q);
        // 单笔上限 5 万 → 500 股
        let order = e.submit(d("2026-01-05"), "sh600519", Side::Buy, 1000, 100.0, &q);
        assert_eq!(order.status, OrderStatus::PartialFilled);
        assert_eq!(order.filled_quantity, 500);
    }

    #[test]
    fn suspended_symbol_cannot_trade() {
        let mut e = engine();
        let mut q = quotes("sh600519", "2026-01-05", 100.0);
        q.get_mut("sh600519").unwrap().is_suspended = true;
        e.on_new_day(d("2026-01-05"), &q);
        let order = e.submit(d("2026-01-05"), "sh600519", Side::Buy, 100, 100.0, &q);
        assert_eq!(order.status, OrderStatus::Rejected);
    }

    #[test]
    fn ledger_conservation_holds() {
        let mut e = engine();
        let q = quotes("sh600519", "2026-01-05", 100.0);
        e.on_new_day(d("2026-01-05"), &q);
        e.submit(d("2026-01-05"), "sh600519", Side::Buy, 100, 100.0, &q);
        e.on_new_day(d("2026-01-06"), &q);
        // 卖出价须在当日价格区间内（quote.high=101），否则限价单不成交
        e.submit(d("2026-01-06"), "sh600519", Side::Sell, 100, 100.0, &q);
        e.ledger().verify_conservation().expect("账本应守恒");
    }

    #[test]
    fn insufficient_cash_is_rejected() {
        let mut cfg = PaperConfig::default();
        cfg.initial_cash = 1000.0;
        cfg.risk_limits.max_amount_per_order = 1_000_000.0;
        // 单票仓位上限硬顶 = 0.5，小资金(1000)时风控会先裁 →  ORDER 拒绝
        // 这里验证的是「资金不足也绝不透支」——无论被风控还是资金校验拦下
        let mut e = PaperEngine::new("t", cfg).unwrap();
        let q = quotes("sh600519", "2026-01-05", 100.0);
        e.on_new_day(d("2026-01-05"), &q);
        let order = e.submit(d("2026-01-05"), "sh600519", Side::Buy, 100, 100.0, &q);
        assert_eq!(order.status, OrderStatus::Rejected);
        // 订单不得产生任何流水（没花钱）
        assert!(e.ledger().entries.is_empty(), "拒绝的订单不得写入账本");
    }

    #[test]
    fn risk_hard_cap_cannot_be_relaxed() {
        // fail-closed：即使配置想放宽到 1.0（满仓单票），也必须创建失败
        let mut cfg = PaperConfig::default();
        cfg.risk_limits.single_position_max = 1.0;
        assert!(PaperEngine::new("t", cfg).is_err(), "超过硬顶必须创建失败，不得静默降级");
    }

    #[test]
    fn equity_curve_records_daily() {
        let mut e = engine();
        let q = quotes("sh600519", "2026-01-05", 100.0);
        e.on_new_day(d("2026-01-05"), &q);
        e.on_new_day(d("2026-01-06"), &q);
        assert_eq!(e.ledger().equity_curve.len(), 2);
    }
}
