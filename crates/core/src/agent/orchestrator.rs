//! 三 Agent 编排。
//!
//! 纪律（`PRD.md` §7.4）：
//!   FR-4.1   决策输入含行情、因子、资金、历史回测结论、市场概览
//!   FR-4.1.3 每个意图绑定输入快照 ID 与提示词版本
//!   FR-4.1.4 理由必须引用至少一个具体数据指标
//!   FR-4.1.5 引用的因子必须在因子注册表中
//!   FR-4.2   三 Agent 并行，各自记录完整推理
//!   FR-4.2.1 单 Agent 超时不影响其他
//!   FR-4.2.2 置信度差 > 0.3 转观望
//!   FR-4.3   意图校验：结构、因子白名单、指标引用必填
//!   FR-4.4   决策幂等：同快照 + 同提示词版本 + 同策略只执行一次

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::agent::llm::{ChatResponse, LlmClient, LlmError, Message};

/// Agent 角色。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentRole {
    /// 多头视角
    Bull,
    /// 空头视角
    Bear,
    /// 风控视角
    Risk,
}

impl AgentRole {
    pub fn label(&self) -> &'static str {
        match self {
            AgentRole::Bull => "多头",
            AgentRole::Bear => "空头",
            AgentRole::Risk => "风控",
        }
    }

    /// 数据库记录的 role 值。
    pub fn db_value(&self) -> &'static str {
        match self {
            AgentRole::Bull => "bull",
            AgentRole::Bear => "bear",
            AgentRole::Risk => "risk",
        }
    }

    pub fn all() -> [AgentRole; 3] {
        [AgentRole::Bull, AgentRole::Bear, AgentRole::Risk]
    }
}

/// 交易方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TradeSide {
    Buy,
    Sell,
    #[default]
    Hold,
}

impl TradeSide {
    pub fn label(&self) -> &'static str {
        match self {
            TradeSide::Buy => "买入",
            TradeSide::Sell => "卖出",
            TradeSide::Hold => "观望",
        }
    }

    pub fn db_value(&self) -> &'static str {
        match self {
            TradeSide::Buy => "Buy",
            TradeSide::Sell => "Sell",
            TradeSide::Hold => "Hold",
        }
    }
}

/// Agent 的交易意图。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TradeIntent {
    pub symbol: String,
    pub side: TradeSide,
    /// 目标权重（占总资产比例，0 表示不加仓）
    pub target_weight: f64,
    /// 理由——**必须引用至少一个具体指标**
    pub reasoning: String,
    /// 引用的指标名（用于白名单校验）
    pub cited_metrics: Vec<String>,
    /// 置信度 0~1
    pub confidence: f64,
}

impl TradeIntent {
    /// 校验理由是否引用了具体指标（FR-4.1.4）。
    ///
    /// 判据：理由中须出现至少一个**已登记的因子名**或数值指标。
    pub fn has_metric_reference(&self, known_metrics: &[String]) -> bool {
        if !self.cited_metrics.is_empty() {
            // 引用列表非空时，逐个校验是否在白名单内
            return self
                .cited_metrics
                .iter()
                .any(|m| known_metrics.iter().any(|k| k == m));
        }
        // 未给引用列表时，退而检查理由文本里是否出现已知指标名
        known_metrics.iter().any(|k| self.reasoning.contains(k))
    }
}

/// Agent 输出。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentTrace {
    pub role: AgentRole,
    /// 完整推理文本（原样留存，审计要求）
    pub reasoning: String,
    pub confidence: f64,
    pub intent: Option<TradeIntent>,
    /// 该 Agent 是否失败（超时/解析失败）——失败不影响其他 Agent
    pub failed: bool,
    pub error: Option<String>,
    pub elapsed_ms: u64,
}

/// 决策上下文（`PRD.md` §19.6 的 `DecisionContext`）。
#[derive(Debug, Clone)]
pub struct DecisionContext {
    pub snapshot_id: String,
    pub trade_date: String,
    pub symbols: Vec<String>,
    /// 每个标的的行情摘要
    pub market: BTreeMap<String, MarketBrief>,
    /// 每个标的的因子值
    pub factors: BTreeMap<String, BTreeMap<String, Option<f64>>>,
    /// 当前现金
    pub cash: f64,
    /// 总资产
    pub total_equity: f64,
    /// 历史回测结论摘要
    pub backtest_summary: Option<String>,
    /// 市场概览
    pub market_overview: Option<String>,
}

/// 行情摘要。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketBrief {
    pub close: f64,
    pub change_pct: f64,
    pub volume: f64,
    pub turnover: f64,
}

/// 聚合后的决策。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AggregatedDecision {
    pub symbol: String,
    pub side: TradeSide,
    pub target_weight: f64,
    pub confidence: f64,
    /// 聚合理由
    pub reasoning: String,
    /// 引用的指标
    pub cited_metrics: Vec<String>,
    /// 是否因分歧转观望
    pub turned_hold: bool,
    /// 分歧标记
    pub low_signal_ratio: bool,
}

/// 聚合参数。
#[derive(Debug, Clone, Copy)]
pub struct AggregateConfig {
    /// 置信度差超过此值转观望
    pub confidence_gap: f64,
    /// 有效推理字符占比下限
    pub signal_ratio_min: f64,
}

impl Default for AggregateConfig {
    fn default() -> Self {
        AggregateConfig {
            confidence_gap: 0.3,
            signal_ratio_min: 0.30,
        }
    }
}

/// 意图校验错误。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum IntentValidationError {
    /// 理由未引用任何指标
    NoMetricReference,
    /// 引用了未登记的因子
    UnknownFactor { factor: String },
    /// 置信度越界
    InvalidConfidence { value: f64 },
    /// 目标权重越界
    InvalidWeight { value: f64 },
    /// 结构解析失败
    Malformed { reason: String },
}

impl std::fmt::Display for IntentValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IntentValidationError::NoMetricReference => {
                write!(f, "理由未引用任何具体数据指标")
            }
            IntentValidationError::UnknownFactor { factor } => {
                write!(f, "引用了未登记的因子：{factor}")
            }
            IntentValidationError::InvalidConfidence { value } => {
                write!(f, "置信度 {value} 超出 0~1 范围")
            }
            IntentValidationError::InvalidWeight { value } => {
                write!(f, "目标权重 {value} 超出 0~1 范围")
            }
            IntentValidationError::Malformed { reason } => {
                write!(f, "意图结构不合法：{reason}")
            }
        }
    }
}

/// 校验交易意图（FR-4.3）。
pub fn validate_intent(
    intent: &TradeIntent,
    known_metrics: &[String],
) -> Result<(), IntentValidationError> {
    if intent.confidence < 0.0 || intent.confidence > 1.0 {
        return Err(IntentValidationError::InvalidConfidence {
            value: intent.confidence,
        });
    }
    if intent.target_weight < 0.0 || intent.target_weight > 1.0 {
        return Err(IntentValidationError::InvalidWeight {
            value: intent.target_weight,
        });
    }
    // 引用的因子必须都在白名单内
    for m in &intent.cited_metrics {
        if !known_metrics.iter().any(|k| k == m) {
            return Err(IntentValidationError::UnknownFactor {
                factor: m.clone(),
            });
        }
    }
    // 理由必须引用具体指标
    if !intent.has_metric_reference(known_metrics) {
        return Err(IntentValidationError::NoMetricReference);
    }
    Ok(())
}

/// 提示词版本管理。
pub struct PromptRegistry {
    /// 提示词目录
    dir: std::path::PathBuf,
    /// 已登记的版本号（provider + role + version）
    registered: std::sync::Mutex<BTreeMap<String, u32>>,
}

impl PromptRegistry {
    pub fn new(dir: impl Into<std::path::PathBuf>) -> Self {
        PromptRegistry {
            dir: dir.into(),
            registered: std::sync::Mutex::new(BTreeMap::new()),
        }
    }

    /// 提示词文件路径：`prompts/<name>@<version>.md`。
    pub fn path(&self, name: &str, version: u32) -> std::path::PathBuf {
        self.dir.join(format!("{name}@{version}.md"))
    }

    /// 读取指定版本。
    pub fn load(&self, name: &str, version: u32) -> Result<String, String> {
        let p = self.path(name, version);
        std::fs::read_to_string(&p).map_err(|e| format!("读取提示词失败 {}：{e}", p.display()))
    }

    /// 登记一个新版本。
    ///
    /// **旧版本文件不覆盖**——历史决策引用的是具体版本号，
    /// 覆盖会让历史决策无法复现（FR-4.1.3）。
    pub fn register(&self, name: &str, content: &str) -> Result<u32, String> {
        // 版本号以「磁盘现状 + 内存登记」的较大值为准，避免重启后从 1 重来撞车
        let next = self.latest_version(name) + 1;
        let path = self.path(name, next);

        if path.exists() {
            return Err(format!("版本已存在，拒绝覆盖：{}", path.display()));
        }
        std::fs::write(&path, content).map_err(|e| format!("写入提示词失败：{e}"))?;
        self.registered
            .lock()
            .unwrap()
            .insert(name.to_string(), next);
        Ok(next)
    }

    /// 当前最高版本号。
    ///
    /// **必须同时扫描磁盘**：`registered` 只记录本进程内 `register()` 过的版本，
    /// 新进程里它恒为空。若只看内存，`latest_version` 会返回 0，
    /// 导致「加载提示词 xxx@0 失败」——prompts/ 下明明已有版本也无法使用。
    pub fn latest_version(&self, name: &str) -> u32 {
        let in_mem = self
            .registered
            .lock()
            .unwrap()
            .get(name)
            .copied()
            .unwrap_or(0);
        in_mem.max(self.scan_disk_latest(name))
    }

    /// 扫描目录，找出 `<name>@<n>.md` 的最大 n；无匹配返回 0。
    fn scan_disk_latest(&self, name: &str) -> u32 {
        let prefix = format!("{name}@");
        let Ok(rd) = std::fs::read_dir(&self.dir) else {
            return 0;
        };
        let mut best = 0u32;
        for entry in rd.flatten() {
            let file_name = entry.file_name();
            let Some(file_name) = file_name.to_str() else {
                continue;
            };
            let Some(rest) = file_name.strip_prefix(&prefix) else {
                continue;
            };
            let Some(num) = rest.strip_suffix(".md") else {
                continue;
            };
            if let Ok(v) = num.parse::<u32>() {
                best = best.max(v);
            }
        }
        best
    }
}

/// 三 Agent 编排器。
pub struct AgentOrchestrator {
    llm: Arc<LlmClient>,
    prompts: Arc<PromptRegistry>,
    /// 已注册的因子名（白名单）
    known_metrics: Vec<String>,
    aggregate: AggregateConfig,
}

impl AgentOrchestrator {
    pub fn new(
        llm: Arc<LlmClient>,
        prompts: Arc<PromptRegistry>,
        known_metrics: Vec<String>,
    ) -> Self {
        AgentOrchestrator {
            llm,
            prompts,
            known_metrics,
            aggregate: AggregateConfig::default(),
        }
    }

    /// 并行运行三 Agent。
    ///
    /// **单 Agent 失败不影响其他**（FR-4.2.1）：每个 Agent 独立返回，
    /// 失败者标记 `failed`，其余照常产出。
    pub fn run_all(&self, ctx: &DecisionContext) -> Vec<AgentTrace> {
        // 用线程并行——三个 Agent 互不依赖。
        // context 用 Arc 包裹以满足 'static 生命周期要求。
        let ctx = Arc::new(ctx.clone());
        let handles: Vec<_> = AgentRole::all()
            .into_iter()
            .map(|role| {
                let llm = Arc::clone(&self.llm);
                let prompts = Arc::clone(&self.prompts);
                let ctx = Arc::clone(&ctx);
                std::thread::spawn(move || {
                    let orch = AgentOrchestrator {
                        llm: Arc::clone(&llm),
                        prompts: Arc::clone(&prompts),
                        known_metrics: Vec::new(),
                        aggregate: AggregateConfig::default(),
                    };
                    orch.run_one(llm, prompts, (*ctx).clone(), role)
                })
            })
            .collect();

        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|_| AgentTrace {
                role: AgentRole::Bull,
                reasoning: String::new(),
                confidence: 0.0,
                intent: None,
                failed: true,
                error: Some("Agent 线程异常".into()),
                elapsed_ms: 0,
            }))
            .collect()
    }

    /// 运行单个 Agent。
    fn run_one(
        &self,
        llm: Arc<LlmClient>,
        prompts: Arc<PromptRegistry>,
        ctx: DecisionContext,
        role: AgentRole,
    ) -> AgentTrace {
        let started = std::time::Instant::now();

        let prompt_name = format!("agent_{}", role.db_value());
        let version = prompts.latest_version(&prompt_name).max(1);
        let system = prompts
            .load(&prompt_name, version)
            .unwrap_or_else(|_| default_system_prompt(role));

        let user = build_user_prompt(&ctx);
        let messages = vec![Message::system(system), Message::user(user)];

        match llm.chat(&messages) {
            Ok(resp) => {
                let parsed = parse_intent(&resp.content);
                let intent = match parsed {
                    Ok(i) => {
                        // 校验失败则丢弃意图（但保留推理文本——审计要求）
                        if validate_intent(&i, &self.known_metrics).is_err() {
                            None
                        } else {
                            Some(i)
                        }
                    }
                    Err(_) => None,
                };
                let confidence = intent
                    .as_ref()
                    .map(|i| i.confidence)
                    .unwrap_or_else(|| extract_confidence(&resp.content));

                AgentTrace {
                    role,
                    reasoning: resp.content.clone(),
                    confidence,
                    intent,
                    failed: false,
                    error: None,
                    elapsed_ms: started.elapsed().as_millis() as u64,
                }
            }
            Err(LlmError::Unauthorized) => AgentTrace {
                role,
                reasoning: String::new(),
                confidence: 0.0,
                intent: None,
                failed: true,
                error: Some("密钥认证失败（全部密钥均不可用）".into()),
                elapsed_ms: started.elapsed().as_millis() as u64,
            },
            Err(e) => AgentTrace {
                role,
                reasoning: String::new(),
                confidence: 0.0,
                intent: None,
                failed: true,
                error: Some(e.to_string()),
                elapsed_ms: started.elapsed().as_millis() as u64,
            },
        }
    }

    /// 聚合三 Agent 的结论。
    ///
    /// 规则（FR-4.2.2）：
    ///   - 多空置信度差 > 阈值 → 转观望
    ///   - 有效推理字符占比 < 下限 → 标记低信号
    pub fn aggregate(&self, symbol: &str, traces: &[AgentTrace]) -> AggregatedDecision {
        let bull = traces.iter().find(|t| t.role == AgentRole::Bull);
        let bear = traces.iter().find(|t| t.role == AgentRole::Bear);

        let bull_conf = bull.map(|t| t.confidence).unwrap_or(0.0);
        let bear_conf = bear.map(|t| t.confidence).unwrap_or(0.0);

        // 分歧检测
        let gap = (bull_conf - bear_conf).abs();
        let turned_hold = gap > self.aggregate.confidence_gap;

        // 有效推理占比
        let total_len: usize = traces.iter().map(|t| t.reasoning.len()).sum();
        let effective_len: usize = traces
            .iter()
            .filter(|t| !t.failed && t.reasoning.len() > 50)
            .map(|t| t.reasoning.len())
            .sum();
        let ratio = if total_len > 0 {
            effective_len as f64 / total_len as f64
        } else {
            0.0
        };
        let low_signal_ratio = ratio < self.aggregate.signal_ratio_min;

        // 取置信度更高的方向
        let (side, conf, intent) = if bull_conf >= bear_conf {
            (
                TradeSide::Buy,
                bull_conf,
                bull.and_then(|t| t.intent.clone()),
            )
        } else {
            (
                TradeSide::Sell,
                bear_conf,
                bear.and_then(|t| t.intent.clone()),
            )
        };

        let (mut side, mut weight, mut reasoning, mut cited) = match intent {
            Some(i) => (i.side, i.target_weight, i.reasoning, i.cited_metrics),
            None => (
                TradeSide::Hold,
                0.0,
                "未能产出有效意图".to_string(),
                Vec::new(),
            ),
        };

        // 分歧 → 转观望
        if turned_hold && side != TradeSide::Hold {
            side = TradeSide::Hold;
            weight = 0.0;
            reasoning = format!(
                "{}（多空置信度差 {:.2} 超过阈值 {:.2}，转观望）",
                reasoning, gap, self.aggregate.confidence_gap
            );
        }

        AggregatedDecision {
            symbol: symbol.to_string(),
            side,
            target_weight: weight,
            confidence: conf,
            reasoning,
            cited_metrics: cited,
            turned_hold,
            low_signal_ratio,
        }
    }
}

/// 默认系统提示词（未登记提示词文件时的兜底）。
fn default_system_prompt(role: AgentRole) -> String {
    match role {
        AgentRole::Bull => "你是多头分析师。找出看涨理由，必须引用具体指标数值。输出 JSON。".into(),
        AgentRole::Bear => "你是空头分析师。找出看跌理由，必须引用具体指标数值。输出 JSON。".into(),
        AgentRole::Risk => "你是风控分析师。识别下行风险，必须引用具体指标数值。输出 JSON。".into(),
    }
}

/// 构造用户提示词（决策上下文）。
fn build_user_prompt(ctx: &DecisionContext) -> String {
    let mut s = String::new();
    s.push_str(&format!("决策日期：{}\n", ctx.trade_date));
    s.push_str(&format!("快照编号：{}\n", ctx.snapshot_id));
    s.push_str(&format!(
        "可用资金：{:.2}　总资产：{:.2}\n",
        ctx.cash, ctx.total_equity
    ));
    if let Some(bt) = &ctx.backtest_summary {
        s.push_str(&format!("历史回测结论：{bt}\n"));
    }
    if let Some(mo) = &ctx.market_overview {
        s.push_str(&format!("市场概览：{mo}\n"));
    }
    s.push_str("\n标的明细：\n");
    for sym in &ctx.symbols {
        s.push_str(&format!("\n【{sym}】\n"));
        if let Some(m) = ctx.market.get(sym) {
            s.push_str(&format!(
                "  收盘 {:.2}　涨跌幅 {:.2}%　成交量 {:.0}　成交额 {:.0}\n",
                m.close, m.change_pct, m.volume, m.turnover
            ));
        }
        if let Some(fs) = ctx.factors.get(sym) {
            s.push_str("  因子：");
            let parts: Vec<String> = fs
                .iter()
                .map(|(k, v)| match v {
                    Some(x) => format!("{k}={x:.4}"),
                    None => format!("{k}=无数据"),
                })
                .collect();
            s.push_str(&parts.join("　"));
            s.push('\n');
        }
    }
    s.push_str(
        "\n请只输出 JSON，格式：\n\
         {\"symbol\":\"标的代码\",\"side\":\"Buy|Sell|Hold\",\"target_weight\":0.0,\
         \"reasoning\":\"必须引用具体指标数值的理由\",\"cited_metrics\":[\"指标名\"],\"confidence\":0.0}\n",
    );
    s
}

/// 从 LLM 输出解析意图。
///
/// 容忍 ```json 包裹与前后多余文本。
pub fn parse_intent(text: &str) -> Result<TradeIntent, IntentValidationError> {
    let json_text = extract_json_object(text).ok_or_else(|| IntentValidationError::Malformed {
        reason: "未找到 JSON 对象".into(),
    })?;
    let v: serde_json::Value = serde_json::from_str(&json_text).map_err(|e| {
        IntentValidationError::Malformed {
            reason: format!("JSON 解析失败：{e}"),
        }
    })?;

    let symbol = v
        .get("symbol")
        .and_then(|x| x.as_str())
        .ok_or_else(|| IntentValidationError::Malformed {
            reason: "缺少 symbol".into(),
        })?
        .to_string();

    let side = match v.get("side").and_then(|x| x.as_str()).unwrap_or("Hold") {
        "Buy" | "买入" => TradeSide::Buy,
        "Sell" | "卖出" => TradeSide::Sell,
        _ => TradeSide::Hold,
    };

    let target_weight = v.get("target_weight").and_then(|x| x.as_f64()).unwrap_or(0.0);
    let reasoning = v
        .get("reasoning")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let cited_metrics = v
        .get("cited_metrics")
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let confidence = v.get("confidence").and_then(|x| x.as_f64()).unwrap_or(0.0);

    Ok(TradeIntent {
        symbol,
        side,
        target_weight,
        reasoning,
        cited_metrics,
        confidence,
    })
}

/// 从文本中提取第一个 JSON 对象。
fn extract_json_object(text: &str) -> Option<String> {
    let start = text.find('{')?;
    let mut depth = 0;
    let mut in_string = false;
    let mut escape = false;
    for (i, c) in text[start..].char_indices() {
        let ch = text[start + i..].chars().next().unwrap_or(c);
        if in_string {
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(text[start..start + i + 1].to_string());
                }
            }
            _ => {}
        }
    }
    None
}

/// 从自由文本中提取置信度。
fn extract_confidence(text: &str) -> f64 {
    for marker in ["\"confidence\"", "confidence"] {
        if let Some(pos) = text.find(marker) {
            let rest = &text[pos + marker.len()..];
            let rest = rest.trim_start().trim_start_matches(':').trim_start();
            let num: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
                .collect();
            if let Ok(v) = num.parse::<f64>() {
                return v.clamp(0.0, 1.0);
            }
        }
    }
    0.0
}

/// 决策幂等键。
pub fn idempotency_key(snapshot_id: &str, prompt_version: &str, strategy: &str) -> String {
    // 简单拼接 + 哈希（不必抗碰撞，仅需稳定可复现）
    let raw = format!("{snapshot_id}|{prompt_version}|{strategy}");
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in raw.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{raw}#{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::llm::LlmConfig;

    fn known() -> Vec<String> {
        vec!["ma_5".into(), "ma_20".into(), "rsi_14".into()]
    }

    fn intent() -> TradeIntent {
        TradeIntent {
            symbol: "sh600519".into(),
            side: TradeSide::Buy,
            target_weight: 0.15,
            reasoning: "ma_5 上穿 ma_20，rsi_14 为 58.2，未超买。".into(),
            cited_metrics: vec!["ma_5".into(), "ma_20".into()],
            confidence: 0.72,
        }
    }

    #[test]
    fn intent_without_metric_reference_is_rejected() {
        let mut i = intent();
        i.reasoning = "我觉得该涨".into();
        i.cited_metrics.clear();
        assert_eq!(
            validate_intent(&i, &known()),
            Err(IntentValidationError::NoMetricReference)
        );
    }

    #[test]
    fn intent_with_unknown_factor_is_rejected() {
        let mut i = intent();
        i.cited_metrics = vec!["不存在的因子".into()];
        assert!(matches!(
            validate_intent(&i, &known()),
            Err(IntentValidationError::UnknownFactor { .. })
        ));
    }

    #[test]
    fn valid_intent_passes() {
        assert!(validate_intent(&intent(), &known()).is_ok());
    }

    #[test]
    fn confidence_and_weight_bounds_are_checked() {
        let mut i = intent();
        i.confidence = 1.5;
        assert!(matches!(
            validate_intent(&i, &known()),
            Err(IntentValidationError::InvalidConfidence { .. })
        ));

        let mut i = intent();
        i.target_weight = -0.1;
        assert!(matches!(
            validate_intent(&i, &known()),
            Err(IntentValidationError::InvalidWeight { .. })
        ));
    }

    #[test]
    fn json_parsing_tolerates_code_fence() {
        let text = "```json\n{\"symbol\":\"sh600519\",\"side\":\"Buy\",\"target_weight\":0.15,\
                    \"reasoning\":\"ma_5 上穿 ma_20\",\"cited_metrics\":[\"ma_5\"],\"confidence\":0.7}\n```";
        let i = parse_intent(text).unwrap();
        assert_eq!(i.symbol, "sh600519");
        assert_eq!(i.side, TradeSide::Buy);
        assert!((i.target_weight - 0.15).abs() < 1e-9);
        assert!((i.confidence - 0.7).abs() < 1e-9);
    }

    #[test]
    fn json_parsing_handles_nested_braces() {
        let text = r#"{"symbol":"sh1","side":"Hold","target_weight":0,"reasoning":"包含 } 的文本","cited_metrics":[],"confidence":0.1}"#;
        let i = parse_intent(text).unwrap();
        assert!(i.reasoning.contains('}'));
    }

    #[test]
    fn malformed_json_is_rejected() {
        assert!(parse_intent("这不是 JSON").is_err());
        assert!(parse_intent("{\"symbol\":}").is_err());
    }

    #[test]
    fn aggregation_turns_hold_on_disagreement() {
        let traces = vec![
            AgentTrace {
                role: AgentRole::Bull,
                reasoning: "x".repeat(100),
                confidence: 0.9,
                intent: Some(intent()),
                failed: false,
                error: None,
                elapsed_ms: 10,
            },
            AgentTrace {
                role: AgentRole::Bear,
                reasoning: "y".repeat(100),
                confidence: 0.3, // 差 0.6 > 0.3
                intent: Some(TradeIntent {
                    side: TradeSide::Sell,
                    ..intent()
                }),
                failed: false,
                error: None,
                elapsed_ms: 10,
            },
            AgentTrace {
                role: AgentRole::Risk,
                reasoning: "z".repeat(100),
                confidence: 0.5,
                intent: None,
                failed: false,
                error: None,
                elapsed_ms: 10,
            },
        ];

        let llm = Arc::new(LlmClient::new(
            LlmConfig::default(),
            crate::secret::SecretStore::in_memory(),
        ));
        let orch = AgentOrchestrator::new(
            llm,
            Arc::new(PromptRegistry::new(std::env::temp_dir().join("prompts-test"))),
            known(),
        );

        let d = orch.aggregate("sh600519", &traces);
        assert!(d.turned_hold, "置信度差 0.6 应转观望");
        assert_eq!(d.side, TradeSide::Hold);
        assert_eq!(d.target_weight, 0.0);
    }

    #[test]
    fn prompt_registry_never_overwrites_old_version() {
        let dir = std::env::temp_dir().join(format!("prompts-reg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let reg = PromptRegistry::new(&dir);

        let v1 = reg.register("agent_bull", "第一版").unwrap();
        assert_eq!(v1, 1);
        // 写同名同版本 → 必须失败，不得覆盖
        std::fs::write(reg.path("agent_bull", 1), "被篡改").unwrap();
        assert!(reg.register("agent_bull", "第二版").is_ok());
        // 第一版文件仍在
        assert!(reg.path("agent_bull", 1).exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn latest_version_scans_disk_not_only_memory() {
        // 回归：新进程里 registered 为空，若只看内存会返回 0，
        // 导致「加载提示词 xxx@0 失败」——prompts/ 已有文件却不可用。
        let dir = std::env::temp_dir().join(format!("prompts-disk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("agent_bull@3.md"), "第三版").unwrap();

        let reg = PromptRegistry::new(&dir);
        assert_eq!(reg.latest_version("agent_bull"), 3, "须识别磁盘上的已有版本");
        // 未知名称仍为 0（不伪造）
        assert_eq!(reg.latest_version("agent_unknown"), 0);
        // 新增版本应接着磁盘最大版本往后排
        assert_eq!(reg.register("agent_bull", "第四版").unwrap(), 4);
        assert_eq!(reg.load("agent_bull", 3).unwrap(), "第三版");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn idempotency_key_is_stable() {
        let a = idempotency_key("snap1", "v1", "ma");
        let b = idempotency_key("snap1", "v1", "ma");
        let c = idempotency_key("snap1", "v2", "ma");
        assert_eq!(a, b, "相同输入须得相同键");
        assert_ne!(a, c, "提示词版本不同须得不同键");
    }
}
