//! 费用模型（FR-3.4）。
//!
//! 佣金：双边，最低 5 元
//! 印花税：卖出 0.05%
//! 过户费：双向 0.001%
//!
//! 口径与上游一致（`docs/research/竞品分析与合规调研底稿.md`）。

/// 费率配置。
#[derive(Debug, Clone, Copy)]
pub struct FeeConfig {
    /// 佣金费率（万分之几 → 实际比例）
    pub commission_rate: f64,
    /// 最低佣金（元）
    pub commission_min: f64,
    /// 印花税率（卖出方向）
    pub stamp_tax_rate: f64,
    /// 过户费率（双向）
    pub transfer_fee_rate: f64,
}

impl Default for FeeConfig {
    fn default() -> Self {
        // 默认：佣金万 2.5（0.025%），最低 5 元；印花税 0.05%；过户费 0.001%
        FeeConfig {
            commission_rate: 0.00025,
            commission_min: 5.0,
            stamp_tax_rate: 0.0005,
            transfer_fee_rate: 0.00001,
        }
    }
}

/// 单笔成交的费用明细。
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FeeBreakdown {
    /// 成交金额（不含费）
    pub amount: f64,
    /// 佣金
    pub commission: f64,
    /// 印花税
    pub stamp_tax: f64,
    /// 过户费
    pub transfer_fee: f64,
}

impl FeeBreakdown {
    /// 费用合计。
    pub fn total(&self) -> f64 {
        self.commission + self.stamp_tax + self.transfer_fee
    }

    /// 含费总额（买入时为实际支出）。
    pub fn total_with_fee(&self, is_buy: bool) -> f64 {
        if is_buy {
            self.amount + self.total()
        } else {
            self.amount - self.total()
        }
    }
}

/// 费用模型。
#[derive(Debug, Clone)]
pub struct FeeModel {
    config: FeeConfig,
}

impl Default for FeeModel {
    fn default() -> Self {
        FeeModel {
            config: FeeConfig::default(),
        }
    }
}

impl FeeModel {
    pub fn new(config: FeeConfig) -> Self {
        FeeModel { config }
    }

    /// 计算单笔费用。
    pub fn compute(&self, price: f64, quantity: i64, is_buy: bool) -> FeeBreakdown {
        let amount = price * quantity as f64;

        // 佣金：双边，最低 5 元
        let mut commission = amount * self.config.commission_rate;
        if commission < self.config.commission_min {
            commission = self.config.commission_min;
        }

        // 印花税：仅卖出
        let stamp_tax = if is_buy {
            0.0
        } else {
            amount * self.config.stamp_tax_rate
        };

        // 过户费：双向
        let transfer_fee = amount * self.config.transfer_fee_rate;

        FeeBreakdown {
            amount,
            commission,
            stamp_tax,
            transfer_fee,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commission_respects_minimum() {
        let m = FeeModel::default();
        // 小额成交：佣金取最低 5 元
        let f = m.compute(10.0, 100, true);
        assert_eq!(f.commission, 5.0);
    }

    #[test]
    fn commission_uses_rate_for_large_amount() {
        let m = FeeModel::default();
        // 100 万 × 10 元 = 100 万金额 → 佣金 250 元
        let f = m.compute(10.0, 100_000, true);
        assert!((f.commission - 250.0).abs() < 1e-9, "实际 {}", f.commission);
    }

    #[test]
    fn stamp_tax_only_on_sell() {
        let m = FeeModel::default();
        let buy = m.compute(10.0, 10_000, true);
        let sell = m.compute(10.0, 10_000, false);
        assert_eq!(buy.stamp_tax, 0.0);
        assert!((sell.stamp_tax - 50.0).abs() < 1e-9, "0.05% × 100000 = 50");
    }

    #[test]
    fn transfer_fee_is_bidirectional() {
        let m = FeeModel::default();
        let buy = m.compute(10.0, 10_000, true);
        let sell = m.compute(10.0, 10_000, false);
        assert!(buy.transfer_fee > 0.0);
        assert!((buy.transfer_fee - sell.transfer_fee).abs() < 1e-12);
        assert!((buy.transfer_fee - 1.0).abs() < 1e-9, "0.001% × 100000 = 1");
    }

    #[test]
    fn total_with_fee_direction() {
        let m = FeeModel::default();
        let f = m.compute(10.0, 1_000, true);
        assert!(f.total_with_fee(true) > f.amount);
        let f = m.compute(10.0, 1_000, false);
        assert!(f.total_with_fee(false) < f.amount);
    }
}
