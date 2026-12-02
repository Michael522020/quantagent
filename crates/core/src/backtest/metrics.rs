//! 绩效指标（FR-3.5）。
//!
//! **关键纪律（FR-3.5.1）**：成交笔数 < 30 时，统计指标显示「样本不足」，
//! **不得填 0**——填 0 会被误读为「表现极差」。

use serde::{Deserialize, Serialize};

/// 可能为空的指标值。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Metric {
    /// 有效值
    Value(f64),
    /// 样本不足，无法计算
    Insufficient { needed: usize, actual: usize },
}

impl Metric {
    pub fn value(&self) -> Option<f64> {
        match self {
            Metric::Value(v) => Some(*v),
            Metric::Insufficient { .. } => None,
        }
    }

    pub fn is_insufficient(&self) -> bool {
        matches!(self, Metric::Insufficient { .. })
    }

    /// 显示文本（中文）。
    pub fn display(&self) -> String {
        match self {
            Metric::Value(v) => format!("{v:.4}"),
            Metric::Insufficient { needed, actual } => {
                format!("样本不足（{actual}/{needed}）")
            }
        }
    }
}

/// 绩效指标集合。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Performance {
    /// 成交笔数
    pub trade_count: usize,
    /// 年化收益率
    pub annualized_return: Metric,
    /// 夏普比率
    pub sharpe: Metric,
    /// 最大回撤（正数表示回撤幅度）
    pub max_drawdown: Metric,
    /// 卡玛比率（年化收益 / 最大回撤）
    pub calmar: Metric,
    /// 胜率
    pub win_rate: Metric,
    /// 盈亏比（平均盈利 / 平均亏损）
    pub profit_loss_ratio: Metric,
    /// 换手率
    pub turnover: Metric,
    /// 未成交笔数
    pub unfilled_count: usize,
}

/// 计算绩效。
///
/// 样本不足阈值 30 笔（FR-3.5.1）。
pub const MIN_TRADES_FOR_STATS: usize = 30;

/// 无风险年化利率（默认 2%）。
const RISK_FREE_RATE: f64 = 0.02;

/// 一年交易日数。
const TRADING_DAYS_PER_YEAR: f64 = 252.0;

/// 绩效计算输入。
pub struct PerfInput {
    /// 净值序列（按时间升序）
    pub equity_curve: Vec<f64>,
    /// 每笔成交的盈亏
    pub trade_pnls: Vec<f64>,
    /// 总成交金额
    pub total_turnover: f64,
    /// 平均总资产
    pub avg_equity: f64,
    /// 未成交笔数
    pub unfilled_count: usize,
}

/// 计算绩效指标。
pub fn compute(input: &PerfInput) -> Performance {
    let n = input.trade_pnls.len();
    let insufficient = n < MIN_TRADES_FOR_STATS;

    // 年化收益：按净值曲线首尾计算
    let annualized = if input.equity_curve.len() >= 2 {
        let first = input.equity_curve[0];
        let last = *input.equity_curve.last().unwrap();
        if first > 0.0 && last > 0.0 {
            let years = (input.equity_curve.len() as f64 - 1.0) / TRADING_DAYS_PER_YEAR;
            if years > 0.0 {
                Some((last / first).powf(1.0 / years) - 1.0)
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    // 最大回撤
    let max_dd = compute_max_drawdown(&input.equity_curve);

    // 夏普：日收益的均值/标准差 × √252
    let sharpe = compute_sharpe(&input.equity_curve);

    // 卡玛：年化 / 最大回撤
    let calmar = match (annualized, max_dd) {
        (Some(a), Some(dd)) if dd > 1e-12 => Some(a / dd),
        _ => None,
    };

    // 胜率
    let win_rate = if n > 0 {
        let wins = input.trade_pnls.iter().filter(|p| **p > 0.0).count();
        Some(wins as f64 / n as f64)
    } else {
        None
    };

    // 盈亏比
    let pl_ratio = compute_profit_loss_ratio(&input.trade_pnls);

    // 换手率：总成交额 / 平均资产
    let turnover = if input.avg_equity > 0.0 {
        Some(input.total_turnover / input.avg_equity)
    } else {
        None
    };

    // 样本不足时**所有统计指标一律标记为 Insufficient**（FR-3.5.1）。
    //
    // 关键：不是「算不出才标记」，而是「样本不足就不给数」——
    // 否则 5 笔交易算出的 60% 胜率会被误读成有统计意义的结论。
    fn wrap(
        v: Option<f64>,
        insufficient: bool,
        actual: usize,
    ) -> Metric {
        if insufficient {
            Metric::Insufficient {
                needed: MIN_TRADES_FOR_STATS,
                actual,
            }
        } else {
            match v {
                Some(x) => Metric::Value(x),
                None => Metric::Insufficient {
                    needed: MIN_TRADES_FOR_STATS,
                    actual,
                },
            }
        }
    }

    Performance {
        trade_count: n,
        annualized_return: wrap(annualized, insufficient, n),
        sharpe: wrap(sharpe, insufficient, n),
        max_drawdown: wrap(max_dd, insufficient, n),
        calmar: wrap(calmar, insufficient, n),
        win_rate: wrap(win_rate, insufficient, n),
        profit_loss_ratio: wrap(pl_ratio, insufficient, n),
        turnover: wrap(turnover, insufficient, n),
        unfilled_count: input.unfilled_count,
    }
}

/// 最大回撤（返回正数）。
pub fn compute_max_drawdown(equity: &[f64]) -> Option<f64> {
    if equity.len() < 2 {
        return None;
    }
    let mut peak = equity[0];
    let mut max_dd = 0.0f64;
    for &v in equity {
        if v > peak {
            peak = v;
        }
        if peak > 0.0 {
            let dd = (peak - v) / peak;
            if dd > max_dd {
                max_dd = dd;
            }
        }
    }
    Some(max_dd)
}

/// 夏普比率。
pub fn compute_sharpe(equity: &[f64]) -> Option<f64> {
    if equity.len() < 3 {
        return None;
    }
    let mut rets = Vec::with_capacity(equity.len() - 1);
    for i in 1..equity.len() {
        if equity[i - 1] <= 0.0 {
            return None;
        }
        rets.push(equity[i] / equity[i - 1] - 1.0);
    }
    if rets.len() < 2 {
        return None;
    }
    let mean: f64 = rets.iter().sum::<f64>() / rets.len() as f64;
    let var: f64 = rets.iter().map(|r| (r - mean).powi(2)).sum::<f64>()
        / (rets.len() as f64 - 1.0);
    let sd = var.sqrt();
    if sd < 1e-12 {
        return None;
    }
    let daily_rf = RISK_FREE_RATE / TRADING_DAYS_PER_YEAR;
    Some((mean - daily_rf) / sd * TRADING_DAYS_PER_YEAR.sqrt())
}

/// 盈亏比：平均盈利 / 平均亏损（绝对值）。
pub fn compute_profit_loss_ratio(pnls: &[f64]) -> Option<f64> {
    let wins: Vec<f64> = pnls.iter().copied().filter(|p| *p > 0.0).collect();
    let losses: Vec<f64> = pnls.iter().copied().filter(|p| *p < 0.0).collect();
    if wins.is_empty() || losses.is_empty() {
        return None;
    }
    let avg_win: f64 = wins.iter().sum::<f64>() / wins.len() as f64;
    let avg_loss: f64 = losses.iter().sum::<f64>() / losses.len() as f64;
    if avg_loss == 0.0 {
        return None;
    }
    Some(avg_win / avg_loss.abs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insufficient_sample_marks_metrics_as_insufficient() {
        let input = PerfInput {
            equity_curve: vec![100000.0, 101000.0],
            trade_pnls: vec![100.0; 5], // 远少于 30
            total_turnover: 50000.0,
            avg_equity: 100000.0,
            unfilled_count: 3,
        };
        let p = compute(&input);
        assert_eq!(p.trade_count, 5);
        assert!(p.sharpe.is_insufficient(), "样本不足时夏普须标记");
        assert!(p.win_rate.is_insufficient());
        assert!(p.max_drawdown.is_insufficient());
        // 显示文本须含「样本不足」且不含数字 0
        assert!(p.sharpe.display().contains("样本不足"));
        assert!(!p.sharpe.display().starts_with('0'));
    }

    #[test]
    fn sufficient_sample_produces_values() {
        let mut equity = vec![100000.0];
        let mut pnls = Vec::new();
        for i in 0..40 {
            let pnl = if i % 2 == 0 { 200.0 } else { -100.0 };
            pnls.push(pnl);
            equity.push(*equity.last().unwrap() + pnl);
        }
        let input = PerfInput {
            equity_curve: equity,
            trade_pnls: pnls,
            total_turnover: 1_000_000.0,
            avg_equity: 100000.0,
            unfilled_count: 0,
        };
        let p = compute(&input);
        assert_eq!(p.trade_count, 40);
        assert!(!p.sharpe.is_insufficient());
        assert_eq!(p.win_rate.value(), Some(0.5));
        assert_eq!(p.profit_loss_ratio.value(), Some(2.0));
    }

    #[test]
    fn max_drawdown_calculation() {
        let equity = vec![100.0, 120.0, 90.0, 110.0];
        let dd = compute_max_drawdown(&equity).unwrap();
        assert!((dd - 0.25).abs() < 1e-9, "从 120 跌到 90 = 25%");
    }

    #[test]
    fn sharpe_of_flat_curve_is_none() {
        let equity = vec![100.0; 10];
        assert!(compute_sharpe(&equity).is_none(), "无波动时夏普无定义");
    }

    #[test]
    fn profit_loss_ratio_needs_both_sides() {
        assert!(compute_profit_loss_ratio(&[100.0, 200.0]).is_none());
        assert!(compute_profit_loss_ratio(&[-100.0, -50.0]).is_none());
    }
}
