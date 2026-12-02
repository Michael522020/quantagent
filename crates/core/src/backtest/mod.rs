//! 回测模块。
//!
//! 纪律（D-6）：回测与模拟盘共用同一撮合与费用实现。

pub mod cost;
pub mod engine;
pub mod indicators;
pub mod metrics;
pub mod report;
pub mod rules;
pub mod strategies;

pub use cost::{FeeBreakdown, FeeConfig, FeeModel};
pub use engine::{
    BacktestConfig, BacktestEngine, BacktestResult, FactorTable, FactorTableByDate, Fill, Order,
    OrderIntent, OrderStatus, QuoteTableByDate, Side, MaCrossStrategy, Strategy, StrategyContext,
};
pub use metrics::{compute, Metric, PerfInput, Performance};
pub use report::{export_csv, export_html, Row};
pub use indicators::{build_history, drawdown_from_high, HistoryBar, SymbolHistory};
pub use rules::{Board, PositionState, QuoteSnapshot, RuleEngine, RuleVerdict};
pub use strategies::{
    CanslimTechStrategy, DarvasStrategy, ElderDualStrategy, GranvilleStrategy, TurtleStrategy,
    rs_percentiles, weekly_closes,
};
