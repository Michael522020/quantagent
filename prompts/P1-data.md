# P1 · 数据层

## 目标

实现 `westock` 数据客户端、SQLite 仓储层、缓存分片、断点续采、标的解析、快照机制。跑通后能拉到全市场 5581 只 A 股的清单与日线。

对应任务：`实施计划.md` T-1.1 ~ T-1.8（12 人日）。

---

## 执行前强制前置检查

1. `ls crates/core/src/` 确认 `data/`、`store/` 模块骨架存在（P0 产出）。
2. 确认 `westock --version` 可执行。
3. 确认 `docs/PRD.md` §19.4 的上游命令映射表可读——**这是本阶段唯一的数据源依据**，不要凭记忆发明命令。

> 任一前置缺失 → 停止并报告。

---

## 分任务

### T-1.1 CLI 客户端

实现 `core/src/data/client.rs`：

```rust
pub async fn call_json(args: &[&str], timeout: Duration) -> Result<serde_json::Value, DataError>;
```

- spawn `westock` 子进程，**必须带 `--json`**（禁止解析 Markdown 输出，违反 X-8）。
- stdout 走管道读全，stderr 收集到日志。
- 设置超时，超时则 kill 子进程并返回 `UpstreamTimeout`。
- 子进程退出码非 0 → `UpstreamExit(code)`。
- stdout 非合法 JSON → `UpstreamSchema { raw_sample }`（**保留原始样本**，别丢）。
- **绝不 panic**——所有失败路径都返回 `DataError`。

测试用假客户端（固定 fixture JSON），不真实调用 westock。

### T-1.2 错误映射与重试

- 实现 `DataError` 枚举（`thiserror`）：`UpstreamTimeout` / `UpstreamExit(i32)` / `UpstreamSchema` / `UpstreamRateLimit` / `CacheWrite`。
- 重试策略按 `docs/CONTRACT.md` §5：超时与限流重试 2 次指数退避（基数 1 秒）；退出码与 schema 错误**不重试**。
- 命中限流时并发度减半并暂停 30 秒。

### T-1.3 SQLite 仓储层

- `rusqlite` + WAL 模式，读连接 4 条、写连接 1 条。
- 连接池要能承受"回测读 + 采集写"并发不报 `database is locked`。
- **所有 SQL 只在这个模块执行**（D-7）。

### T-1.4 数据模型 DDL

按 `docs/PRD.md` §19.8 建 **12 张表**：

行情组 4 张（`bars_daily`、`bars_minute`、`symbols`、`trade_calendar`）、因子组 2 张（`factors`、`factor_defs`）、交易组 3 张（`orders`、`fills`、`positions`）、决策组 2 张（`agent_sessions`、`agent_traces`）、审计组 1 张（`audit_log`）。

- 写迁移脚本，**必须幂等且可回滚**（`CONTRACT.md` C-1）。
- 建必要索引（如 `bars_daily(trade_date)`、`agent_traces(session_id)`）。
- 本阶段只需建表与迁移，仓储方法可后续阶段补。

### T-1.5 缓存分片与索引

- 缓存目录：`cache/bars/daily/<symbol>.parquet`、`cache/universe/`、`cache/calendar/`。
- 索引表记录每个标的已覆盖的日期区间。
- 请求前查索引 → 只拉缺口区间 → 缺口拆成不超过 1 年的小段。
- 写缓存用"临时文件 + 原子重命名"（I-5）。
- **已缓存的区间绝不重复拉取**。

### T-1.6 断点续采

- 采集失败时记录断点位置（已完成分片 + 未完成分片列表）。
- 可从断点继续，已完成分片保留。
- 采集结果返回 `SyncResult { total_shards, succeeded, failed, failed_ranges, resume_token }`（见 `docs/API.md` §2）。

### T-1.7 标的解析

- 代码格式校验：正则 `^(sh|sz|bj)\d{6}$`，**不匹配直接拒绝**（这是 SQL 注入的第一道防线）。
- 名称模糊匹配：**多候选时不自动选择**，返回候选列表。
- 标的池解析：指数成分股、板块成分股、全市场清单。
- 校验 `docs/PRD.md` §4B.3 的攻击用例：注入串 `' OR 1=1; --` 必须被拒。

### T-1.8 快照机制与点时完整性

```rust
pub fn create_snapshot(&self, ctx: &DecisionContext) -> Result<String, StoreError>;
```

- 把决策输入（行情片段、因子值、持仓、资金）写入 `snapshots/<snapshot_id>/`。
- 返回 `snapshot_id`，后续 Agent 决策记录绑定它。
- 同一上下文两次快照 ID 不同、内容一致。

**点时完整性（FR-1.4.1 ~ FR-1.4.3）——本阶段最重要的一环，不能后补**：

- 每条采集记录必须保存**三元组**：
  - `fetched_at`：本机采集时间
  - `event_time`：数据描述的事件发生时间（K 线的交易日、公告的事件日）
  - `visible_at`：该数据在真实市场中**首次可见**的时间
- 回测读取时**只允许 `visible_at <= 决策时间`**的记录（X-23）。
- **财务数据按「首次披露日」而非「报告期」入库**——2025 年报的可见时间是 2026 年披露日，不是 2025-12-31。
- **无发布时点的数据源（如社交情绪流）在回测模式下自动禁用并提示**，不让它污染回测结论。
- 这套机制直接对应 `PRD.md` FR-1.4 与 AC-11；实现后须有专门单测证明"用未来数据会被拒绝"。

---

## 交付要求

按 `prompts/_rules.md` 第二节的四段输出。第 2 段必须包含：

- `cargo test -p core --lib data` 的真实输出
- `cargo test -p core --lib store` 的真实输出
- **一次真实的 westock 调用输出**（可以真的调一次 `westock universe --market hs --type stock --json`，贴真实结果与耗时）
- 一次真实的全市场清单拉取结果（应有 5581 只）

---

## 验收标准

| AC | 内容 |
|---|---|
| AC-01 | 所有取数经统一客户端，`--json` 解析，零 Markdown 解析 |
| AC-02 | 超时 / 退出码 / schema 不符均返回结构化错误，不 panic |
| AC-03 | 代码格式校验严格；名称多候选不自动选择；注入串被拒 |
| AC-04 | 指数 / 板块 / 全市场清单均可展开为标的池 |
| AC-05 | 增量缓存生效；断点续采可用；缺失分片自动重拉 |

**Gate（G1）**：

- [ ] AC-01 ~ AC-05 全通过
- [ ] 12 张表建好，迁移脚本幂等
- [ ] 全市场清单拉取完成率 100%
- [ ] 中断采集后能从断点恢复，已取分片不重复拉取
