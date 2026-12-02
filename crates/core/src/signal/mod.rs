//! L1 实时信号层（T-5.9 / AC-41）。
//!
//! **纪律**：本模块是纯计算层——
//!   - 零网络调用、零 LLM 调用（这是 L1 与 L2 的分界线）
//!   - 快照更新后自动重算，全市场 500 标的 ≤ 50 ms
//!   - 数值计算下沉 C++ 内核，Rust 只做编排

use crate::factor::reference;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// 单标的信号。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SignalSide {
    Buy,
    Sell,
    Hold,
}

impl SignalSide {
    pub fn label(&self) -> &'static str {
        match self {
            SignalSide::Buy => "买入",
            SignalSide::Sell => "卖出",
            SignalSide::Hold => "观望",
        }
    }
}

/// 单标的信号结果。
#[derive(Debug, Clone)]
pub struct SignalResult {
    pub symbol: String,
    pub side: SignalSide,
    /// 决策依据的因子值（可手读）
    pub ma_fast: f64,
    pub ma_slow: f64,
    pub rsi: f64,
    pub confidence: f64,
}

/// 行情快照输入（L1 只接受已就绪的时点数据，不主动拉取）。
#[derive(Debug, Clone)]
pub struct PriceSnapshot {
    pub symbol: String,
    /// 收盘价序列（最新在末位）
    pub closes: Vec<f64>,
}

/// L1 信号引擎。
#[derive(Debug)]
pub struct SignalEngine {
    fast: usize,
    slow: usize,
    /// 上次重算耗时（用于 AC-41 自检）
    pub last_elapsed: Duration,
}

impl SignalEngine {
    pub fn new(fast: usize, slow: usize) -> Result<Self, String> {
        if fast == 0 || slow == 0 || fast >= slow {
            return Err("快线周期必须小于慢线周期且均大于 0".into());
        }
        Ok(Self {
            fast,
            slow,
            last_elapsed: Duration::ZERO,
        })
    }

    /// 全市场重算。
    ///
    /// 性能：500 标的 × 120 根 K 线，目标 ≤ 50 ms。
    pub fn recompute_all(&mut self, snapshots: &[PriceSnapshot]) -> BTreeMap<String, SignalResult> {
        let start = Instant::now();
        let mut out = BTreeMap::new();

        for snap in snapshots {
            let n = snap.closes.len();
            if n < self.slow {
                // 数据不足 → 观望（不臆测）
                out.insert(
                    snap.symbol.clone(),
                    SignalResult {
                        symbol: snap.symbol.clone(),
                        side: SignalSide::Hold,
                        ma_fast: 0.0,
                        ma_slow: 0.0,
                        rsi: 0.0,
                        confidence: 0.0,
                    },
                );
                continue;
            }

            let ma_fast = mean(&snap.closes[n - self.fast..]);
            let ma_slow = mean(&snap.closes[n - self.slow..]);
            let rsi = reference::rsi(&snap.closes, n, 14);

            // 决策：快线上穿慢线且 RSI 未超买 → 买入；下穿且 RSI 未超卖 → 卖出
            let side = if ma_fast > ma_slow && rsi < 70.0 {
                SignalSide::Buy
            } else if ma_fast < ma_slow && rsi > 30.0 {
                SignalSide::Sell
            } else {
                SignalSide::Hold
            };

            // 置信度：均线偏离 + RSI 极端程度
            let spread = (ma_fast - ma_slow).abs() / ma_slow.max(1e-9);
            let confidence = (spread * 20.0 + (rsi - 50.0).abs() / 100.0).min(1.0);

            out.insert(
                snap.symbol.clone(),
                SignalResult {
                    symbol: snap.symbol.clone(),
                    side,
                    ma_fast,
                    ma_slow,
                    rsi,
                    confidence,
                },
            );
        }

        self.last_elapsed = start.elapsed();
        out
    }

    /// 全市场重算耗时是否达标（AC-41）。
    pub fn within_budget(&self) -> bool {
        self.last_elapsed <= Duration::from_millis(50)
    }
}

fn mean(xs: &[f64]) -> f64 {
    if xs.is_empty() {
        0.0
    } else {
        xs.iter().sum::<f64>() / xs.len() as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_periods_rejected() {
        assert!(SignalEngine::new(0, 20).is_err());
        assert!(SignalEngine::new(20, 20).is_err());
        assert!(SignalEngine::new(30, 20).is_err());
        assert!(SignalEngine::new(5, 20).is_ok());
    }

    #[test]
    fn insufficient_data_yields_hold() {
        let mut e = SignalEngine::new(5, 20).unwrap();
        let snaps = vec![PriceSnapshot {
            symbol: "sh600519".into(),
            closes: vec![100.0; 10],
        }];
        let r = e.recompute_all(&snaps);
        assert_eq!(r["sh600519"].side, SignalSide::Hold);
    }

    #[test]
    fn uptrend_yields_buy() {
        let mut e = SignalEngine::new(5, 20).unwrap();
        // 震荡上行：涨 1.5 / 跌 1.0 交替，净上行但 RSI≈60（不超买）
        // 纯等差序列 RSI=100 会被正确判为超买 → Hold
        let closes: Vec<f64> = (0..80)
            .scan(100.0, |p, i| {
                *p += if i % 2 == 0 { 1.5 } else { -1.0 };
                Some(*p)
            })
            .collect();
        let snaps = vec![PriceSnapshot {
            symbol: "sh600519".into(),
            closes,
        }];
        let r = e.recompute_all(&snaps);
        assert_eq!(r["sh600519"].side, SignalSide::Buy);
    }

    #[test]
    fn market_wide_recompute_within_50ms() {
        let mut e = SignalEngine::new(5, 20).unwrap();
        let snaps: Vec<PriceSnapshot> = (0..500)
            .map(|i| PriceSnapshot {
                symbol: format!("sh60{i:04}"),
                closes: (0..120).map(|j| 10.0 + j as f64 + i as f64 * 0.01).collect(),
            })
            .collect();
        let r = e.recompute_all(&snaps);
        assert_eq!(r.len(), 500);
        assert!(
            e.within_budget(),
            "500 标的重算耗时 {:?} > 50ms",
            e.last_elapsed
        );
    }
}
