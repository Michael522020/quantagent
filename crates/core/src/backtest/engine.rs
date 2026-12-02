//! 事件驱动回测引擎。
//!
//! 纪律：
//!   D-6  回测与模拟盘共用同一撮合与费用实现
//!   D-12 事件驱动而非向量化（T+1/停牌/涨跌停是路径依赖规则）
//!   FR-3.2 确定性：同输入两次回测**逐笔一致**

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::backtest::indicators::{build_history, SymbolHistory};

use crate::backtest::cost::{FeeBreakdown, FeeModel};
use crate::backtest::metrics::{compute, PerfInput, Performance};
use crate::backtest::rules::{Board, PositionState, QuoteSnapshot, RuleEngine, RuleVerdict};
use crate::risk::{GateVerdict, RiskContext, RiskEngine, RiskIntent, RiskLimits};

/// 交易方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Buy,
    Sell,
}

impl Side {
    pub fn is_buy(&self) -> bool {
        matches!(self, Side::Buy)
    }

    pub fn label(&self) -> &'static str {
        match self {
            Side::Buy => "买入",
            Side::Sell => "卖出",
        }
    }
}

/// 委托意图（策略产出）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderIntent {
    pub symbol: String,
    pub side: Side,
    /// 目标数量
    pub quantity: i64,
    /// 委托价
    pub limit_price: f64,
    /// 信号来源（用于审计）
    pub source: String,
    /// 策略给出的止损价（单笔风险 2% 规则用；None 表示本单未给出）
    pub stop_price: Option<f64>,
}

/// 订单状态机（FR-3.x / CONTRACT D-3）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderStatus {
    /// 待风控
    PendingRisk,
    /// 待撮合
    PendingMatch,
    /// 完全成交
    Filled,
    /// 部分成交
    PartialFilled,
    /// 已撤单
    Cancelled,
    /// 被拒绝
    Rejected,
}

impl OrderStatus {
    pub fn label(&self) -> &'static str {
        match self {
            OrderStatus::PendingRisk => "待风控",
            OrderStatus::PendingMatch => "待撮合",
            OrderStatus::Filled => "已成交",
            OrderStatus::PartialFilled => "部分成交",
            OrderStatus::Cancelled => "已撤单",
            OrderStatus::Rejected => "已拒绝",
        }
    }

    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            OrderStatus::Filled | OrderStatus::Cancelled | OrderStatus::Rejected
        )
    }
}

/// 成交记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fill {
    pub fill_id: String,
    pub symbol: String,
    pub side: Side,
    pub price: f64,
    pub quantity: i64,
    pub amount: f64,
    pub fee: FeeBreakdown,
    pub trade_date: NaiveDate,
    pub source: String,
}

/// 订单记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub order_id: String,
    pub symbol: String,
    pub side: Side,
    pub limit_price: f64,
    pub quantity: i64,
    pub filled_quantity: i64,
    pub status: OrderStatus,
    pub source: String,
    pub created_date: NaiveDate,
    pub reason: Option<String>,
}

/// 因子值表：symbol → factor_id → value。
///
/// 用类型别名避免深层嵌套导致的 `>>>` 解析歧义。
pub type FactorTable = BTreeMap<String, BTreeMap<String, Option<f64>>>;

/// 某日的因子表：date → FactorTable。
pub type FactorTableByDate = BTreeMap<NaiveDate, FactorTable>;

/// 某日的行情表：date → symbol → quote。
pub type QuoteTableByDate = BTreeMap<NaiveDate, BTreeMap<String, QuoteSnapshot>>;

/// 策略接口。
///
/// 策略在每个交易日被调用一次，产出当日的委托意图。
pub trait Strategy: Send {
    /// 名称（写入审计）。
    fn name(&self) -> &str;
    /// 当日决策。
    fn on_bar(
        &self,
        ctx: &StrategyContext,
        positions: &BTreeMap<String, PositionState>,
    ) -> Vec<OrderIntent>;
}

/// 策略上下文。
#[derive(Debug, Clone)]
pub struct StrategyContext {
    pub trade_date: NaiveDate,
    /// 当日行情（按 symbol 索引）
    pub quotes: BTreeMap<String, QuoteSnapshot>,
    /// 因子值（symbol → factor_id → value）
    pub factors: BTreeMap<String, BTreeMap<String, Option<f64>>>,
    /// 当前现金
    pub cash: f64,
    /// 初始资金
    pub initial_cash: f64,
    /// 累计已实现盈亏
    pub realized_pnl: f64,
    /// 标的历史（按 symbol 索引，日期升序）——供策略侧计算 ATR / 唐奇安等
    pub history: Arc<SymbolHistory>,
}

impl StrategyContext {
    /// 取因子值（缺失返回 None，不填 0）。
    pub fn factor(&self, symbol: &str, factor_id: &str) -> Option<f64> {
        self.factors
            .get(symbol)
            .and_then(|m| m.get(factor_id))
            .copied()
            .flatten()
    }
}

/// 回测配置。
#[derive(Debug, Clone)]
pub struct BacktestConfig {
    pub initial_cash: f64,
    /// 单票仓位上限（占初始资金比例）
    pub max_position_weight: f64,
    /// 价格笼子偏离比例（%）；0 表示不启用
    pub cage_pct: f64,
    pub fee: FeeModel,
    /// 风控阈值（与实盘共用同一套，`PRD.md` §19.12 参数表）
    pub risk_limits: RiskLimits,
}

impl Default for BacktestConfig {
    fn default() -> Self {
        BacktestConfig {
            initial_cash: 1_000_000.0,
            max_position_weight: 0.20,
            cage_pct: 0.0,
            fee: FeeModel::default(),
            risk_limits: RiskLimits::default(),
        }
    }
}

/// 回测结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestResult {
    pub run_id: String,
    pub strategy_name: String,
    pub orders: Vec<Order>,
    pub fills: Vec<Fill>,
    /// 成交笔数（每个 fill 一笔）——与 `performance.trade_count`（已平仓交易数）不同
    pub fill_count: usize,
    /// 净值曲线（按日期）
    pub equity_curve: Vec<(NaiveDate, f64)>,
    pub performance: Performance,
    pub final_cash: f64,
    pub final_positions: BTreeMap<String, i64>,
}

/// 回测引擎。
pub struct BacktestEngine {
    config: BacktestConfig,
}

impl Default for BacktestEngine {
    fn default() -> Self {
        BacktestEngine::new(BacktestConfig::default())
    }
}

impl BacktestEngine {
    pub fn new(config: BacktestConfig) -> Self {
        BacktestEngine { config }
    }

    /// 执行回测。
    ///
    /// **确定性**：同输入必得同输出（无随机源、无 HashMap 迭代序依赖）。
    pub fn run(
        &self,
        run_id: &str,
        strategy: &dyn Strategy,
        dates: &[NaiveDate],
        quotes_by_date: &QuoteTableByDate,
        factors_by_date: &FactorTableByDate,
    ) -> BacktestResult {
        let mut cash = self.config.initial_cash;
        let mut positions: BTreeMap<String, PositionState> = BTreeMap::new();
        let mut orders: Vec<Order> = Vec::new();
        let mut fills: Vec<Fill> = Vec::new();
        let mut equity_curve: Vec<(NaiveDate, f64)> = Vec::new();
        let mut realized_pnls: Vec<f64> = Vec::new();
        let mut unfilled = 0usize;
        let mut order_seq = 0usize;
        let mut fill_seq = 0usize;

        // 待执行队列：T 日收盘产生的信号，在 T+1 交易日撮合。
        // 这是标准日线回测模型——信号用当日收盘价，委托在次日执行，
        // 否则「当日收盘价 > 当日开盘价」时永远买不到。
        let mut pending: Vec<OrderIntent> = Vec::new();

        // 风控引擎（与实盘共用；配置不合规则**创建失败**，不静默降级）
        let risk_engine = RiskEngine::new(self.config.risk_limits.clone())
            .expect("风控阈值配置不合法——回测中止，不得跳过风控");
        let mut trades_today: u32 = 0;

        let mut prev_day: Option<NaiveDate> = None;

        // 标的历史一次性构建（M7 T-55.1）：策略侧指标（ATR / 唐奇安 / MA200）
        // 的数据源。含全部回测窗口交易日的 K 线，日期升序。
        let history = Arc::new(build_history(quotes_by_date, dates));

        // 月度熔断跟踪（T-55.6）：跨月时以上一交易日收盘权益为当月起点
        let mut cur_month: Option<(i32, u32)> = None;
        let mut month_start_equity = self.config.initial_cash;
        let mut last_equity = self.config.initial_cash;

        for &date in dates {
            // 跨日结算：T+1 解禁
            if prev_day.is_some() {
                for pos in positions.values_mut() {
                    pos.settle_next_day();
                }
            }
            prev_day = Some(date);

            // 跨月：以最近收盘权益为当月起点
            let mk = (date.year(), date.month());
            if cur_month != Some(mk) {
                cur_month = Some(mk);
                month_start_equity = last_equity;
            }

            let empty_quotes: BTreeMap<String, QuoteSnapshot> = BTreeMap::new();
            let empty_factors: FactorTable = BTreeMap::new();
            let day_quotes = quotes_by_date.get(&date).unwrap_or(&empty_quotes);
            let day_factors = factors_by_date.get(&date).unwrap_or(&empty_factors);

            let ctx = StrategyContext {
                trade_date: date,
                quotes: day_quotes.clone(),
                factors: day_factors.clone(),
                cash,
                initial_cash: self.config.initial_cash,
                realized_pnl: realized_pnls.iter().sum(),
                history: history.clone(),
            };

            // 1) 执行昨日收盘产生的信号（T+1 撮合）
            let intents: Vec<OrderIntent> = std::mem::take(&mut pending);

            // 2) 风控 + 撮合（按意图顺序，保证确定性）
            for intent in intents {
                order_seq += 1;
                let order_id = format!("{run_id}_o{order_seq:06}");

                let Some(quote) = day_quotes.get(&intent.symbol) else {
                    orders.push(Order {
                        order_id,
                        symbol: intent.symbol.clone(),
                        side: intent.side,
                        limit_price: intent.limit_price,
                        quantity: intent.quantity,
                        filled_quantity: 0,
                        status: OrderStatus::Rejected,
                        source: intent.source.clone(),
                        created_date: date,
                        reason: Some("当日无行情（可能停牌或未覆盖）".into()),
                    });
                    unfilled += 1;
                    continue;
                };

                // 风控：价格检查
                let price_verdict = RuleEngine::check_price(
                    quote,
                    intent.side.is_buy(),
                    intent.limit_price,
                    self.config.cage_pct,
                );
                if let RuleVerdict::Reject(reason) = price_verdict {
                    orders.push(Order {
                        order_id,
                        symbol: intent.symbol.clone(),
                        side: intent.side,
                        limit_price: intent.limit_price,
                        quantity: intent.quantity,
                        filled_quantity: 0,
                        status: OrderStatus::Rejected,
                        source: intent.source.clone(),
                        created_date: date,
                        reason: Some(reason),
                    });
                    unfilled += 1;
                    continue;
                }

                // 风控裁剪可能修改数量——先声明
                let mut final_qty = intent.quantity;
                let mut risk_trimmed: Option<String> = None;

                // 风控：八类闸门（与实盘共用同一实现，FR-5.2）
                //
                // 这一步在数量/价格规则**之前**，确保风控是唯一的入口通道——
                // D-3：Agent 指令必须经过确定性风控闸门，不可绕过。
                let risk_intent = RiskIntent {
                    symbol: intent.symbol.clone(),
                    side: intent.side.label().to_string(),
                    price: intent.limit_price,
                    quantity: intent.quantity,
                    current_position_value: positions
                        .get(&intent.symbol)
                        .map(|p| p.total_qty as f64 * quote.close)
                        .unwrap_or(0.0),
                    total_position_value: positions
                        .values()
                        .map(|p| p.total_qty as f64 * quote.close)
                        .sum(),
                    total_equity: cash
                        + positions
                            .values()
                            .map(|p| p.total_qty as f64 * quote.close)
                            .sum::<f64>(),
                    trades_today: trades_today,
                    is_suspended: quote.is_suspended,
                    is_st: quote.is_st,
                    price_ceiling: quote.ceiling(),
                    price_floor: quote.floor(),
                    sellable_qty: positions
                        .get(&intent.symbol)
                        .map(|p| p.available_qty)
                        .unwrap_or(0),
                    submitted_at_ms: 0,
                    stop_price: intent.stop_price,
                };

                let risk_ctx = RiskContext {
                    limits: self.config.risk_limits.clone(),
                    recent_order_count: 0,
                    orders_today: trades_today as u32,
                    trades_today,
                    window_start_ms: 0,
                month_pnl: last_equity - month_start_equity,
                month_start_equity,
                };

                match risk_engine.evaluate(&risk_intent, &risk_ctx) {
                    GateVerdict::Reject { rule, reason } => {
                        orders.push(Order {
                            order_id,
                            symbol: intent.symbol.clone(),
                            side: intent.side,
                            limit_price: intent.limit_price,
                            quantity: intent.quantity,
                            filled_quantity: 0,
                            status: OrderStatus::Rejected,
                            source: intent.source.clone(),
                            created_date: date,
                            reason: Some(format!("风控[{rule}]拒绝：{reason}")),
                        });
                        unfilled += 1;
                        continue;
                    }
                    GateVerdict::Trim {
                        before: _,
                        after,
                        rule,
                        reason: _,
                    } => {
                        // 风控裁剪后的数量继续走撮合
                        final_qty = after as i64;
                        risk_trimmed = Some(rule);
                    }
                    GateVerdict::Pass => {}
                }

                // 风控：数量检查（含裁剪）
                let sellable = positions
                    .get(&intent.symbol)
                    .map(|p| p.available_qty)
                    .unwrap_or(0);
                // 数量规则基于**风控裁剪后**的数量判定整百对齐
                // （否则风控裁到 37 股时，成交会是 37 股——违反主板整百规则）
                let qty_verdict = RuleEngine::check_quantity(
                    &intent.symbol,
                    final_qty,
                    intent.side.is_buy(),
                    sellable,
                );
                final_qty = match qty_verdict {
                    // 数量规则只做「整百对齐」，**不得放大**风控已裁剪的数量
                    RuleVerdict::Pass => final_qty,
                    RuleVerdict::Trim { adjusted, .. } => {
                        // 整百对齐后的数量也不能超过风控裁剪值
                        let aligned = adjusted.min(final_qty);
                        if aligned <= 0 {
                            orders.push(Order {
                                order_id,
                                symbol: intent.symbol.clone(),
                                side: intent.side,
                                limit_price: intent.limit_price,
                                quantity: intent.quantity,
                                filled_quantity: 0,
                                status: OrderStatus::Rejected,
                                source: intent.source.clone(),
                                created_date: date,
                                reason: Some("裁剪后数量为 0".into()),
                            });
                            unfilled += 1;
                            continue;
                        }
                        aligned
                    }
                    RuleVerdict::Reject(reason) => {
                        orders.push(Order {
                            order_id,
                            symbol: intent.symbol.clone(),
                            side: intent.side,
                            limit_price: intent.limit_price,
                            quantity: intent.quantity,
                            filled_quantity: 0,
                            status: OrderStatus::Rejected,
                            source: intent.source.clone(),
                            created_date: date,
                            reason: Some(reason),
                        });
                        unfilled += 1;
                        continue;
                    }
                };

                // 撮合：限价单，涨跌停价内可成交；一字板无量则不成交
                let fill_price = match crate::backtest::rules::match_price(
                    quote,
                    intent.side.is_buy(),
                    intent.limit_price,
                ) {
                    Some(p) => p,
                    None => {
                        orders.push(Order {
                            order_id,
                            symbol: intent.symbol.clone(),
                            side: intent.side,
                            limit_price: intent.limit_price,
                            quantity: final_qty,
                            filled_quantity: 0,
                            status: OrderStatus::Rejected,
                            source: intent.source.clone(),
                            created_date: date,
                            reason: Some("一字板无流动性，无法成交".into()),
                        });
                        unfilled += 1;
                        continue;
                    }
                };

                // 资金/持仓校验
                let fee = self.config.fee.compute(fill_price, final_qty, intent.side.is_buy());
                let pos = positions.entry(intent.symbol.clone()).or_insert_with(PositionState::new);

                if intent.side.is_buy() {
                    let cost = fill_price * final_qty as f64 + fee.total();
                    if cost > cash {
                        // 资金不足 → 按可用资金裁剪
                        let affordable = ((cash - fee.total()) / fill_price).floor() as i64;
                        let allowed = match Board::of(&intent.symbol) {
                            Board::MainBoard | Board::ChiNext => (affordable / 100) * 100,
                            _ => affordable,
                        };
                        if allowed <= 0 {
                            orders.push(Order {
                                order_id,
                                symbol: intent.symbol.clone(),
                                side: intent.side,
                                limit_price: intent.limit_price,
                                quantity: final_qty,
                                filled_quantity: 0,
                                status: OrderStatus::Rejected,
                                source: intent.source.clone(),
                                created_date: date,
                                reason: Some("可用资金不足".into()),
                            });
                            unfilled += 1;
                            continue;
                        }
                        // 重新按裁剪后的数量计算
                        let fee2 = self.config.fee.compute(fill_price, allowed, true);
                        cash -= fill_price * allowed as f64 + fee2.total();
                        pos.apply_buy(allowed, fill_price * allowed as f64 + fee2.total());
                        trades_today += 1;
                        fill_seq += 1;
                        fills.push(Fill {
                            fill_id: format!("{run_id}_f{fill_seq:06}"),
                            symbol: intent.symbol.clone(),
                            side: intent.side,
                            price: fill_price,
                            quantity: allowed,
                            amount: fill_price * allowed as f64,
                            fee: fee2,
                            trade_date: date,
                            source: intent.source.clone(),
                        });
                        orders.push(Order {
                            order_id,
                            symbol: intent.symbol.clone(),
                            side: intent.side,
                            limit_price: intent.limit_price,
                            quantity: final_qty,
                            filled_quantity: allowed,
                            status: if allowed == final_qty {
                                OrderStatus::Filled
                            } else {
                                OrderStatus::PartialFilled
                            },
                            source: intent.source.clone(),
                            created_date: date,
                            reason: Some("按可用资金裁剪".into()),
                        });
                        continue;
                    }

                    // 单票仓位上限检查
                    let target_value = fill_price * final_qty as f64;
                    let max_value = self.config.initial_cash * self.config.max_position_weight;
                    if target_value > max_value {
                        let max_qty = (max_value / fill_price).floor() as i64;
                        let allowed = match Board::of(&intent.symbol) {
                            Board::MainBoard | Board::ChiNext => (max_qty / 100) * 100,
                            _ => max_qty,
                        };
                        if allowed <= 0 {
                            orders.push(Order {
                                order_id,
                                symbol: intent.symbol.clone(),
                                side: intent.side,
                                limit_price: intent.limit_price,
                                quantity: final_qty,
                                filled_quantity: 0,
                                status: OrderStatus::Rejected,
                                source: intent.source.clone(),
                                created_date: date,
                                reason: Some(format!(
                                    "超过单票仓位上限 {:.0}%",
                                    self.config.max_position_weight * 100.0
                                )),
                            });
                            unfilled += 1;
                            continue;
                        }
                        let fee2 = self.config.fee.compute(fill_price, allowed, true);
                        cash -= fill_price * allowed as f64 + fee2.total();
                        pos.apply_buy(allowed, fill_price * allowed as f64 + fee2.total());
                        trades_today += 1;
                        fill_seq += 1;
                        fills.push(Fill {
                            fill_id: format!("{run_id}_f{fill_seq:06}"),
                            symbol: intent.symbol.clone(),
                            side: intent.side,
                            price: fill_price,
                            quantity: allowed,
                            amount: fill_price * allowed as f64,
                            fee: fee2,
                            trade_date: date,
                            source: intent.source.clone(),
                        });
                        orders.push(Order {
                            order_id,
                            symbol: intent.symbol.clone(),
                            side: intent.side,
                            limit_price: intent.limit_price,
                            quantity: final_qty,
                            filled_quantity: allowed,
                            status: OrderStatus::PartialFilled,
                            source: intent.source.clone(),
                            created_date: date,
                            reason: Some(format!(
                                "超过单票仓位上限 {:.0}%，已裁剪",
                                self.config.max_position_weight * 100.0
                            )),
                        });
                        continue;
                    }

                    // 正常买入
                    cash -= fill_price * final_qty as f64 + fee.total();
                    pos.apply_buy(final_qty, fill_price * final_qty as f64 + fee.total());
                    fill_seq += 1;
                    fills.push(Fill {
                        fill_id: format!("{run_id}_f{fill_seq:06}"),
                        symbol: intent.symbol.clone(),
                        side: intent.side,
                        price: fill_price,
                        quantity: final_qty,
                        amount: fill_price * final_qty as f64,
                        fee,
                        trade_date: date,
                        source: intent.source.clone(),
                    });
                    orders.push(Order {
                        order_id,
                        symbol: intent.symbol.clone(),
                        side: intent.side,
                        limit_price: intent.limit_price,
                        quantity: final_qty,
                        filled_quantity: final_qty,
                        status: OrderStatus::Filled,
                        source: intent.source.clone(),
                        created_date: date,
                        reason: risk_trimmed.map(|r| format!("风控[{r}]裁剪")),
                    });
                } else {
                    // 卖出
                    if final_qty > pos.available_qty {
                        orders.push(Order {
                            order_id,
                            symbol: intent.symbol.clone(),
                            side: intent.side,
                            limit_price: intent.limit_price,
                            quantity: final_qty,
                            filled_quantity: 0,
                            status: OrderStatus::Rejected,
                            source: intent.source.clone(),
                            created_date: date,
                            reason: Some(format!(
                                "T+1 约束：可卖 {} < 卖出 {final_qty}",
                                pos.available_qty
                            )),
                        });
                        unfilled += 1;
                        continue;
                    }

                    // 卖出成本 = 原始成本
                    let avg_cost = if pos.total_qty > 0 {
                        pos.avg_cost()
                    } else {
                        fill_price
                    };
                    let pnl = (fill_price - avg_cost) * final_qty as f64 - fee.total();
                    realized_pnls.push(pnl);

                    cash += fill_price * final_qty as f64 - fee.total();
                    pos.cost_basis -= avg_cost * final_qty as f64;
                    let _ = pos.apply_sell(final_qty);

                    fill_seq += 1;
                    fills.push(Fill {
                        fill_id: format!("{run_id}_f{fill_seq:06}"),
                        symbol: intent.symbol.clone(),
                        side: intent.side,
                        price: fill_price,
                        quantity: final_qty,
                        amount: fill_price * final_qty as f64,
                        fee,
                        trade_date: date,
                        source: intent.source.clone(),
                    });
                    orders.push(Order {
                        order_id,
                        symbol: intent.symbol.clone(),
                        side: intent.side,
                        limit_price: intent.limit_price,
                        quantity: final_qty,
                        filled_quantity: final_qty,
                        status: OrderStatus::Filled,
                        source: intent.source.clone(),
                        created_date: date,
                        reason: None,
                    });
                }
            }

            // 3.5) 今日收盘产生的信号 → 排入待执行队列（明日撮合）
            pending.extend(strategy.on_bar(&ctx, &positions));

            // 4) 结算净值
            let mut market_value = 0.0;
            for (sym, pos) in &positions {
                if pos.total_qty > 0 {
                    if let Some(q) = day_quotes.get(sym) {
                        market_value += q.close * pos.total_qty as f64;
                    }
                }
            }
            let equity_today = cash + market_value;
            equity_curve.push((date, equity_today));
            last_equity = equity_today;
        }

        // 4) 绩效
        let equity_values: Vec<f64> = equity_curve.iter().map(|(_, v)| *v).collect();
        let avg_equity = if equity_values.is_empty() {
            self.config.initial_cash
        } else {
            equity_values.iter().sum::<f64>() / equity_values.len() as f64
        };
        let total_turnover = fills.iter().map(|f| f.amount).sum();

        let performance = compute(&PerfInput {
            equity_curve: equity_values,
            trade_pnls: realized_pnls,
            total_turnover,
            avg_equity,
            unfilled_count: unfilled,
        });

        let final_positions = positions
            .iter()
            .filter(|(_, p)| p.total_qty != 0)
            .map(|(k, p)| (k.clone(), p.total_qty))
            .collect();

        BacktestResult {
            run_id: run_id.to_string(),
            strategy_name: strategy.name().to_string(),
            orders,
            fill_count: fills.len(),
            fills,
            equity_curve,
            performance,
            final_cash: cash,
            final_positions,
        }
    }

}

/// 简单均线交叉策略（用于演示与测试）。
pub struct MaCrossStrategy {
    pub fast: usize,
    pub slow: usize,
    pub target_weight: f64,
}

impl Strategy for MaCrossStrategy {
    fn name(&self) -> &str {
        "均线交叉"
    }

    fn on_bar(
        &self,
        ctx: &StrategyContext,
        positions: &BTreeMap<String, PositionState>,
    ) -> Vec<OrderIntent> {
        let mut intents = Vec::new();

        for (symbol, quote) in &ctx.quotes {
            let ma_fast = ctx.factor(symbol, &format!("ma_{}", self.fast));
            let ma_slow = ctx.factor(symbol, &format!("ma_{}", self.slow));
            let (Some(ma_fast), Some(ma_slow)) = (ma_fast, ma_slow) else {
                continue; // 因子缺失 → 跳过，不做决策
            };

            let held = positions
                .get(symbol)
                .map(|p| p.total_qty)
                .unwrap_or(0);

            if ma_fast > ma_slow && held == 0 {
                // 目标仓位 = 总资产 × 目标权重
                let target_value = (ctx.cash + held as f64 * quote.close) * self.target_weight;
                let qty = (target_value / quote.close).floor() as i64;
                if qty > 0 {
                    intents.push(OrderIntent {
                        symbol: symbol.clone(),
                        side: Side::Buy,
                        quantity: qty,
                        limit_price: quote.close,
                        stop_price: None,
                        source: "ma_cross".into(),
                    });
                }
            } else if ma_fast < ma_slow && held > 0 {
                intents.push(OrderIntent {
                    symbol: symbol.clone(),
                    side: Side::Sell,
                    quantity: held,
                    limit_price: quote.close,
                    stop_price: None,
                    source: "ma_cross".into(),
                });
            }
        }

        intents
    }
}
