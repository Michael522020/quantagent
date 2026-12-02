//! 数据层。
//!
//! 模块划分：
//!   client    —— westock CLI 调用（强制 `--json`）
//!   cache     —— 缓存分片与断点续采
//!   symbol    —— 标的解析（含注入防护）
//!   snapshot  —— 快照机制与点时三元组
//!   sentiment —— 舆情采集与因子映射

pub mod cache;
pub mod client;
pub mod sentiment;
pub mod snapshot;
pub mod symbol;

pub use cache::{Cache, DailyBar, ShardCoverage};
pub use client::{DataError, WestockClient};
pub use sentiment::{
    rating_to_score, EventCategory, SentimentCollector, SentimentSource,
};
pub use snapshot::{now_iso, PointInTime, Snapshot};
pub use symbol::{match_by_name, normalize_code, validate_code, NameMatch, SymbolInfo};
