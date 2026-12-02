# 量化智投终端（QuantAgent） — 工程契约

| 项目 | 内容 |
|---|---|
| 文档版本 | v1.0 |
| 文档状态 | 待评审 |
| 适用阶段 | 全部 P0 阶段 |
| 关联文档 | `PRD.md`、`技术方案.md`、`实施计划.md`、`API.md`、`README.md` |

> 本文是**写代码前必读**的工程纪律手册。每一条「铁律」都对应可执行的断言或测试，`CONTRACT.md` §13 给出对应的测试真源。

---

## 1. 模块依赖契约

### 1.1 分层依赖方向

```mermaid
graph TB
    UI[ui/ 前端] --> IPC[core/src/ipc]
    IPC --> AGENT[core/src/agent]
    IPC --> BT[core/src/backtest]
    IPC --> RISK[core/src/risk]
    IPC --> FACTOR[core/src/factor]
    AGENT --> RISK
    AGENT --> FACTOR
    BT --> FACTOR
    BT --> RISK
    RISK --> STORE[core/src/store]
    FACTOR --> STORE
    BT --> STORE
    PAPER[core/src/paper] --> STORE
    RISK --> PAPER
    DATA[core/src/data] --> STORE
    FACTOR --> DATA
    BT --> DATA
    AUDIT[core/src/audit] --> STORE
```

**允许方向**：上层可以调用下层，**下层不得调用上层**。`core/src/store` 是叶子，不依赖任何业务模块。

### 1.2 铁律 D 系列

| 编号 | 铁律 | 违反后果 |
|---|---|---|
| D-1 | **只有 `core/src/risk` 模块可以判定一笔意图是否可执行** | 判定逻辑散落会导致存在绕过风控的旁路 |
| D-2 | **只有 `core/src/paper` 与 `core/src/backtest` 可以写成交记录** | 第三方写入会破坏 V-1 持仓守恒与账本对账 |
| D-3 | **只有 `core/src/audit` 可以写 `audit_log`** | 审计流若可被旁路写入，则失去合规证据价值 |
| D-4 | **只有 `core/src/data` 可以 spawn `westock` 进程** | 其他模块直接 spawn 会绕过超时、重试与并发控制 |
| D-5 | **只有 `core/src/agent` 可以调用 LLM** | 散落的 LLM 调用无法保证快照绑定与提示词版本记录 |
| D-6 | **回测与模拟盘必须调用同一个 `execute_fill` 实现** | 两套实现会导致回测收益与模拟盘收益系统性偏离 |
| D-7 | **只有 `core/src/store` 可以执行 SQL** | 分散的 SQL 难以统一事务边界与参数化 |
| D-8 | **前端不得自行计算仓位、费用或风控判定结果** | 前端算出的结果可被篡改，且与后端不一致 |
| D-9 | **只有 `core/src/store` 可以写 `positions`** | 持仓是 T+1 守恒的基础（V-1） |
| D-10 | **`core/src/data` 不得直接依赖 `core/src/agent`** | 采集层若依赖 Agent 层会形成循环依赖 |

### 1.3 混合语言层铁律 M 系列

> 三层架构（Rust 编排 / C 接缝 / C++ 数值）的边界纪律。违反后果列是强制说明，不是建议。

| 编号 | 铁律 | 违反后果 |
|---|---|---|
| M-1 | **`unsafe` 只允许出现在 `crates/core/src/ffi/` 内** | unsafe 扩散到业务模块后，内存安全保证失效，D-3/D-11 的基础崩塌 |
| M-2 | **C ABI 层只暴露基础类型与不透明句柄**，禁止暴露 C++ 类、STL 容器、引用、智能指针 | ABI 随编译器/标准库版本变化，跨工具链移植失败 |
| M-3 | **C++ 层禁止使用异常**（错误一律用返回码表达） | 异常跨 FFI 边界传播是未定义行为，进程可能直接崩溃 |
| M-4 | **C++ 层热路径禁止动态分配**，工作区必须预分配并复用 | 热路径 malloc 抖动造成信号延迟长尾，实测可致数十倍抖动 |
| M-5 | **纯 C 热路径函数由 C 层直接导出**，Rust 直接调用，不绕经 C++ | 多余的二次 FFI 跳转（52 ns/次）叠加到高频路径 |
| M-6 | **Rust 侧必须校验 C/C++ 的每一个返回值**（长度、范围、错误码） | C++ 侧自检不能替代调用侧防御，脏数据会流入因子计算 |
| M-7 | **三层各自独立可测**，不得互相依赖对方的测试夹具 | 一层的 bug 阻塞另一层验证，排障成本剧增 |
| M-8 | **禁止手写汇编实现核心逻辑** | 实测比 `-O3` 的 C++ 慢 2 倍，且 ABI 传参错误直接产出错误结果（实测踩到 `inf`） |
| M-9 | **C++ 运行时（libstdc++/libgcc）必须静态链接进产物**，不得外泄为运行时 DLL 依赖 | 用户机器缺 DLL 导致 exe 无法启动，违反 FR-9.1.2「无预装运行时」 |
| M-10 | **构建工具链统一**：Rust 与 C/C++ 必须使用同一 ABI（GNU 或 MSVC），禁止混链 | 混链时链接器报 undefined reference，或产生隐蔽的内存布局不一致 |

### 1.4 模块间接口签名

```rust
// core/src/agent → core/src/risk
pub trait RiskEvaluator {
    fn evaluate(&self, intent: &TradeIntent, book: &Account, thresholds: &RiskThresholds)
        -> GateVerdict;
}

// core/src/agent → core/src/factor
pub trait FactorProvider {
    fn factor_values(&self, factor_id: &str, symbols: &[String], date: NaiveDate)
        -> Result<Vec<FactorValue>>;
}

// core/src/backtest | core/src/paper → 共享成交实现
pub trait FillExecutor {
    fn execute_fill(&self, order: &Order, bar: &Bar, book: &mut Account) -> FillOutcome;
}

// core/src/data → 上游
pub trait DataSource {
    fn fetch_bars(&self, symbol: &str, period: Period, range: DateRange, fq: AdjustMode)
        -> Result<Vec<Bar>>;
    fn fetch_universe(&self) -> Result<Vec<SymbolInfo>>;
}

// core/src/paper → core/src/broker（实盘预留，P0 仅定义）
pub trait Broker {
    fn query_cash(&self) -> Result<CashSnapshot>;
    fn query_positions(&self) -> Result<Vec<BrokerPosition>>;
    fn place_order(&self, req: &OrderRequest) -> Result<String>;
    fn cancel_order(&self, order_id: &str) -> Result<()>;
    fn query_fills(&self, order_id: &str) -> Result<Vec<BrokerFill>>;
}
```

---

## 2. 并发与线程模型

### 2.1 进程拓扑

| 进程 | 数量 | 说明 |
|---|---|---|
| QuantAgent 主进程 | 1 | Tauri 壳 + Rust 核心 + WebView2 |
| `westock.exe` | 0..8 短任务 | 每次调用独立进程，生命周期与调用一一对应 |
| LLM 服务端 | 远端 | 出网 HTTPS |

### 2.2 并发限制矩阵

| 资源 | 上限 | 依据 | 越限行为 |
|---|---|---|---|
| 重任务（回测）并发 | 1 | NFR-P4 | 排队，不报错 |
| 数据采集并发 | 8（默认 4） | D-10 | 排队 |
| LLM 并发请求 | 3（三 Agent） | FR-4.2 | 固定并发，不动态扩容 |
| SQLite 写连接 | 1 | WAL 单写 | 等待 |
| SQLite 读连接 | 4 | — | 等待 |
| 事件队列深度 | 1024 | — | 丢弃进度类事件并置 `dropped` |

### 2.3 铁律 C 系列

| 编号 | 铁律 |
|---|---|
| C-1 | 任何持有 `&mut Account` 的代码必须运行在单一执行上下文，不得跨线程共享可变引用 |
| C-2 | LLM 请求必须使用 `tokio::time::timeout` 包裹，禁止无超时 await |
| C-3 | spawn `westock` 后必须 kill 孤儿进程：父进程退出时子进程一并终止 |
| C-4 | 写事务必须短小，禁止在事务内发起 LLM 或上游网络调用 |
| C-5 | 回测任务持有全局信号量期间不得持有数据库连接 |

### 2.4 风控阈值硬约束（不可配置突破）

阈值默认值见 `docs/PRD.md` §19.12（唯一真源），此处只声明硬约束：

| 阈值 | 默认值 | 硬顶 | 突破硬顶时 |
|---|---|---|---|
| 单票仓位上限 | 0.20 | 0.50 | 拒绝保存，保留原值（F-2） |
| 单日总仓位上限 | 0.80 | 1.00 | 拒绝保存 |
| 单日最大交易笔数 | 20 | 100 | 拒绝保存 |
| 单笔最大金额 | 50000 元 | 500000 元 | 拒绝保存 |

> 关闭风控的行为本身受 `prompts/_rules.md` 的 X-2 禁止：配置中出现任何关闭类字段一律拒绝加载（F-1）。

---

## 3. 状态机契约

### 3.1 订单状态机

```mermaid
stateDiagram-v2
    [*] --> PendingRisk
    PendingRisk --> Rejected: 风控拒绝
    PendingRisk --> Trimmed: 风控裁剪
    PendingRisk --> PendingMatch: 风控放行
    Trimmed --> PendingMatch
    PendingMatch --> PartialFilled
    PendingMatch --> Filled
    PendingMatch --> Cancelled
    PartialFilled --> Filled
    PartialFilled --> Cancelled
    Filled --> [*]
    Cancelled --> [*]
    Rejected --> [*]
```

**非法迁移**（必须被拒绝并返回 `ORDER_INVALID_STATE`）：

| 从 | 到 | 原因 |
|---|---|---|
| `Rejected` | 任意可成交状态 | 已拒绝的订单不得复活（V-3） |
| `Filled` | 任意状态 | 已成交订单终态 |
| `Cancelled` | 任意状态 | 已撤单终态 |
| `PendingRisk` | `Filled` / `PartialFilled` | 必须先过风控 |
| `Trimmed` | `Rejected` | 裁剪后只能继续成交或取消 |

### 3.2 Agent 决策状态机

```mermaid
stateDiagram-v2
    [*] --> Building: 触发
    Building --> Snapshotting: 上下文构建完成
    Snapshotting --> Running: 快照冻结完成
    Running --> Aggregating: 三 Agent 全部返回或超时
    Aggregating --> Validating: 产出候选意图
    Validating --> Rejected: 校验不通过
    Validating --> GateChecking: 校验通过
    GateChecking --> Rejected: 风控拒绝
    GateChecking --> Trimmed: 风控裁剪
    GateChecking --> Executing: 风控放行
    Trimmed --> Executing
    Rejected --> [*]
    Executing --> [*]
```

### 3.3 持仓 T+1 状态

```mermaid
stateDiagram-v2
    [*] --> Frozen: 当日买入
    Frozen --> Available: 下一个交易日开盘
    Available --> Available: 部分卖出
    Available --> Closed: 全部卖出
```

**不变量**：

| 编号 | 不变量 | 断言位置 |
|---|---|---|
| V-1 | `available_qty + frozen_qty == total_qty` | `positions.rs` 每次写入后 assert |
| V-2 | `account.cash >= 0` | `Account::apply_fill` 内 assert |
| V-3 | 订单不可从 `Rejected` 迁移到任何可成交状态 | 状态机转移表 |
| V-4 | 风控配置中不存在任何布尔型"启用/禁用风控"字段 | 配置加载器 schema 白名单 |
| V-5 | 一个 `session_id` 对应且仅对应一个 `snapshot_id` 与一个 `prompt_version` | `agent_traces` 唯一索引 |
| V-6 | 每个决策会话至少有 bull / bear / risk 三条 role 记录 | 会话结束前 assert |
| V-7 | 回测与模拟盘调用同一 `execute_fill` | 集成测试 IT-1 与 IT-2 比对 |
| V-8 | `audit_log` 只增不改不删 | 仓储层不暴露 UPDATE/DELETE 路径 |

---

## 4. 错误传播契约

### 4.1 异常层级

```text
QuantAgentError
├─ InputError        // 参数非法，用户可修正
├─ DataError         // 上游/缓存问题，多数可重试
├─ ComputeError      // 因子/回测计算失败
├─ AgentError        // LLM 与意图相关
├─ RiskError         // 风控拒绝与配置非法
├─ TradingError      // 订单与账本
├─ AuditError        // 审计写入
└─ StorageError      // 数据库与文件系统
```

### 4.2 传播规则

| 规则 | 内容 |
|---|---|
| P-1 | 每个错误必须映射到 `API.md` §1.2 的错误码，不允许裸字符串 |
| P-2 | 错误向上传播时**不得丢失原始原因**（保留 `source`） |
| P-3 | 跨层传播的错误必须携带足够的定位信息（symbol / run_id / session_id） |
| P-4 | 面向用户的 `message` 必须是简体中文且不暴露堆栈与 SQL |

### 4.3 安全类 fail-closed 规则

| 编号 | 场景 | 必须行为 |
|---|---|---|
| F-1 | 风控配置含关闭类字段 | **拒绝加载 + 告警**，不使用默认配置继续运行 |
| F-2 | 风控阈值超出硬顶（单票 > 0.50） | **拒绝保存 + 保留原值** |
| F-3 | 审计写入失败 | **中止该决策的后续执行**，不允许"决策已发生但没留痕" |
| F-4 | 上游数据 schema 不符 | **中止该分片采集**，不使用脏数据 |
| F-5 | LLM 返回无法解析 | **拒绝该意图**，不猜测意图 |
| F-6 | 意图理由未引用指标 | **拒绝意图**，记 `INTENT_INVALID_REASONING` |
| F-7 | 意图引用未注册因子 | **拒绝意图**，记 `INTENT_UNKNOWN_FACTOR` |
| F-8 | 磁盘空间低于阈值 | **停止新写入 + 明确报错**，不静默丢数据 |
| F-9 | 路径越界 | **拒绝写入**，不尝试"修正路径" |

> **禁止**：检测到异常仍执行并仅记录日志。安全类异常一律中断当前操作。

---

## 5. 超时与重试矩阵

| 调用 | 超时 | 重试 | 退避 | 失败后行为 |
|---|---|---|---|---|
| `westock` 单次调用 | 30s（`CLI_TIMEOUT_MS`） | 2 次 | 指数 1s | 返回 `UPSTREAM_TIMEOUT` |
| `westock` 遇限流 | 30s | 2 次 | 指数 1s + 并发减半 + 暂停 30s | 返回 `UPSTREAM_RATE_LIMIT` |
| LLM 单 Agent | 40s（`AGENT_TIMEOUT_MS`） | 2 次 | 线性 2s | 该 Agent 标记 `truncated` |
| LLM 单轮总时长 | 45s（`AGENT_ROUND_TIMEOUT_MS`） | — | — | 中止本轮，不产出半成品意图 |
| SQLite 写 | 5s | 3 次 | 立即 | 返回 `StorageError` |
| 文件写入 | 10s | 1 次 | — | 返回错误并清理半成品文件 |
| 审计写入 | 与业务同事务 | — | — | 触发 F-3，中止决策 |

---

## 6. 资源生命周期

| 资源 | 创建 | 释放 | 约束 |
|---|---|---|---|
| `westock` 子进程 | 每次调用 spawn | 调用结束 kill + wait | 必须设置超时；父进程退出时子进程一并终止（C-3） |
| SQLite 连接 | 应用启动时建连接池 | 应用退出时关闭 | 写连接固定 1 条 |
| LLM HTTP 连接 | 懒创建 | 进程退出 | 空闲 90s 自动回收 |
| 快照目录 | 决策开始时创建 | 保留至过期清理 | 过期策略 `SNAPSHOT_RETENTION_DAYS` |
| 回测工作区 | 任务开始时分配 | 任务结束（含取消）立即释放 | 峰值 ≤ 420 MB |
| 事件缓冲 | 环形缓冲常驻 | — | 深度 1024 |

**优雅关闭顺序**：停止接收新 IPC 命令 → 取消运行中的回测 → 等待 LLM 请求结束或超时 → 提交未完成事务 → 关闭数据库连接 → 退出。

---

## 7. 数据一致性契约

| 编号 | 契约 |
|---|---|
| I-1 | 订单创建与成交记录写入必须在**同一事务**内完成 |
| I-2 | 持仓变更与资金变更必须在**同一事务**内完成 |
| I-3 | 决策记录（session + traces + intent）必须在**同一事务**内完成 |
| I-4 | 幂等键在事务内检查（唯一索引），不靠应用层先查后写 |
| I-5 | 缓存分片写入采用"临时文件 + 原子重命名"，避免半写文件被当作有效缓存 |
| I-6 | 回测产生的订单与成交与模拟盘共用同一张表，用 `source` 字段区分（`backtest` / `paper`） |
| I-7 | 审计日志只追加，不 UPDATE 不 DELETE（V-8） |

---

## 8. 权限边界契约

| 编号 | 契约 |
|---|---|
| P-1 | 权限校验在 Rust 核心执行；前端隐藏按钮不构成权限控制 |
| P-2 | 每个命令在 `API.md` §1.3 表中必须有权限点；未登记的命令直接拒绝执行 |
| P-3 | 合规观察者视角的所有命令为只读，不提供任何写路径 |
| P-4 | `audit.export_package` 与 `paper.reset_account` 需显式 `confirm: true` 参数 |

---

## 9. 输入输出内容契约

### 9.1 送模型形态

送给 LLM 的上下文必须**脱敏**（NFR-SEC4）：

| 可发送 | 禁止发送 |
|---|---|
| 标的代码与名称 | 账户总资产与可用资金精确值 |
| 因子值、涨跌幅、成交额 | 完整持仓明细与成本 |
| 近 N 根 K 线的关键字段 | 完整 K 线序列（仅裁剪后的关键点） |
| 历史回测的绩效摘要 | 逐笔交易明细 |
| 市场概览统计值 | 审计日志内容 |

### 9.2 收回形态

模型输出必须为可解析的 JSON 结构；解析失败即 `LLM_INVALID_RESPONSE`。

### 9.3 强制不变量 assert 清单

| 编号 | 断言 | 位置 |
|---|---|---|
| A-1 | 意图的 `cited_factors` 每项都存在于因子注册表 | `agent/validate.rs` |
| A-2 | 意图的 `reasoning` 至少包含一个已注册因子名 | `agent/validate.rs` |
| A-3 | 意图的 `side` 为 `Buy` / `Sell` / `Observe` 之一 | `agent/validate.rs` |
| A-4 | `target_weight ∈ [0, 1]` | `agent/validate.rs` |
| A-5 | `limit_price` 在当日涨跌停区间内 | `risk/gate.rs` |
| A-6 | 买入数量为 `LOT_SIZE` 整数倍且 ≥ 100 | `risk/gate.rs` |
| A-7 | 卖出数量 ≤ `available_qty` | `risk/gate.rs` |
| A-8 | 成交后 `cash >= 0` | `Account::apply_fill` |
| A-9 | 成交后 `available_qty + frozen_qty == total_qty` | `positions.rs` |
| A-10 | 一个 session 的 traces 恰含 bull / bear / risk / aggregator 四条 role | `agent/session.rs` |
| A-11 | 聚合后的 `confidence ∈ [0, 1]` | `agent/aggregate.rs` |
| A-12 | 所有写入路径经 `is_within_allowed_dir` 校验 | `store/path.rs` |

---

## 10. 日志与追踪契约

| 级别 | 用途 | 示例 |
|---|---|---|
| `error` | 需要人介入 | 审计写入失败、上游 schema 不符 |
| `warn` | 降级但继续 | 意图被拒、风控裁剪、响应截断 |
| `info` | 关键业务节点 | 回测开始/结束、决策轮次、成交 |
| `debug` | 细节 | 缓存未命中、参数拼装 |

**必带字段**：`ts`（ISO8601 带时区）、`level`、`module`、`event`（事件 ID）、`msg`（简体中文）、`trace_id`（有则带）。

**禁止**：日志中出现 API Key、完整账户资产快照、完整持仓明细。

---

## 11. i18n 与文案契约

| 编号 | 契约 |
|---|---|
| L-1 | 所有用户可见文案为简体中文（NFR-MNT1） |
| L-2 | 技术标识符（变量名、字段名、命令名、文件路径）保留英文，属例外 |
| L-3 | 第三方库硬编码文案若不可翻译，须在界面上以中文说明覆盖 |
| L-4 | 禁止出现收益承诺表述（保本、稳赚、必涨、无风险等），构建期扫描拦截 |
| L-5 | 错误提示须给出可执行的下一步动作，不只描述现象 |

---

## 12. 兼容性与版本契约

| 编号 | 契约 |
|---|---|
| C-1 | 数据库 schema 变更走迁移脚本，迁移必须幂等且可回滚 |
| C-2 | `westock` 版本固定，升级须跑全量回归并记录到变更记录 |
| C-3 | 提示词版本一经发布不修改内容，只能新增版本（历史决策可复现） |
| C-4 | 导出文件带格式版本字段，后续可识别 |
| C-5 | 审计包含 `manifest.json`，记录软件版本、schema 版本、导出区间 |

---

## 13. 测试契约

### 13.1 模块覆盖率表

| 模块 | 必测点 | 最低覆盖率 |
|---|---|---|
| `data` | JSON 解析、错误映射、超时、重试、断点续采、路径校验、代码格式校验 | 85% |
| `factor` | 每个因子的正常/边界/空数据三态、标准化、中性化、确定性 | 80% |
| `backtest` | T+1、停牌、涨跌停、整手、费用三场景、指标样本不足、确定性 | 90% |
| `agent` | 意图校验全部 assert、并行超时、聚合分歧、幂等、快照绑定 | 85% |
| `risk` | 八类闸门逐条、裁剪记录、阈值版本、不可关闭性、申报速率自监测 | 95% |
| `paper` | 撮合、账本守恒、T+1 分区、净值、订单状态机 | 90% |
| `audit` | 四要素落库、回放一致性、只追加、导出断点续导 | 85% |
| `store` | 事务边界、幂等键、迁移幂等 | 80% |

### 13.2 契约测试清单

| 编号 | 契约测试 | 断言 |
|---|---|---|
| CT-01 | 风控配置注入关闭字段 | 加载失败并告警（V-4、F-1） |
| CT-02 | 意图引用未注册因子 | 拒绝，错误码 `INTENT_UNKNOWN_FACTOR`（A-1） |
| CT-03 | 意图理由无因子引用 | 拒绝，错误码 `INTENT_INVALID_REASONING`（A-2、F-6） |
| CT-04 | 单票仓位超上限 | 裁剪至上限，前后值均记录（FR-5.2.6） |
| CT-05 | 单票阈值设为 0.6 | 拒绝保存，原值不变（F-2） |
| CT-06 | 当日买入当日卖出 | 拒绝，`INSUFFICIENT_POSITION`（A-7） |
| CT-07 | 买入 150 股 | 拒绝，`LOT_SIZE_VIOLATION`（A-6） |
| CT-08 | 涨停价买入 | 拒绝，`PRICE_OUT_OF_BAND`（A-5） |
| CT-09 | 同快照同策略重复决策 | 第二次返回首次结果，无新订单（FR-4.6） |
| CT-10 | 同输入两次回测 | 逐笔明细完全一致 |
| CT-11 | 审计写入注入失败 | 决策中止，不产生订单（F-3） |
| CT-12 | 路径穿越写入 | 拒绝，`PATH_ESCAPE`（A-12） |
| CT-13 | 上游返回非法 JSON | 报 `UPSTREAM_SCHEMA`，保留样本，不 panic |
| CT-14 | LLM 返回非 JSON | 拒绝该意图，`LLM_INVALID_RESPONSE`（F-5） |
| CT-15 | 多空置信度差 0.5 | 输出 `Observe` 意图（FR-4.3.2） |
| CT-16 | Agent 响应超时 | 该 Agent 标记 truncated，其余 Agent 正常完成 |
| CT-17 | 磁盘写入模拟失败 | 明确报错，不产生半写文件（I-5） |
| CT-18 | 审计包导出中断 | 支持断点续导（FR-8.3.1） |
| CT-19 | 持仓部分卖出 | `available + frozen == total` 仍成立（V-1） |
| CT-20 | 成交后资金为负 | assert 触发，回滚事务（V-2） |
| CT-21 | 回测与模拟盘同输入 | 成交结果逐笔一致（V-7、D-6） |
| CT-22 | 会话结束缺 role 记录 | assert 失败（V-6） |
| CT-23 | 因子计算两次 | 值完全一致（FR-2.3.2） |
| CT-24 | 成交笔数 < 30 | 指标显示"样本不足"而非 0（FR-3.5.1） |

---

## 14. 契约速查卡（Review Checklist）

提交前逐条打勾：

- [ ] 新增的对外命令已在 `API.md` 登记（含参数、返回、权限点、超时）——对应 `_rules.md` 的 X-20
- [ ] 新增的错误码已进 `API.md` §1.2 字典
- [ ] 新增的模块没有违反 D-1 ~ D-10 任一铁律
- [ ] 所有 SQL 走 `core/src/store` 且使用参数化查询（D-7）
- [ ] 所有文件写入路径经 `is_within_allowed_dir` 校验（A-12）
- [ ] 所有新增 assert 已登记进 §9.3 清单
- [ ] 新增的安全类异常遵循 fail-closed，未出现"记录日志后继续执行"
- [ ] 单元测试覆盖正常/边界/空数据三态，未使用 sleep 与真实外部依赖
- [ ] 断言消息与用户可见文案为简体中文
- [ ] 未引入收益承诺表述
- [ ] 若改动回测或费用逻辑，`CT-10` 与 `CT-21` 已跑通
- [ ] 若改动风控逻辑，`CT-01` ~ `CT-05` 已跑通
- [ ] 若改动 Agent 逻辑，`CT-09`、`CT-14` ~ `CT-16`、`CT-22` 已跑通
- [ ] 参数变更已同步 `PRD.md` §19.12 参数表（唯一真源）
