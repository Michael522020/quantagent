# 量化智投终端（QuantAgent） — API 契约

| 项目 | 内容 |
|---|---|
| 文档版本 | v1.0 |
| 通信形态 | Tauri IPC（前端 ↔ Rust 核心），命令式 + 事件推送 |
| 关联文档 | `PRD.md`、`技术方案.md`、`实施计划.md`、`CONTRACT.md`、`README.md` |

> 本项目为单机桌面软件，不对外暴露网络端口。"API" 指前端与 Rust 核心之间的 IPC 契约。命令名以 snake_case，参数与返回均为 JSON 可序列化结构。

---

## 1. 统一约定

### 1.1 响应包络

```json
{
  "ok": true,
  "data": { },
  "error": null,
  "elapsed_ms": 12
}
```

失败时：

```json
{
  "ok": false,
  "data": null,
  "error": {
    "code": "RISK_REJECTED",
    "message": "单票仓位超过上限",
    "detail": { "rule": "single_position", "before": 0.35, "after": 0.2 },
    "retryable": false
  },
  "elapsed_ms": 3
}
```

### 1.2 错误码字典

| 错误码 | 含义 | 可重试 | 归属模块 |
|---|---|---|---|
| `INVALID_INPUT` | 参数校验失败 | 否 | 全局 |
| `INVALID_SYMBOL` | 标的不存在或格式非法 | 否 | 数据层 |
| `AMBIGUOUS_SYMBOL` | 名称匹配到多个候选，未自动选择 | 否 | 数据层 |
| `DATA_NOT_CACHED` | 所需数据未缓存且未触发同步 | 否 | 数据层 |
| `UPSTREAM_TIMEOUT` | 上游调用超时 | 是 | 数据层 |
| `UPSTREAM_EXIT` | 上游退出码非零 | 否 | 数据层 |
| `UPSTREAM_SCHEMA` | 上游返回结构不符合预期 | 否 | 数据层 |
| `UPSTREAM_RATE_LIMIT` | 上游限流 | 是 | 数据层 |
| `CACHE_WRITE_FAILED` | 本地缓存写入失败 | 是 | 数据层 |
| `FACTOR_COMPUTE_FAILED` | 因子计算失败 | 否 | 因子层 |
| `FACTOR_NOT_REGISTERED` | 因子未注册 | 否 | 因子层 |
| `BACKTEST_FAILED` | 回测引擎异常 | 否 | 回测层 |
| `BACKTEST_NONDETERMINISTIC` | 回测结果不可复现 | 否 | 回测层 |
| `NO_SIGNAL` | 无满足条件的信号 | 否 | 回测层 |
| `LLM_TIMEOUT` | 模型响应超时 | 是 | Agent 层 |
| `LLM_ERROR` | 模型调用失败 | 是 | Agent 层 |
| `LLM_INVALID_RESPONSE` | 模型返回无法解析 | 是 | Agent 层 |
| `INTENT_INVALID_REASONING` | 意图理由未引用具体指标 | 否 | Agent 层 |
| `INTENT_UNKNOWN_FACTOR` | 意图引用了未注册因子 | 否 | Agent 层 |
| `INTENT_DUPLICATE` | 同快照同策略已决策过 | 否 | Agent 层 |
| `RISK_REJECTED` | 风控拒绝 | 否 | 风控层 |
| `RISK_CONFIG_INVALID` | 风控配置非法（含关闭类字段） | 否 | 风控层 |
| `ORDER_INVALID_STATE` | 订单状态迁移非法 | 否 | 交易层 |
| `INSUFFICIENT_CASH` | 可用资金不足 | 否 | 交易层 |
| `INSUFFICIENT_POSITION` | 可卖数量不足（T+1） | 否 | 交易层 |
| `LOT_SIZE_VIOLATION` | 数量不符合整手要求 | 否 | 交易层 |
| `PRICE_OUT_OF_BAND` | 价格超出涨跌停区间 | 否 | 交易层 |
| `SYMBOL_SUSPENDED` | 标的停牌 | 否 | 交易层 |
| `AUDIT_WRITE_FAILED` | 审计写入失败 | 是 | 审计层 |
| `PATH_ESCAPE` | 文件路径越界 | 否 | 全局 |
| `DISK_SPACE_LOW` | 磁盘空间不足 | 否 | 全局 |

### 1.3 权限点表

单机单用户，按操作视图区分（P0 无账号体系，见 `PRD.md` §2.2 NG-4）。

| 权限点 | 量化研究员 | 风控审查者 | 合规观察者 | 对应命令前缀 |
|---|---|---|---|---|
| `data.read` | ✅ | ✅ | ✅ | `data.*` 读取类 |
| `data.sync` | ✅ | ❌ | ❌ | `data.sync_*` |
| `factor.write` | ✅ | ❌ | ❌ | `factor.*` 写入类 |
| `backtest.run` | ✅ | ❌ | ❌ | `backtest.*` |
| `agent.trigger` | ✅ | ❌ | ❌ | `agent.*` |
| `intent.read` | ✅ | ✅ | ✅ | `agent.list_intents` |
| `risk.read` | ✅ | ✅ | ✅ | `risk.list_events` |
| `risk.write` | ❌ | ✅ | ❌ | `risk.update_threshold` |
| `audit.read` | ✅ | ✅ | ✅ | `audit.*` 读取类 |
| `audit.export` | ✅ | ❌ | ✅ | `audit.export_package` |
| `paper.reset` | ✅ | ❌ | ❌ | `paper.reset_account` |

> 权限在 Rust 核心侧强制校验，前端隐藏按钮不是权限控制（与 `PRD.md` D-11 同一原则）。

### 1.4 通用约定

- 超时：本地计算类命令默认 60 秒；涉及 LLM 的命令由 `AGENT_ROUND_TIMEOUT_MS` 控制。
- 幂等：写操作命令接受 `idempotency_key`；同键重复调用返回首次结果，不重复产生副作用。
- 限流：本地单用户场景不做请求限流，但 LLM 调用受 `AGENT_MAX_TOKENS` 与并发上限约束。
- 事件推送：长任务通过 `EVENT_*` 事件流回报进度（见 §6）。

---

## 2. 数据层命令

| 命令 | 参数 | 返回 | 权限 | 超时 |
|---|---|---|---|---|
| `data.search_symbol` | `{ query: string, limit?: number }` | `SymbolCandidate[]` | `data.read` | 10s |
| `data.list_universe` | `{ market?: "hs"\|"sh"\|"sz" }` | `SymbolInfo[]` | `data.read` | 30s |
| `data.resolve_pool` | `{ type: "index"\|"sector"\|"all", code?: string }` | `SymbolInfo[]` | `data.read` | 30s |
| `data.get_bars` | `{ symbol, period: "day"\|"m1".."m60", start?, end?, fq?: "qfq"\|"hfq"\|"bfq" }` | `Bar[]` | `data.read` | 30s |
| `data.get_quote` | `{ symbols: string[] }` | `Quote[]` | `data.read` | 20s |
| `data.get_calendar` | `{ start, end }` | `TradeDay[]` | `data.read` | 20s |
| `data.get_finance` | `{ symbol, limit?: number }` | `FinancialRecord[]` | `data.read` | 30s |
| `data.get_fund_flow` | `{ symbol, start?, end? }` | `FundFlow[]` | `data.read` | 30s |
| `data.get_market_overview` | `{ type?: string }` | `MarketOverview` | `data.read` | 30s |
| `data.sync_bars` | `{ symbols, start, end, period }` | `SyncResult` | `data.sync` | 后台任务 |
| `data.sync_universe` | `{}` | `SyncResult` | `data.sync` | 后台任务 |
| `data.cache_status` | `{}` | `CacheStatus` | `data.read` | 10s |
| `data.create_snapshot` | `{ context }` | `{ snapshot_id: string }` | `data.read` | 30s |

**关键结构**：

```json
// SymbolInfo
{
  "code": "sh600519",
  "name": "贵州茅台",
  "market": "sh",
  "board": "上海主板",
  "price_ceiling": 1606.0,
  "price_floor": 1314.0,
  "lot_size": 100,
  "is_st": false,
  "is_suspended": false
}

// Bar
{
  "symbol": "sh600519",
  "trade_date": "2026-11-25",
  "open": 1458.0, "high": 1461.08, "low": 1447.0, "close": 1459.6,
  "volume": 10313, "amount": 1500031174.0,
  "adj_factor": 1.0,
  "price_ceiling": 1606.0, "price_floor": 1314.0,
  "is_suspended": false
}

// SyncResult
{
  "total_shards": 120, "succeeded": 118, "failed": 2,
  "failed_ranges": [{ "symbol": "sz000002", "start": "2026-01-01", "end": "2026-12-31", "reason": "UPSTREAM_TIMEOUT" }],
  "resume_token": "rt_9f3a..."
}
```

---

## 3. 因子层命令

| 命令 | 参数 | 返回 | 权限 | 超时 |
|---|---|---|---|---|
| `factor.list_defs` | `{}` | `FactorDef[]` | `factor.write` | 10s |
| `factor.register_def` | `{ name, version, params: ParamSpec[], description }` | `FactorDef` | `factor.write` | 10s |
| `factor.compute` | `{ factor_ids: string[], symbols, start, end }` | `FactorSeries[]` | `factor.write` | 120s |
| `factor.cross_section` | `{ factor_id, symbols, date, method: "zscore"\|"neutralize" }` | `{ values: { symbol, raw, adjusted }[] }` | `factor.write` | 30s |
| `factor.get_values` | `{ factor_id, symbol, start, end }` | `FactorPoint[]` | `factor.write` | 20s |
| `sentiment.get_reports` | `{ symbol, start?, end?, limit? }` | `ReportRecord[]` | `factor.write` | 20s |
| `sentiment.get_notices` | `{ symbol, start?, end?, limit? }` | `NoticeRecord[]` | `factor.write` | 20s |
| `sentiment.get_news` | `{ symbol, limit? }` | `NewsRecord[]` | `factor.write` | 20s |
| `sentiment.get_factors` | `{ symbol, start, end }` | `SentimentFactors` | `factor.write` | 30s |
| `sentiment.sync` | `{ symbols, source: "report"\|"notice"\|"news" }` | `SyncResult` | `data.sync` | 后台任务 |
| `sentiment.get_backtestability` | `{}` | `BacktestabilityReport` | `factor.write` | 10s |

```json
// SentimentFactors —— FR-2A，缺失项为 null 而非 0（FR-2A.7）
{
  "symbol": "sh600519",
  "as_of": "2026-11-25",
  "rating_mean": 0.75,
  "rating_upgrade_net": 3,
  "coverage_change": 2,
  "negative_events": null,
  "positive_events": 1,
  "news_count_1d": 18,
  "warnings": ["news_count_1d 来自实时新闻源，不可用于回测"]
}

// BacktestabilityReport —— 各舆情源的可回溯深度（实测值）
{
  "sources": [
    { "source": "report", "label": "研报", "depth_days": 730, "backtestable": true,
      "note": "实测可回溯约 2 年；含投资评级，可作主力因子源" },
    { "source": "notice", "label": "公告", "depth_days": 4745, "backtestable": true,
      "note": "实测可回溯约 13 年；含事件类型码，适合事件因子" },
    { "source": "news", "label": "新闻", "depth_days": 3, "backtestable": false,
      "note": "实测仅最近约 200 条（2–3 天），回测模式下自动禁用" }
  ]
}
```

---

## 4. 回测层命令

| 命令 | 参数 | 返回 | 权限 | 超时 |
|---|---|---|---|---|
| `backtest.run` | `{ strategy: StrategyConfig }` | `BacktestReport` | `backtest.run` | 后台任务 |
| `backtest.cancel` | `{ run_id }` | `{}` | `backtest.run` | 10s |
| `backtest.list` | `{ limit?, offset? }` | `BacktestRunMeta[]` | `backtest.run` | 10s |
| `backtest.get_report` | `{ run_id }` | `BacktestReport` | `backtest.run` | 20s |
| `backtest.get_trades` | `{ run_id, limit?, offset? }` | `TradeRecord[]` | `backtest.run` | 20s |
| `backtest.export` | `{ run_id, format: "csv"\|"html", dir }` | `{ path: string }` | `backtest.run` | 30s |

```json
// StrategyConfig
{
  "name": "双均线策略",
  "universe": { "type": "index", "code": "sh000300" },
  "start": "2023-01-01", "end": "2026-11-25",
  "period": "day",
  "initial_cash": 1000000,
  "benchmark": "sh000300",
  "signals": [
    { "type": "ma_cross", "fast": 5, "slow": 20 },
    { "type": "filter", "factor": "momentum_20", "operator": "gt", "value": 0 }
  ],
  "position": { "max_weight_per_symbol": 0.1, "max_total_weight": 0.9 }
}

// BacktestReport
{
  "run_id": "bt_20261125_0912",
  "metrics": {
    "annual_return": 0.182, "sharpe": 1.24, "max_drawdown": -0.213,
    "calmar": 0.85, "win_rate": 0.54, "profit_loss_ratio": 1.42,
    "turnover": 3.8, "trade_count": 286,
    "unfilled_count": 41,
    "insufficient_samples": false
  },
  "equity_curve": [{ "date": "2023-01-03", "equity": 1000000.0, "benchmark": 1000000.0 }],
  "warnings": ["2024-01-15 至 2024-02-08 为极端行情区间"]
}
```

> `insufficient_samples: true` 时，依赖样本量的指标在界面显示"样本不足"而非数值（`PRD.md` FR-3.5.1）。

---

## 5. Agent 与风控命令

| 命令 | 参数 | 返回 | 权限 | 超时 |
|---|---|---|---|---|
| `agent.list_prompts` | `{}` | `PromptVersion[]` | `intent.read` | 10s |
| `agent.save_prompt` | `{ name, content, note }` | `PromptVersion` | `agent.trigger` | 10s |
| `agent.trigger_decision` | `{ strategy_id, date? }` | `DecisionResult` | `agent.trigger` | 90s |
| `agent.list_sessions` | `{ limit?, offset? }` | `DecisionSession[]` | `intent.read` | 10s |
| `agent.get_session` | `{ session_id }` | `DecisionSession` | `intent.read` | 20s |
| `agent.list_intents` | `{ session_id?, limit? }` | `TradeIntent[]` | `intent.read` | 20s |
| `agent.replay` | `{ intent_id }` | `ReplayBundle` | `intent.read` | 30s |
| `agent.review` | `{ session_id }` | `ReviewRecord` | `intent.read` | 20s |
| `risk.get_thresholds` | `{}` | `RiskThresholds` | `risk.read` | 10s |
| `risk.update_threshold` | `{ key, value, confirm: true }` | `RiskThresholds` | `risk.write` | 10s |
| `risk.list_events` | `{ limit?, from?, to? }` | `RiskEvent[]` | `risk.read` | 20s |
| `risk.get_rate_monitor` | `{}` | `RateMonitorState` | `risk.read` | 10s |
| `risk.export_compliance_report` | `{ from, to, dir }` | `{ path }` | `audit.export` | 后台任务 |

```json
// DecisionResult
{
  "session_id": "ds_20261125_1500",
  "snapshot_id": "snap_7f2a",
  "prompt_version": "market_v3",
  "intents": [
    {
      "intent_id": "ti_a91c",
      "symbol": "sh600519",
      "side": "Buy",
      "target_weight": 0.15,
      "order_type": "Limit",
      "limit_price": 1450.0,
      "reasoning": "因子 momentum_20 值为 0.082 高于阈值 0.05，且 MACD 金叉确认，趋势延续概率提升。",
      "cited_factors": ["momentum_20", "macd_cross"],
      "confidence": 0.72,
      "risk_verdict": { "kind": "Pass", "rule": null, "before": null, "after": null }
    }
  ],
  "agents": [
    { "role": "bull", "confidence": 0.72, "truncated": false, "chars": 1420 },
    { "role": "bear", "confidence": 0.41, "truncated": false, "chars": 1180 },
    { "role": "risk", "confidence": 0.66, "truncated": false, "chars": 980 },
    { "role": "aggregator", "confidence": 0.68, "truncated": false, "chars": 860 }
  ],
  "warnings": []
}
```

```json
// RateMonitorState —— FR-5.2 规则 6：申报速率自监测
// 依据：docs/PRD.md §16.5，交易所高频认定标准为 300 笔/秒、2 万笔/日
{
  "current_orders_per_second": 0,
  "peak_orders_per_second": 0,
  "today_orders_total": 0,
  "daily_limit_orders": 20000,
  "second_limit_orders": 300,
  "threshold_source": "mock",
  "safe_margin_ratio": 0.2,
  "exceeded": false,
  "note": "P0 为模拟盘不报单，阈值为模拟口径；P1 接入实盘后按报告值设定"
}
```

---

## 6. 模拟盘与审计命令

| 命令 | 参数 | 返回 | 权限 | 超时 |
|---|---|---|---|---|
| `paper.get_portfolio` | `{}` | `Portfolio` | `intent.read` | 10s |
| `paper.get_positions` | `{}` | `Position[]` | `intent.read` | 10s |
| `paper.get_orders` | `{ limit?, offset? }` | `Order[]` | `intent.read` | 20s |
| `paper.get_equity` | `{ start?, end? }` | `EquityPoint[]` | `intent.read` | 20s |
| `paper.reset_account` | `{ initial_cash, confirm: true }` | `Portfolio` | `paper.reset` | 20s |
| `audit.list_events` | `{ limit?, from?, to?, type? }` | `AuditEvent[]` | `audit.read` | 20s |
| `audit.get_decision_chain` | `{ intent_id }` | `DecisionChain` | `audit.read` | 20s |
| `audit.export_package` | `{ from, to, dir }` | `{ path, exported, resumed }` | `audit.export` | 后台任务 |
| `audit.get_health` | `{}` | `AuditHealth` | `audit.read` | 10s |

---

## 6A. 实时信号与分层响应

| 命令 | 参数 | 返回 | 权限 | 超时 |
|---|---|---|---|---|
| `realtime.get_freshness` | `{}` | `FreshnessReport` | `intent.read` | 10s |
| `realtime.set_poll_interval` | `{ seconds, tier: "focus"\|"market" }` | `{}` | `risk.write` | 10s |
| `realtime.get_signals` | `{ symbols?, as_of? }` | `Signal[]` | `intent.read` | 10s（L1 目标 ≤ 50 ms） |
| `realtime.compute_signals` | `{}` | `{ elapsed_ms, signal_count }` | `intent.read` | 10s |
| `realtime.get_verdict` | `{ signal_id }` | `VerdictState` | `intent.read` | 10s |
| `realtime.start_monitor` | `{}` | `{}` | `risk.write` | 10s |
| `realtime.stop_monitor` | `{}` | `{}` | `risk.write` | 10s |

```json
// FreshnessReport —— 数据新鲜度可见（FR-8A.3.1）
{
  "sources": [
    { "source": "quote", "last_updated_at": "2026-11-25T14:32:05+08:00",
      "freshness_seconds": 4, "poll_interval_seconds": 30, "tier": "focus" },
    { "source": "kline_m5", "last_updated_at": "2026-11-25T14:30:00+08:00",
      "freshness_seconds": 129, "poll_interval_seconds": 300, "tier": "market" }
  ],
  "upstream_latency_ms": 4301,
  "note": "端到端延迟下限由上游接口延迟与轮询间隔决定，与内核性能无关"
}

// Signal —— L1 信号层输出（毫秒级，FR-8A.1）
{
  "signal_id": "sig_20261125_143205_0007",
  "symbol": "sh600519",
  "as_of": "2026-11-25T14:32:05+08:00",
  "side": "Buy",
  "target_weight": 0.15,
  "triggered_factors": ["ma_cross", "macd_cross", "momentum_20"],
  "price": 1459.6,
  "data_freshness_seconds": 4,
  "verdict_state": "Pending"   // Pending / Ready / Failed
}

// VerdictState —— L2 研判层状态（异步旁路，FR-8A.2）
// L2 研判目标延迟 3–10 秒（LLM 推理物理延迟，不可压缩）
{
  "signal_id": "sig_20261125_143205_0007",
  "state": "Ready",
  "verdict_text": "均线金叉叠加动量转正，技术面偏多；量能配合尚可，但需注意次日高开回落风险。",
  "confidence": 0.68,
  "elapsed_ms": 4210,
  "model": "deepseek-chat",
  "prompt_version": "market_v3"
}
```

**事件流补充**：

| 事件名 | 触发时机 | 载荷 |
|---|---|---|
| `EVENT_SIGNAL_UPDATED` | 行情快照刷新后重算完成 | `{ elapsed_ms, signal_count, changed_count }` |
| `EVENT_VERDICT_PENDING` | 某信号进入研判队列 | `{ signal_id }` |
| `EVENT_VERDICT_READY` | 研判完成 | `{ signal_id, verdict_text, confidence, elapsed_ms }` |
| `EVENT_VERDICT_FAILED` | 研判失败或超时 | `{ signal_id, reason }` |
| `EVENT_FRESHNESS_CHANGED` | 数据新鲜度变化 | `{ source, freshness_seconds }` |

> **顺序约束**：`EVENT_SIGNAL_UPDATED` 必须先于该批次的 `EVENT_VERDICT_PENDING`；`EVENT_VERDICT_READY` 与 `EVENT_VERDICT_FAILED` 二选一，且都在 `EVENT_VERDICT_PENDING` 之后。
> **信号与研判解耦**：即使 L2 全部失败或超时，L1 信号仍完整可用（FR-8A.2.3）。

```json
// DecisionChain —— FR-4.4 四要素
{
  "intent_id": "ti_a91c",
  "session_id": "ds_20261125_1500",
  "snapshot": {
    "snapshot_id": "snap_7f2a",
    "available": true,
    "captured_at": "2026-11-25T15:00:03+08:00",
    "bars": [{ "symbol": "sh600519", "date": "2026-11-25", "close": 1459.6 }],
    "factors": [{ "symbol": "sh600519", "factor": "momentum_20", "value": 0.082 }]
  },
  "prompt": { "version": "market_v3", "available": true, "hash": "sha256:9a1c..." },
  "reasoning": {
    "available": true,
    "agents": [
      { "role": "bull", "text": "……", "truncated": false },
      { "role": "bear", "text": "……", "truncated": false },
      { "role": "risk", "text": "……", "truncated": false },
      { "role": "aggregator", "text": "……", "truncated": false }
    ]
  },
  "risk_chain": {
    "available": true,
    "threshold_version": "tv_20261125_0930",
    "verdicts": [
      { "rule": "basic_validation", "kind": "Pass" },
      { "rule": "single_position", "kind": "Pass" },
      { "rule": "total_position", "kind": "Pass" }
    ]
  },
  "complete": true,
  "missing_elements": []
}
```

> `complete: false` 时 `missing_elements` 列出缺失项，界面必须高亮（`PRD.md` FR-4.4.1）。

---

## 7. 事件推送契约

长任务与实时流通过 Tauri 事件推送。

| 事件名 | 触发时机 | 载荷 |
|---|---|---|
| `EVENT_SYNC_PROGRESS` | 数据同步进行中 | `{ done, total, current_symbol }` |
| `EVENT_BACKTEST_PROGRESS` | 回测进行中 | `{ run_id, progress_pct, equity_point? }` |
| `EVENT_AGENT_STREAM` | Agent 推理流式输出 | `{ session_id, role, delta }` |
| `EVENT_AGENT_ROUND_DONE` | 单轮决策结束 | `{ session_id, intent_count }` |
| `EVENT_RISK_VERDICT` | 风控判定产生 | `{ intent_id, kind, rule }` |
| `EVENT_FILL` | 成交发生 | `{ symbol, side, price, qty }` |
| `EVENT_AUDIT_EXPORT_PROGRESS` | 审计包导出 | `{ done, total }` |

**事件顺序约束**：同一 `session_id` 内，`EVENT_AGENT_STREAM` 必须在 `EVENT_AGENT_ROUND_DONE` 之前全部发出；`EVENT_RISK_VERDICT` 必须在 `EVENT_AGENT_ROUND_DONE` 之后。

---

## 8. 幂等与背压

| 场景 | 机制 |
|---|---|
| Agent 决策重复触发 | 幂等键 = `snapshot_id + prompt_version + strategy_id`；命中则返回首次结果（`PRD.md` FR-4.6） |
| 回测重复提交 | 幂等键 = 策略配置哈希 + 数据区间；命中则返回既有 `run_id` |
| 前端事件消费慢 | 事件队列有界；超出则丢弃进度类事件并置 `dropped: true`，不阻塞核心 |
| 多标签页同时请求 | Rust 核心单例，重任务经信号量串行化（NFR-P4） |

---

## 9. 文件与导出契约

| 导出物 | 格式 | 路径约束 | 编码 |
|---|---|---|---|
| 回测逐笔明细 | CSV | 用户选定目录 | UTF-8 with BOM（Excel 兼容） |
| 回测报告 | HTML | 用户选定目录 | UTF-8，外部文本已转义 |
| 策略配置 | JSON | 用户选定目录 | UTF-8，带 `version` 字段 |
| 审计包 | ZIP | 用户选定目录 | UTF-8，含 `manifest.json` |
| 日志 | JSONL | 应用数据目录 | UTF-8，滚动 90 天 |

所有写入路径必须经 `normalize + is_within_allowed_dir` 校验，越界返回 `PATH_ESCAPE`（`PRD.md` NFR-SEC2）。
