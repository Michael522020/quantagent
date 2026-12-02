//! Agent 编排模块。
//!
//! 纪律：
//!   - 三 Agent 并行，单个失败不影响其他（FR-4.2.1）
//!   - 意图必须引用具体指标，否则拒绝（FR-4.1.4）

pub mod llm;
pub mod orchestrator;

pub use llm::{LlmClient, LlmConfig, LlmError, Message};
pub use orchestrator::{
    idempotency_key, parse_intent, validate_intent, AgentOrchestrator, AgentRole, AgentTrace,
    AggregatedDecision, DecisionContext, IntentValidationError, MarketBrief, PromptRegistry,
    TradeIntent, TradeSide,
};
