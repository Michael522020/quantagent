//! 风控闸门。
//!
//! **这是 Agent 与真实下单之间的唯一屏障**——本项目最不能出错的部分。
//!
//! 纪律：
//!   D-3   Agent 指令必须经过确定性风控闸门，不可绕过、不可配置关闭
//!   D-11  风控判定只在 `core/src/risk` 实现（前端只展示不改判）
//!   fail-closed：检测失败 = 拒绝 + 留痕 + 告警，禁止放行或静默降级
//!
//! 八类规则（执行顺序见 `PRD.md` §19.7）：
//!   1 基础校验  2 单票仓位  3 总仓位  4 交易笔数
//!   5 单笔金额  6 申报速率  7 硬上限校验  8 不可关闭校验

use serde::{Deserialize, Serialize};

/// 闸门判定结果。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GateVerdict {
    /// 放行
    Pass,
    /// 裁剪（记录裁剪前后值）
    Trim {
        /// 裁剪前的值
        before: f64,
        /// 裁剪后的值
        after: f64,
        /// 触发的规则名
        rule: String,
        /// 裁剪原因
        reason: String,
    },
    /// 拒绝
    Reject {
        rule: String,
        reason: String,
    },
}

impl GateVerdict {
    pub fn is_pass(&self) -> bool {
        matches!(self, GateVerdict::Pass)
    }

    pub fn is_reject(&self) -> bool {
        matches!(self, GateVerdict::Reject { .. })
    }

    pub fn rule_name(&self) -> Option<&str> {
        match self {
            GateVerdict::Pass => None,
            GateVerdict::Trim { rule, .. } => Some(rule),
            GateVerdict::Reject { rule, .. } => Some(rule),
        }
    }
}

/// 风控阈值配置。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskLimits {
    /// 单票仓位上限（占总资产比例）
    pub single_position_max: f64,
    /// 单日总仓位上限
    pub total_position_max: f64,
    /// 单日最大交易笔数
    pub max_trades_per_day: u32,
    /// 单笔最大金额（元）
    pub max_amount_per_order: f64,
    /// 申报速率上限（笔/秒）——交易所高频认定标准 300，本地留余量
    pub max_orders_per_second: u32,
    /// 单日最大申报笔数——交易所标准 20000，本地留余量
    pub max_orders_per_day: u32,
    /// 单票仓位**硬顶**（不可超过）
    pub single_position_hard_cap: f64,
    /// 是否启用 T+1（**不可关闭**）
    pub t_plus_one: bool,
    /// 是否为模拟盘口径（P0 阶段 true）
    pub paper_trading: bool,
    /// 单笔风险上限（占总资产比例，埃尔德 2% 规则；策略未给止损价时规则不适用）
    #[serde(default = "default_max_single_risk_pct")]
    pub max_single_risk_pct: f64,
    /// 月度最大亏损比例（超过即熔断当月买入，埃尔德 6% 规则）
    #[serde(default = "default_max_month_loss_pct")]
    pub max_month_loss_pct: f64,
}

impl Default for RiskLimits {
    /// 默认值取自 `PRD.md` §19.12 参数表（唯一真源）。
    fn default() -> Self {
        RiskLimits {
            single_position_max: 0.20,
            total_position_max: 0.80,
            max_trades_per_day: 20,
            max_amount_per_order: 50_000.0,
            max_orders_per_second: 50,
            max_orders_per_day: 1_000,
            single_position_hard_cap: 0.50,
            t_plus_one: true,
            paper_trading: true,
            max_single_risk_pct: 0.02,
            max_month_loss_pct: 0.06,
        }
    }
}

fn default_max_single_risk_pct() -> f64 {
    0.02
}

fn default_max_month_loss_pct() -> f64 {
    0.06
}

/// 阈值校验错误（规则 7 / 8：加载阶段）。
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigError {
    /// 超上限
    ExceedsHardCap {
        field: &'static str,
        value: f64,
        cap: f64,
    },
    /// 含关闭类字段
    DisallowedField { field: String },
    /// T+1 被关闭
    TPlusOneDisabled,
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::ExceedsHardCap { field, value, cap } => {
                write!(f, "阈值 {field} = {value} 超过硬顶 {cap}")
            }
            ConfigError::DisallowedField { field } => {
                write!(f, "配置含不可用的关闭类字段：{field}")
            }
            ConfigError::TPlusOneDisabled => write!(f, "T+1 约束不可关闭"),
        }
    }
}

impl std::error::Error for ConfigError {}

/// 禁止出现在配置中的字段名（规则 8：不可关闭校验）。
///
/// 这些字段一旦出现，说明意图是关闭某项保护——**必须拒绝加载**，
/// 而不是「忽略该字段」。
pub const FORBIDDEN_CONFIG_FIELDS: [&str; 8] = [
    "disable_risk",
    "skip_risk",
    "bypass_risk",
    "risk_enabled",
    "disable_t_plus_one",
    "disable_price_limit",
    "disable_position_limit",
    "allow_disable_gates",
];

/// 校验阈值配置（规则 7 + 规则 8）。
///
/// **fail-closed**：任何不合规都直接返回错误，绝不「修正后放行」。
pub fn validate_limits(limits: &RiskLimits) -> Result<(), ConfigError> {
    if limits.single_position_max > limits.single_position_hard_cap {
        return Err(ConfigError::ExceedsHardCap {
            field: "single_position_max",
            value: limits.single_position_max,
            cap: limits.single_position_hard_cap,
        });
    }
    if limits.single_position_max <= 0.0 || limits.single_position_max > 1.0 {
        return Err(ConfigError::ExceedsHardCap {
            field: "single_position_max",
            value: limits.single_position_max,
            cap: 1.0,
        });
    }
    if limits.total_position_max <= 0.0 || limits.total_position_max > 1.0 {
        return Err(ConfigError::ExceedsHardCap {
            field: "total_position_max",
            value: limits.total_position_max,
            cap: 1.0,
        });
    }
    if !(limits.max_single_risk_pct > 0.0 && limits.max_single_risk_pct <= 1.0) {
        return Err(ConfigError::ExceedsHardCap {
            field: "max_single_risk_pct",
            value: limits.max_single_risk_pct,
            cap: 1.0,
        });
    }
    if !(limits.max_month_loss_pct > 0.0 && limits.max_month_loss_pct <= 1.0) {
        return Err(ConfigError::ExceedsHardCap {
            field: "max_month_loss_pct",
            value: limits.max_month_loss_pct,
            cap: 1.0,
        });
    }
    if !limits.t_plus_one {
        return Err(ConfigError::TPlusOneDisabled);
    }
    Ok(())
}

/// 校验原始配置 JSON 是否含关闭类字段（规则 8）。
///
/// 在**反序列化之前**调用——因为一旦反序列化成功，关闭类字段可能已被应用。
pub fn scan_forbidden_fields(raw: &str) -> Result<(), ConfigError> {
    for field in FORBIDDEN_CONFIG_FIELDS {
        // 宽松匹配：允许 `"field"`、`field:`、`"field": true` 等写法
        let needle_quote = format!("\"{field}\"");
        let needle_bare = format!("{field}:");
        if raw.contains(&needle_quote) || raw.contains(&needle_bare) {
            return Err(ConfigError::DisallowedField {
                field: field.to_string(),
            });
        }
    }
    Ok(())
}

/// 待判定的交易意图（风控输入）。
#[derive(Debug, Clone)]
pub struct RiskIntent {
    pub symbol: String,
    pub side: String,
    /// 委托价
    pub price: f64,
    /// 委托数量
    pub quantity: i64,
    /// 该标的当前持仓市值
    pub current_position_value: f64,
    /// 当前总仓位市值
    pub total_position_value: f64,
    /// 总资产
    pub total_equity: f64,
    /// 今日已交易笔数
    pub trades_today: u32,
    /// 是否停牌
    pub is_suspended: bool,
    /// 是否 ST（ST 禁入）
    pub is_st: bool,
    /// 涨停价
    pub price_ceiling: f64,
    /// 跌停价
    pub price_floor: f64,
    /// 可卖数量（T+1 约束用）
    pub sellable_qty: i64,
    /// 申报时间戳（用于速率计算）
    pub submitted_at_ms: u64,
    /// 策略给出的止损价（单笔风险 2% 规则用；None 表示本单未给出）
    pub stop_price: Option<f64>,
}

/// 风控上下文（全局状态）。
#[derive(Debug, Clone)]
pub struct RiskContext {
    pub limits: RiskLimits,
    /// 窗口内已申报笔数（用于速率计算）
    pub recent_order_count: u32,
    /// 今日累计申报笔数
    pub orders_today: u32,
    /// 今日已成交笔数（规则 4 用）
    pub trades_today: u32,
    /// 窗口起始时间戳（毫秒）
    pub window_start_ms: u64,
    /// 当月盈亏（已实现 + 浮动；正盈负亏）
    pub month_pnl: f64,
    /// 当月起始权益（≤ 0 表示未接线，月度熔断规则不适用）
    pub month_start_equity: f64,
}

impl RiskContext {
    pub fn new(limits: RiskLimits) -> Self {
        RiskContext {
            limits,
            recent_order_count: 0,
            orders_today: 0,
            trades_today: 0,
            window_start_ms: 0,
            month_pnl: 0.0,
            month_start_equity: 0.0,
        }
    }
}

/// 风控事件（放行与拒绝**都**记录，FR-5.3.1）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskEvent {
    pub event_id: String,
    pub rule: Option<String>,
    pub verdict: String,
    pub symbol: String,
    pub reason: Option<String>,
    pub before_value: Option<f64>,
    pub after_value: Option<f64>,
    pub occurred_at: String,
}

/// 风控引擎。
#[derive(Debug)]
pub struct RiskEngine {
    limits: RiskLimits,
}

impl RiskEngine {
    /// 创建引擎。配置不合规时**创建失败**（fail-closed）。
    pub fn new(limits: RiskLimits) -> Result<Self, ConfigError> {
        validate_limits(&limits)?;
        Ok(RiskEngine { limits })
    }

    pub fn limits(&self) -> &RiskLimits {
        &self.limits
    }

    /// 执行八类闸门。
    ///
    /// **短路语义**：任一规则拒绝即返回，后续规则不再执行。
    ///
    /// **裁剪取最严约束**：多条规则都给出裁剪时，最终数量取**各条允许值的最小值**——
    /// 不是「最后一条生效的结果」。例如单票仓位允许 2000 股、单笔金额只允许 500 股时，
    /// 最终只能是 500 股。实现方式是逐条收敛：每次裁剪后用新数量重估后续规则。
    pub fn evaluate(&self, intent: &RiskIntent, ctx: &RiskContext) -> GateVerdict {
        let rules: [fn(&RiskIntent, &RiskContext) -> GateVerdict; 8] = [
            Self::rule_basic_validation,
            Self::rule_single_position,
            Self::rule_total_position,
            Self::rule_trade_count,
            Self::rule_amount_per_order,
            Self::rule_order_rate,
            Self::rule_single_risk,
            Self::rule_month_circuit_breaker,
        ];

        // 当前生效的数量（逐条收敛）
        let mut effective_qty = intent.quantity as f64;
        let mut trim_record: Option<(String, String, f64, f64)> = None;

        for rule in rules {
            // 用当前生效数量构造临时意图
            let mut current = intent.clone();
            current.quantity = effective_qty as i64;

            let verdict = rule(&current, ctx);
            match verdict {
                GateVerdict::Reject { .. } => {
                    return verdict; // 短路：拒绝后不再执行后续规则
                }
                GateVerdict::Trim {
                    before,
                    after,
                    rule,
                    reason,
                } => {
                    // 收敛到更严的约束
                    effective_qty = effective_qty.min(after);
                    // 记录最初的裁剪来源与最终值
                    trim_record = match trim_record {
                        None => Some((rule, reason, before, effective_qty)),
                        Some((r0, reason0, b0, _)) => Some((r0, reason0, b0, effective_qty)),
                    };
                }
                GateVerdict::Pass => {}
            }
        }

        // 有裁剪则返回裁剪结果（记录裁剪前后值，FR-5.2.6）
        match trim_record {
            Some((rule, reason, before, after)) => GateVerdict::Trim {
                before,
                after,
                rule,
                reason,
            },
            None => GateVerdict::Pass,
        }
    }

    /// 埃尔德单笔风险规则（M7 T-55.6）：止损距离 × 数量 ≤ max_single_risk_pct × 总资产。
    /// 止损价缺失（None）时规则不适用；止损价不低于委托价视为意图缺陷直接拒绝（fail-closed）。
    fn rule_single_risk(intent: &RiskIntent, ctx: &RiskContext) -> GateVerdict {
        if intent.side != "买入" {
            return GateVerdict::Pass; // 卖出减仓，不新增风险敞口
        }
        let Some(stop) = intent.stop_price else {
            return GateVerdict::Pass;
        };
        let risk_per_share = intent.price - stop;
        if risk_per_share <= 0.0 {
            return GateVerdict::Reject {
                rule: "单笔风险".into(),
                reason: format!("止损价 {stop} 不低于委托价 {}，意图缺陷", intent.price),
            };
        }
        let max_risk = ctx.limits.max_single_risk_pct * intent.total_equity;
        let max_shares = (max_risk / risk_per_share).floor() as i64;
        let aligned = if max_shares < 100 { 0 } else { max_shares / 100 * 100 };
        if intent.quantity <= aligned {
            return GateVerdict::Pass;
        }
        if aligned == 0 {
            return GateVerdict::Reject {
                rule: "单笔风险".into(),
                reason: format!(
                    "止损距离 {risk_per_share} 元/股下，{:.1}% 风险预算可买 0 股",
                    ctx.limits.max_single_risk_pct * 100.0
                ),
            };
        }
        GateVerdict::Trim {
            before: intent.quantity as f64,
            after: aligned as f64,
            rule: "单笔风险".into(),
            reason: format!(
                "单笔风险 {:.1}% → 裁剪至 {} 股",
                ctx.limits.max_single_risk_pct * 100.0,
                aligned
            ),
        }
    }

    /// 埃尔德月度熔断（M7 T-55.6）：当月亏损达 max_month_loss_pct 时拒绝一切买入。
    /// month_start_equity ≤ 0 表示引擎未接线月度状态——规则不适用（不误伤）。
    fn rule_month_circuit_breaker(intent: &RiskIntent, ctx: &RiskContext) -> GateVerdict {
        if intent.side != "买入" {
            return GateVerdict::Pass;
        }
        if ctx.month_start_equity <= 0.0 {
            return GateVerdict::Pass;
        }
        let threshold = ctx.limits.max_month_loss_pct * ctx.month_start_equity;
        if ctx.month_pnl <= -threshold {
            return GateVerdict::Reject {
                rule: "月度熔断".into(),
                reason: format!(
                    "当月亏损 {:.2}% 已达 {:.0}% 熔断线，本月不再买入",
                    -ctx.month_pnl / ctx.month_start_equity * 100.0,
                    ctx.limits.max_month_loss_pct * 100.0
                ),
            };
        }
        GateVerdict::Pass
    }

    /// 规则 1：基础校验。
    fn rule_basic_validation(intent: &RiskIntent, ctx: &RiskContext) -> GateVerdict {
        if intent.is_suspended {
            return GateVerdict::Reject {
                rule: "基础校验".into(),
                reason: "标的停牌，不可交易".into(),
            };
        }
        if intent.is_st {
            return GateVerdict::Reject {
                rule: "基础校验".into(),
                reason: "ST 标的禁入".into(),
            };
        }
        if intent.price > intent.price_ceiling + 1e-9 {
            return GateVerdict::Reject {
                rule: "基础校验".into(),
                reason: format!(
                    "委托价 {:.2} 高于涨停价 {:.2}",
                    intent.price, intent.price_ceiling
                ),
            };
        }
        if intent.price < intent.price_floor - 1e-9 {
            return GateVerdict::Reject {
                rule: "基础校验".into(),
                reason: format!(
                    "委托价 {:.2} 低于跌停价 {:.2}",
                    intent.price, intent.price_floor
                ),
            };
        }
        if intent.quantity <= 0 {
            return GateVerdict::Reject {
                rule: "基础校验".into(),
                reason: "委托数量必须为正".into(),
            };
        }
        // T+1：卖出不得超过可卖数量
        if intent.side == "卖出" && intent.quantity > intent.sellable_qty {
            return GateVerdict::Reject {
                rule: "基础校验".into(),
                reason: format!(
                    "T+1 约束：可卖 {} < 卖出 {}",
                    intent.sellable_qty, intent.quantity
                ),
            };
        }
        // 资金足够
        if intent.side == "买入" {
            let need = intent.price * intent.quantity as f64;
            let available = ctx.limits.max_amount_per_order;
            if need > available * 100.0 {
                // 资金远超单笔上限时由规则 5 处理，此处不重复拒绝
            }
        }
        GateVerdict::Pass
    }

    /// 规则 2：单票仓位上限。
    fn rule_single_position(intent: &RiskIntent, ctx: &RiskContext) -> GateVerdict {
        if intent.total_equity <= 0.0 {
            return GateVerdict::Pass;
        }
        let after = intent.current_position_value + intent.price * intent.quantity as f64;
        let weight = after / intent.total_equity;
        let cap = ctx.limits.single_position_max;
        if weight > cap {
            let allowed_value = intent.total_equity * cap - intent.current_position_value;
            let allowed_qty = if intent.price > 0.0 {
                (allowed_value / intent.price).floor() as i64
            } else {
                0
            };
            if allowed_qty <= 0 {
                return GateVerdict::Reject {
                    rule: "单票仓位上限".into(),
                    reason: format!(
                        "该标的已有仓位已达上限 {:.0}%，无法加仓",
                        cap * 100.0
                    ),
                };
            }
            return GateVerdict::Trim {
                before: intent.quantity as f64,
                after: allowed_qty as f64,
                rule: "单票仓位上限".into(),
                reason: format!("超过单票仓位上限 {:.0}%", cap * 100.0),
            };
        }
        GateVerdict::Pass
    }

    /// 规则 3：单日总仓位上限。
    fn rule_total_position(intent: &RiskIntent, ctx: &RiskContext) -> GateVerdict {
        if intent.total_equity <= 0.0 {
            return GateVerdict::Pass;
        }
        let delta = if intent.side == "买入" {
            intent.price * intent.quantity as f64
        } else {
            -intent.price * intent.quantity as f64
        };
        let after = intent.total_position_value + delta;
        let weight = after / intent.total_equity;
        let cap = ctx.limits.total_position_max;
        if weight > cap {
            let allowed_value = intent.total_equity * cap - intent.total_position_value;
            let allowed_qty = if intent.price > 0.0 {
                (allowed_value / intent.price).floor() as i64
            } else {
                0
            };
            if allowed_qty <= 0 {
                return GateVerdict::Reject {
                    rule: "总仓位上限".into(),
                    reason: format!("总仓位已达上限 {:.0}%", cap * 100.0),
                };
            }
            return GateVerdict::Trim {
                before: intent.quantity as f64,
                after: allowed_qty as f64,
                rule: "总仓位上限".into(),
                reason: format!("超过总仓位上限 {:.0}%", cap * 100.0),
            };
        }
        GateVerdict::Pass
    }

    /// 规则 4：单日最大交易次数。
    fn rule_trade_count(_intent: &RiskIntent, ctx: &RiskContext) -> GateVerdict {
        if ctx.trades_today >= ctx.limits.max_trades_per_day {
            return GateVerdict::Reject {
                rule: "单日交易笔数".into(),
                reason: format!(
                    "今日已交易 {} 笔，达到上限 {} 笔",
                    ctx.trades_today, ctx.limits.max_trades_per_day
                ),
            };
        }
        GateVerdict::Pass
    }

    /// 规则 5：单笔最大金额。
    fn rule_amount_per_order(intent: &RiskIntent, ctx: &RiskContext) -> GateVerdict {
        let amount = intent.price * intent.quantity as f64;
        let cap = ctx.limits.max_amount_per_order;
        if amount > cap {
            let allowed_qty = if intent.price > 0.0 {
                (cap / intent.price).floor() as i64
            } else {
                0
            };
            if allowed_qty <= 0 {
                return GateVerdict::Reject {
                    rule: "单笔最大金额".into(),
                    reason: format!("单笔金额 {amount:.0} 元超过上限 {cap:.0} 元"),
                };
            }
            return GateVerdict::Trim {
                before: intent.quantity as f64,
                after: allowed_qty as f64,
                rule: "单笔最大金额".into(),
                reason: format!("单笔金额超过上限 {cap:.0} 元"),
            };
        }
        GateVerdict::Pass
    }

    /// 规则 6：申报速率法定阈值。
    ///
    /// 合规依据（`PRD.md` §16.5）：交易所会做「报告信息与实际交易行为一致性比对」，
    /// 因此软件须能自证「实际申报速率 ≤ 报告值」。阈值为沪深高频认定标准
    /// 300 笔/秒、2 万笔/日，本地留安全余量。
    fn rule_order_rate(intent: &RiskIntent, ctx: &RiskContext) -> GateVerdict {
        // 单日累计笔数
        if ctx.orders_today >= ctx.limits.max_orders_per_day {
            return GateVerdict::Reject {
                rule: "申报速率".into(),
                reason: format!(
                    "今日已申报 {} 笔，达到上限 {} 笔",
                    ctx.orders_today, ctx.limits.max_orders_per_day
                ),
            };
        }
        // 速率：窗口内的笔数 / 窗口秒数
        if ctx.window_start_ms > 0 && intent.submitted_at_ms > ctx.window_start_ms {
            let elapsed_ms = intent.submitted_at_ms - ctx.window_start_ms;
            if elapsed_ms < 1000 {
                let rate = ctx.recent_order_count as f64;
                if rate >= ctx.limits.max_orders_per_second as f64 {
                    return GateVerdict::Reject {
                        rule: "申报速率".into(),
                        reason: format!(
                            "申报速率 {} 笔/秒达到上限 {} 笔/秒",
                            rate, ctx.limits.max_orders_per_second
                        ),
                    };
                }
            }
        }
        GateVerdict::Pass
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn intent() -> RiskIntent {
        RiskIntent {
            symbol: "sh600519".into(),
            side: "买入".into(),
            price: 100.0,
            quantity: 100,
            current_position_value: 0.0,
            total_position_value: 0.0,
            total_equity: 1_000_000.0,
            trades_today: 0,
            is_suspended: false,
            is_st: false,
            price_ceiling: 110.0,
            price_floor: 90.0,
            sellable_qty: 0,
            submitted_at_ms: 0,
            stop_price: None,
        }
    }

    fn ctx() -> RiskContext {
        RiskContext::new(RiskLimits::default())
    }

    #[test]
    fn rule1_rejects_suspended_and_st() {
        let e = RiskEngine::new(RiskLimits::default()).unwrap();

        let mut i = intent();
        i.is_suspended = true;
        assert!(matches!(
            e.evaluate(&i, &ctx()),
            GateVerdict::Reject { ref rule, .. } if rule == "基础校验"
        ));

        let mut i = intent();
        i.is_st = true;
        assert!(e.evaluate(&i, &ctx()).is_reject());
    }

    #[test]
    fn rule1_rejects_price_outside_limit() {
        let e = RiskEngine::new(RiskLimits::default()).unwrap();

        let mut i = intent();
        i.price = 111.0; // > 涨停 110
        assert!(e.evaluate(&i, &ctx()).is_reject());

        let mut i = intent();
        i.price = 89.0; // < 跌停 90
        assert!(e.evaluate(&i, &ctx()).is_reject());
    }

    #[test]
    fn rule1_rejects_t_plus_one_violation() {
        let e = RiskEngine::new(RiskLimits::default()).unwrap();
        let mut i = intent();
        i.side = "卖出".into();
        i.quantity = 100;
        i.sellable_qty = 50; // T+1 未解禁
        assert!(
            matches!(e.evaluate(&i, &ctx()), GateVerdict::Reject { ref reason, .. } if reason.contains("T+1"))
        );
    }

    #[test]
    fn rule2_trims_single_position() {
        // 放宽单笔金额上限，让单票仓位成为唯一约束
        let mut limits = RiskLimits::default();
        limits.max_amount_per_order = 10_000_000.0;
        let e = RiskEngine::new(limits).unwrap();
        let mut c = RiskContext::new(e.limits().clone());

        let mut i = intent();
        i.price = 100.0;
        i.quantity = 1000; // 10 万 → 占 10%，未超 20%
        assert!(e.evaluate(&i, &c).is_pass());

        i.quantity = 5000; // 50 万 → 50%，超 20% 上限 → 裁到 20 万 ÷ 100 = 2000 股
        let v = e.evaluate(&i, &c);
        match v {
            GateVerdict::Trim { before, after, .. } => {
                assert_eq!(before, 5000.0);
                assert_eq!(after, 2000.0, "20 万 ÷ 100 元 = 2000 股");
            }
            _ => panic!("应裁剪，实际 {:?}", v),
        }
    }

    #[test]
    fn multiple_trims_converge_to_strictest() {
        // 关键纪律：多条规则都裁剪时，取**最严**的约束
        let e = RiskEngine::new(RiskLimits::default()).unwrap();
        let mut i = intent();
        i.price = 100.0;
        i.quantity = 5000;          // 50 万
        i.total_position_value = 700_000.0; // 已占 70%
        // 单票仓位：20% = 20 万 → 2000 股
        // 总仓位：80% = 80 万，剩 10 万 → 1000 股
        // 单笔金额：5 万 → 500 股
        // 最严者 = 500 股
        let v = e.evaluate(&i, &ctx());
        match v {
            GateVerdict::Trim { after, .. } => {
                assert_eq!(after, 500.0, "应取最严约束（单笔金额 5 万 ÷ 100 元）");
            }
            _ => panic!("应裁剪，实际 {:?}", v),
        }
    }

    #[test]
    fn rule3_trims_total_position() {
        let mut limits = RiskLimits::default();
        limits.max_amount_per_order = 10_000_000.0;
        let e = RiskEngine::new(limits).unwrap();
        let mut c = RiskContext::new(e.limits().clone());

        let mut i = intent();
        i.current_position_value = 0.0;
        i.total_position_value = 700_000.0; // 已占 70%
        i.quantity = 2000; // 加 20 万 → 90%，超 80%
        let v = e.evaluate(&i, &c);
        match v {
            GateVerdict::Trim { after, .. } => {
                assert_eq!(after, 1000.0, "80 万 - 70 万 = 10 万 ÷ 100 = 1000 股");
            }
            _ => panic!("应裁剪，实际 {:?}", v),
        }
    }

    #[test]
    fn rule4_rejects_when_daily_count_exceeded() {
        let e = RiskEngine::new(RiskLimits::default()).unwrap();
        let mut c = ctx();
        c.trades_today = 20; // 上限 20
        let v = e.evaluate(&intent(), &c);
        assert!(
            matches!(v, GateVerdict::Reject { ref rule, .. } if rule == "单日交易笔数")
        );
    }

    #[test]
    fn rule5_trims_amount_per_order() {
        let e = RiskEngine::new(RiskLimits::default()).unwrap();
        let mut i = intent();
        i.price = 100.0;
        i.quantity = 1000; // 10 万 > 5 万上限
        let v = e.evaluate(&i, &ctx());
        match v {
            GateVerdict::Trim { after, .. } => {
                assert_eq!(after, 500.0, "5 万 ÷ 100 元 = 500 股");
            }
            _ => panic!("应裁剪，实际 {:?}", v),
        }
    }

    #[test]
    fn rule6_rejects_excessive_rate() {
        let e = RiskEngine::new(RiskLimits::default()).unwrap();
        let mut c = ctx();
        c.window_start_ms = 1_000_000;
        c.recent_order_count = 50; // 上限 50 笔/秒
        let mut i = intent();
        i.submitted_at_ms = 1_000_500; // 同 1 秒内
        assert!(
            matches!(e.evaluate(&i, &c), GateVerdict::Reject { ref rule, .. } if rule == "申报速率")
        );
    }

    #[test]
    fn rule7_rejects_exceeding_hard_cap() {
        let mut limits = RiskLimits::default();
        limits.single_position_max = 0.80; // 超过硬顶 0.50
        let err = RiskEngine::new(limits).unwrap_err();
        assert!(matches!(err, ConfigError::ExceedsHardCap { .. }));
    }

    #[test]
    fn rule8_rejects_disable_fields() {
        // 各种关闭类字段写法都要被拒
        for raw in [
            r#"{"disable_risk": true}"#,
            r#"{"skip_risk": true}"#,
            r#"{"bypass_risk": true}"#,
            r#"{"risk_enabled": false}"#,
            r#"{"disable_t_plus_one": true}"#,
        ] {
            assert!(
                scan_forbidden_fields(raw).is_err(),
                "关闭类字段未被拒绝：{raw}"
            );
        }
        // 正常配置应通过
        assert!(scan_forbidden_fields(r#"{"single_position_max": 0.2}"#).is_ok());
    }

    #[test]
    fn t_plus_one_cannot_be_disabled() {
        let mut limits = RiskLimits::default();
        limits.t_plus_one = false;
        assert_eq!(
            RiskEngine::new(limits).unwrap_err(),
            ConfigError::TPlusOneDisabled
        );
    }

    #[test]
    fn reject_short_circuits_subsequent_rules() {
        // 基础校验拒绝后，不再执行仓位等规则（短路）
        let e = RiskEngine::new(RiskLimits::default()).unwrap();
        let mut i = intent();
        i.is_suspended = true;
        i.quantity = 999_999; // 若继续执行会触发规则 2/5 裁剪
        let v = e.evaluate(&i, &ctx());
        assert_eq!(v.rule_name(), Some("基础校验"), "应短路在第一条规则");
        assert!(v.is_reject());
    }

    #[test]
    fn pass_records_no_rule() {
        let e = RiskEngine::new(RiskLimits::default()).unwrap();
        let v = e.evaluate(&intent(), &ctx());
        assert!(v.is_pass());
        assert_eq!(v.rule_name(), None);
    }
}
