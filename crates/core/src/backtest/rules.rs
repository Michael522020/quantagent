//! A 股交易规则引擎。
//!
//! 六类规则（`PRD.md` FR-3.3）：
//!   FR-3.3.1 T+1：当日买入当日不可卖
//!   FR-3.3.2 涨跌停：委托价须在涨跌停区间内
//!   FR-3.3.3 申报数量：主板 100 股整百；科创板 ≥200 股、超出部分 1 股递增；北交所 ≥100 股、1 股递增；卖出零股一次性
//!   FR-3.3.4 复权：默认前复权
//!   FR-3.3.5 停牌：不撮合，委托顺延
//!   FR-3.3.6 价格笼子与单笔上限
//!
//! **重要**：涨跌停比例以行情返回的 `price_ceiling` / `price_floor` 为准，
//! 本模块的比例常量仅作兜底（FR-3.3.2.1）。

use chrono::NaiveDate;

/// 交易规则判定结果。
#[derive(Debug, Clone, PartialEq)]
pub enum RuleVerdict {
    /// 通过
    Pass,
    /// 拒绝（附原因）
    Reject(String),
    /// 需要裁剪（如数量向下取整）
    Trim { reason: String, adjusted: i64 },
}

/// 板块类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Board {
    MainBoard,
    ChiNext,
    StarMarket,
    Bse,
}

impl Board {
    /// 判定板块。
    pub fn of(symbol: &str) -> Board {
        let s = symbol.to_lowercase();
        let code = s
            .trim_start_matches("sh")
            .trim_start_matches("sz")
            .trim_start_matches("bj")
            .trim_end_matches(".sh")
            .trim_end_matches(".sz")
            .trim_end_matches(".bj");

        if s.starts_with("bj") {
            return Board::Bse;
        }
        if code.starts_with("688") || code.starts_with("689") {
            return Board::StarMarket;
        }
        if code.starts_with("300") || code.starts_with("301") {
            return Board::ChiNext;
        }
        Board::MainBoard
    }

    /// 兜底涨跌停比例（%）。
    pub fn limit_pct(&self, is_st: bool) -> f64 {
        match self {
            Board::ChiNext | Board::StarMarket => 20.0,
            Board::Bse => 30.0,
            Board::MainBoard => {
                if is_st {
                    5.0
                } else {
                    10.0
                }
            }
        }
    }
}

/// 单个标的某日的行情快照（用于规则判定）。
#[derive(Debug, Clone)]
pub struct QuoteSnapshot {
    pub symbol: String,
    pub trade_date: NaiveDate,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub prev_close: f64,
    pub volume: f64,
    /// 涨停价（上游返回，优先使用）
    pub price_ceiling: Option<f64>,
    /// 跌停价（上游返回，优先使用）
    pub price_floor: Option<f64>,
    /// 是否停牌
    pub is_suspended: bool,
    /// 是否 ST
    pub is_st: bool,
}

impl QuoteSnapshot {
    /// 涨停价：优先用上游值，否则按比例计算。
    pub fn ceiling(&self) -> f64 {
        self.price_ceiling.unwrap_or_else(|| {
            let pct = Board::of(&self.symbol).limit_pct(self.is_st) / 100.0;
            (self.prev_close * (1.0 + pct) * 100.0).round() / 100.0
        })
    }

    /// 跌停价：优先用上游值，否则按比例计算。
    pub fn floor(&self) -> f64 {
        self.price_floor.unwrap_or_else(|| {
            let pct = Board::of(&self.symbol).limit_pct(self.is_st) / 100.0;
            (self.prev_close * (1.0 - pct) * 100.0).round() / 100.0
        })
    }

    /// 是否一字板（开盘即封板，全天无流动性）。
    pub fn is_one_word_limit(&self) -> bool {
        (self.high == self.low) && (self.close == self.ceiling() || self.close == self.floor())
    }
}

/// 规则引擎。
pub struct RuleEngine;

impl RuleEngine {
    /// 涨跌停与价格笼子校验（FR-3.3.2 / FR-3.3.6）。
    ///
    /// 价格笼子：科创板/创业板的委托价须在 ±2% 范围内（以昨收或最新价为准）；
    /// 这里采用通用规则：委托价不得超出涨跌停价，且单笔价格偏离最新价超过
    /// `cage_pct` 时拒绝。
    pub fn check_price(
        quote: &QuoteSnapshot,
        side_is_buy: bool,
        limit_price: f64,
        cage_pct: f64,
    ) -> RuleVerdict {
        if quote.is_suspended {
            return RuleVerdict::Reject("标的停牌，不可交易".into());
        }

        let ceiling = quote.ceiling();
        let floor = quote.floor();

        if limit_price > ceiling + 1e-9 {
            return RuleVerdict::Reject(format!(
                "委托价 {limit_price:.2} 高于涨停价 {ceiling:.2}"
            ));
        }
        if limit_price < floor - 1e-9 {
            return RuleVerdict::Reject(format!(
                "委托价 {limit_price:.2} 低于跌停价 {floor:.2}"
            ));
        }

        // 价格笼子：偏离最新价超过阈值则拒绝
        if cage_pct > 0.0 {
            let base = if side_is_buy { quote.high } else { quote.low };
            let max_dev = base * cage_pct / 100.0;
            if (limit_price - base).abs() > max_dev + 1e-9 {
                return RuleVerdict::Reject(format!(
                    "委托价 {limit_price:.2} 偏离最新价 {base:.2} 超过 {cage_pct:.1}% 价格笼子"
                ));
            }
        }

        RuleVerdict::Pass
    }

    /// 申报数量校验（FR-3.3.3）。
    ///
    /// - 主板/创业板：买入须为 100 股整百递增
    /// - 科创板：买入不小于 200 股，超出部分以 1 股递增
    /// - 北交所：买入不小于 100 股，以 1 股递增
    /// - 卖出：零股须一次性申报卖出（允许任意数量，但必须把全部零股一次卖完）
    pub fn check_quantity(
        symbol: &str,
        quantity: i64,
        is_buy: bool,
        sellable_qty: i64,
    ) -> RuleVerdict {
        if quantity <= 0 {
            return RuleVerdict::Reject("委托数量必须为正".into());
        }

        if !is_buy {
            // 卖出：可卖数量校验（零股必须一次性卖完）
            if quantity > sellable_qty {
                return RuleVerdict::Reject(format!(
                    "卖出数量 {quantity} 超过可卖数量 {sellable_qty}"
                ));
            }
            // 零股规则：若持有零股，须一次性全部卖出
            let odd = sellable_qty % 100;
            if odd != 0 && quantity != sellable_qty {
                return RuleVerdict::Reject(format!(
                    "存在零股 {odd} 股，须一次性全部卖出（可卖 {sellable_qty}）"
                ));
            }
            return RuleVerdict::Pass;
        }

        match Board::of(symbol) {
            Board::MainBoard | Board::ChiNext => {
                if quantity % 100 != 0 {
                    RuleVerdict::Trim {
                        reason: "主板/创业板买入须为 100 股整百递增".into(),
                        adjusted: quantity / 100 * 100,
                    }
                } else if quantity < 100 {
                    RuleVerdict::Reject("买入数量不足 100 股".into())
                } else {
                    RuleVerdict::Pass
                }
            }
            Board::StarMarket => {
                if quantity < 200 {
                    RuleVerdict::Reject("科创板买入不小于 200 股".into())
                } else {
                    // 超出 200 股的部分以 1 股递增（即任意数量都合法）
                    RuleVerdict::Pass
                }
            }
            Board::Bse => {
                if quantity < 100 {
                    RuleVerdict::Reject("北交所买入不小于 100 股".into())
                } else {
                    RuleVerdict::Pass
                }
            }
        }
    }

    /// 单笔申报数量上限（FR-3.3.6）：100 万股。
    pub fn check_max_quantity(quantity: i64) -> RuleVerdict {
        const MAX_SINGLE_ORDER: i64 = 1_000_000;
        if quantity > MAX_SINGLE_ORDER {
            RuleVerdict::Trim {
                reason: format!("超过单笔上限 {MAX_SINGLE_ORDER} 股"),
                adjusted: MAX_SINGLE_ORDER,
            }
        } else {
            RuleVerdict::Pass
        }
    }
}

/// 持仓状态（用于 T+1 判定与成本核算）。
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct PositionState {
    /// 总持仓
    pub total_qty: i64,
    /// 可用（T+1 已解禁）
    pub available_qty: i64,
    /// 当日买入（冻结中）
    pub frozen_qty: i64,
    /// 持仓总成本（买入金额累计，卖出时按比例扣减）
    pub cost_basis: f64,
}

impl PositionState {
    /// 新建持仓。
    pub fn new() -> Self {
        Self::default()
    }

    /// 买入后更新：当日买入部分进入冻结。
    ///
    /// `cost` 为本次买入金额（含买入费用），累加到成本基准。
    pub fn apply_buy(&mut self, qty: i64, cost: f64) {
        self.total_qty += qty;
        self.frozen_qty += qty;
        self.cost_basis += cost;
    }

    /// 平均持仓成本（每股）。
    pub fn avg_cost(&self) -> f64 {
        if self.total_qty > 0 {
            self.cost_basis / self.total_qty as f64
        } else {
            0.0
        }
    }

    /// 卖出后更新：只允许卖可用部分。
    pub fn apply_sell(&mut self, qty: i64) -> Result<(), String> {
        if qty > self.available_qty {
            return Err(format!(
                "T+1 约束：可卖 {available} < 卖出 {qty}",
                available = self.available_qty,
                qty = qty
            ));
        }
        self.total_qty -= qty;
        self.available_qty -= qty;
        Ok(())
    }

    /// 按给定报价计算持仓市值。
    pub fn ledger_market_value(&self, quote: &QuoteSnapshot) -> f64 {
        self.total_qty as f64 * quote.close
    }

    /// 跨日结算：冻结部分解禁。
    pub fn settle_next_day(&mut self) {
        self.available_qty += self.frozen_qty;
        self.frozen_qty = 0;
    }
}

/// 撮合价格——**回测与模拟盘共用同一实现**（D-6）。
///
/// 买入：开盘价 ≤ 限价 → 按开盘价（开盘更优）；否则若最低价 ≤ 限价 → 按限价
/// 卖出：开盘价 ≥ 限价 → 按开盘价；否则若最高价 ≥ 限价 → 按限价
///
/// 一字板（开=高=低=收 且封涨跌停）视为无流动性，不成交。
pub fn match_price(
    quote: &QuoteSnapshot,
    side_is_buy: bool,
    limit_price: f64,
) -> Option<f64> {
    if quote.is_one_word_limit() {
        return None;
    }
    if side_is_buy {
        if limit_price >= quote.open {
            Some(quote.open)
        } else if limit_price >= quote.low {
            Some(limit_price)
        } else {
            None
        }
    } else {
        if limit_price <= quote.open {
            Some(quote.open)
        } else if limit_price <= quote.high {
            Some(limit_price)
        } else {
            None
        }
    }
}

/// 停牌处理：委托顺延到复牌日。
#[derive(Debug, Clone, PartialEq)]
pub enum SuspendAction {
    /// 正常撮合
    Proceed,
    /// 顺延到下一交易日
    Defer(NaiveDate),
    /// 取消
    Cancel,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn quote(symbol: &str) -> QuoteSnapshot {
        QuoteSnapshot {
            symbol: symbol.into(),
            trade_date: d("2026-01-05"),
            open: 10.0,
            high: 10.5,
            low: 9.8,
            close: 10.2,
            prev_close: 10.0,
            volume: 1_000_000.0,
            price_ceiling: None,
            price_floor: None,
            is_suspended: false,
            is_st: false,
        }
    }

    #[test]
    fn board_detection() {
        assert_eq!(Board::of("sh600519"), Board::MainBoard);
        assert_eq!(Board::of("sz300750"), Board::ChiNext);
        assert_eq!(Board::of("sh688981"), Board::StarMarket);
        assert_eq!(Board::of("bj430047"), Board::Bse);
    }

    #[test]
    fn price_limit_uses_upstream_values_when_present() {
        let mut q = quote("sh600519");
        q.price_ceiling = Some(11.11);
        q.price_floor = Some(9.99);
        assert_eq!(q.ceiling(), 11.11);
        assert_eq!(q.floor(), 9.99);
    }

    #[test]
    fn price_limit_falls_back_to_pct() {
        let q = quote("sz300750");
        assert!((q.ceiling() - 12.0).abs() < 1e-9, "创业板 20%");
        let q = quote("bj430047");
        assert!((q.ceiling() - 13.0).abs() < 1e-9, "北交所 30%");
    }

    #[test]
    fn order_above_limit_is_rejected() {
        let q = quote("sh600519");
        // 涨停价 = 10.0 × 1.1 = 11.00，11.00 本身是合法的
        assert_eq!(
            RuleEngine::check_price(&q, true, 11.0, 0.0),
            RuleVerdict::Pass,
            "恰好等于涨停价应通过"
        );
        // 11.50 超过涨停价 → 拒绝
        let v = RuleEngine::check_price(&q, true, 11.5, 0.0);
        assert!(matches!(v, RuleVerdict::Reject(_)), "超涨停应拒绝");
    }

    #[test]
    fn suspended_symbol_cannot_trade() {
        let mut q = quote("sh600519");
        q.is_suspended = true;
        let v = RuleEngine::check_price(&q, true, 10.0, 0.0);
        assert!(matches!(v, RuleVerdict::Reject(ref m) if m.contains("停牌")));
    }

    #[test]
    fn main_board_buy_must_be_round_lot() {
        let v = RuleEngine::check_quantity("sh600519", 150, true, 0);
        match v {
            RuleVerdict::Trim { adjusted, .. } => assert_eq!(adjusted, 100),
            _ => panic!("应为裁剪"),
        }
        assert_eq!(
            RuleEngine::check_quantity("sh600519", 100, true, 0),
            RuleVerdict::Pass
        );
    }

    #[test]
    fn star_market_min_200_shares() {
        let v = RuleEngine::check_quantity("sh688981", 100, true, 0);
        assert!(matches!(v, RuleVerdict::Reject(_)), "科创板 100 股应拒绝");
        // 超出 200 股部分 1 股递增
        assert_eq!(
            RuleEngine::check_quantity("sh688981", 201, true, 0),
            RuleVerdict::Pass
        );
        assert_eq!(
            RuleEngine::check_quantity("sh688981", 200, true, 0),
            RuleVerdict::Pass
        );
    }

    #[test]
    fn bse_min_100_shares_one_lot_increment() {
        assert!(matches!(
            RuleEngine::check_quantity("bj430047", 50, true, 0),
            RuleVerdict::Reject(_)
        ));
        assert_eq!(
            RuleEngine::check_quantity("bj430047", 101, true, 0),
            RuleVerdict::Pass
        );
    }

    #[test]
    fn sell_cannot_exceed_available() {
        let v = RuleEngine::check_quantity("sh600519", 200, false, 100);
        assert!(matches!(v, RuleVerdict::Reject(ref m) if m.contains("超过可卖")));
    }

    #[test]
    fn odd_lot_must_be_sold_at_once() {
        // 持有 150 股（可用），卖 100 股应被拒（零股未一次卖完）
        let v = RuleEngine::check_quantity("sh600519", 100, false, 150);
        assert!(matches!(v, RuleVerdict::Reject(ref m) if m.contains("零股")));
        // 一次全卖 OK
        assert_eq!(
            RuleEngine::check_quantity("sh600519", 150, false, 150),
            RuleVerdict::Pass
        );
    }

    #[test]
    fn t_plus_one_blocks_same_day_sell() {
        let mut p = PositionState::new();
        p.apply_buy(100, 1000.0);
        assert_eq!(p.total_qty, 100);
        assert_eq!(p.available_qty, 0, "当日买入不可卖");
        assert!(p.apply_sell(100).is_err(), "当日买入当日卖出应失败");

        p.settle_next_day();
        assert_eq!(p.available_qty, 100);
        assert!(p.apply_sell(100).is_ok());
    }

    #[test]
    fn max_single_order_capped_at_one_million() {
        let v = RuleEngine::check_max_quantity(2_000_000);
        match v {
            RuleVerdict::Trim { adjusted, .. } => assert_eq!(adjusted, 1_000_000),
            _ => panic!("应裁剪"),
        }
    }
}
