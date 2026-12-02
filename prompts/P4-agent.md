# P4 · Agent 编排

## 目标

实现三 Agent 并行（多头 / 空头 / 风控视角）、辩论聚合、意图校验、决策幂等、复盘反思。**每次决策绑定数据快照与提示词版本**，四要素齐全可审计。

对应任务：`实施计划.md` T-3.1 ~ T-3.7（14 人日）。

---

## 执行前强制前置检查

1. `ls crates/core/src/agent/` 确认模块骨架存在（P0 产出）。
2. 确认 `core/src/data` 的 `create_snapshot` 可用（P1 的 T-1.8 产出）。
3. 确认 `core/src/factor` 的因子查询接口与因子注册表可用（P2 产出）。
4. 确认 `agent_sessions` 与 `agent_traces` 表已建（P1 的 T-1.4 产出）。
5. 确认 `docs/PRD.md` §19.6 的 `DecisionContext` / `TradeIntent` 结构定义——**直接照此实现，不要改字段语义**。
6. 确认 `docs/PRD.md` §21.3 的 LLM 接入约定（协议、超时、温度、密钥存储）。

> **LLM API Key 尚未提供**：若尚未配置，先把客户端实现完并用**固定响应桩**完成全部测试，把真实联调放到第 4 段「未完成与存疑」里明确说明。这不是阻塞——客户端本身不依赖真实密钥即可验证。
>
> **前置缺失时的正确行为是「停下来报告」，不是造一个假的替代品**：任一前置产物缺失 → 立即停止并在第 3 段说明缺什么。**禁止自行创建缺失的前置产物**——那会造出假前置，导致后续全线崩盘。唯一例外是本条的 API Key（用固定响应桩替代真实调用）。

---

## 分任务

### T-3.1 LLM 客户端

- OpenAI 兼容的 `/chat/completions`，地址与模型名可配。
- 温度固定 0.2（参数表 `AGENT_TEMPERATURE`）。
- **超时 40 秒**（`AGENT_TIMEOUT_MS`），重试 2 次线性退避 2 秒。
- **三次失败则中止本轮，明确报错，不产出半成品意图**（FR-4.2.2）。
- 密钥存 Windows 凭据管理器，配置文件只存引用键名（X-9）。
- 每次请求携带 `snapshot_id` 与 `prompt_version` 作为元数据。

### T-3.2 提示词版本管理

- 提示词存 `config/prompts/<name>@<version>.md`。
- **变更只能新增版本文件，不覆盖旧版**（X-18）——这是历史决策可复现的前提。
- 提供版本列表与读取接口。

### T-3.3 三 Agent 并行

- 多头 / 空头 / 风控视角三路**并行**发起，各自独立调用 LLM，各自记录完整响应。
- 单 Agent 超时**不影响**其他 Agent（各自独立超时）。
- 每个 Agent 的响应记录到 `agent_traces`：`role`、`raw_response`、`is_truncated`、`confidence`。
- 会话结束时必须有 bull / bear / risk / aggregator 四条 role 记录，否则 assert 失败（V-6）。

### T-3.4 辩论聚合

- 聚合器读取三份输出，产出最终意图。
- **置信度差 > 0.3 → 输出观望（Observe）意图**，不强行选边（FR-4.3.2）。
- 聚合过程本身要落库（`role: "aggregator"`）。
- 有效推理字符占比 < 30% → 标记 `LOW_SIGNAL_RATIO`（FR-4.3.3）。
- 响应超长被截断 → 标记 `TRUNCATED`，**不视为完整推理**（FR-4.2.3）。

### T-3.5 意图校验

对每个意图逐条校验（**任一不过即拒绝该意图**）：

| 断言 | 错误码 |
|---|---|
| 结构可解析 | `LLM_INVALID_RESPONSE` |
| `side` ∈ {Buy, Sell, Observe} | `INTENT_INVALID_REASONING` |
| `target_weight` ∈ [0, 1] | `INTENT_INVALID_REASONING` |
| `cited_factors` 每项都在因子注册表 | `INTENT_UNKNOWN_FACTOR` |
| `reasoning` 至少引用一个已注册因子名 | `INTENT_INVALID_REASONING` |
| `confidence` ∈ [0, 1] | `INTENT_INVALID_REASONING` |

### T-3.6 决策幂等

- 幂等键 = `snapshot_id + prompt_version + strategy_id`。
- 重复触发时**复用首次结论，不重复产生订单**（FR-4.6）。
- 幂等键靠数据库唯一索引在事务内检查，不靠先查后写（I-4）。

### T-3.7 复盘反思

- 每日收盘后生成复盘记录：当日决策、结果归因、改进建议。
- 复盘结论**必须关联到具体的历史决策记录 ID**（FR-4.5.1）。

---

## 交付要求

按 `prompts/_rules.md` 第二节的四段输出。第 2 段必须包含：

- `cargo test -p core --lib agent` 的真实输出
- **意图校验全部拒绝路径的测试输出**（6 条断言逐条通过）
- **幂等验证**：连续触发两次，输出显示第二次复用了首次结论、订单数未增加
- **四要素齐全性验证**：一条完整决策的 `session_id` 对应的 traces 与 snapshot 是否齐全

---

## 验收标准

| AC | 内容 |
|---|---|
| AC-10 | 意图结构化；理由必须引用具体指标；因子必须已注册 |
| AC-11 | 每次决策绑定快照 ID 与提示词版本；四要素齐全 |
| AC-18 | 三 Agent 并行产出独立意见；聚合过程可追溯 |
| AC-19 | 响应截断与低信号密度被正确标记 |
| AC-20 | 复盘关联到具体历史决策 ID |
| AC-21 | 同快照同策略同提示词版本只执行一次 |

**Gate（G3）**：

- [ ] AC-10、AC-11、AC-18 ~ AC-21 全通过
- [ ] 6 条意图校验断言逐条有测试
- [ ] 幂等验证通过
- [ ] 会话四要素齐全性验证通过
