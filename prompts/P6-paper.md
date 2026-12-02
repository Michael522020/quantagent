# P6 · 模拟盘

## 目标

实现模拟撮合、T+1 持仓分区账本、净值曲线、订单状态机。**成交逻辑必须与回测共用同一个 `execute_fill`**。

对应任务：`实施计划.md` T-4.5 ~ T-4.8（8 人日）。
> 模拟盘重置（FR-6.6 / AC-24）在实施计划中归入 T-4.6（账本），本提示词一并覆盖。

---

## 执行前强制前置检查

1. `ls crates/core/src/paper/` 确认模块骨架存在（P0 产出）。
2. 确认 `core/src/risk` 的 `GateVerdict` 与阈值接口可用（P5 产出）。
3. 确认 `core/src/backtest` 的成交实现存在（P3 产出）——**本阶段要复用它，不是重写**。
4. 确认 `orders` / `fills` / `positions` 表已建（P1 的 T-1.4 产出）。
5. 读 `docs/PRD.md` §19.8 的订单状态机图与 §7.6 的 FR-6.1 ~ FR-6.6。
6. 读 `docs/CONTRACT.md` §3.1 状态机的非法迁移表与 §7 数据一致性契约。

> 任一前置缺失 → 停止并报告。**尤其不能因为回测的成交代码"写得比较糙"就自己复制一份**——那正是 D-6 要防的事。

---

## 分任务

### T-4.5 模拟盘撮合

- 实现 `FillExecutor` trait 的 `execute_fill`，**位置放在 `core/src/backtest` 与 `core/src/paper` 共用的模块**（例如 `core/src/execution/`），两边都调它。
- 限价撮合：买入挂单价 ≥ 可成交价才成交；卖出挂单价 ≤ 可成交价才成交。
- 成交价按对手方限价规则确定。
- **集成测试 IT-1 与 IT-2 必须比对：同一笔订单在回测与模拟盘中的成交结果逐笔一致**（CT-21、V-7）。

> 若当前 `execute_fill` 位于 `core/src/backtest` 内，**要把它提取到共用模块**，而不是在 paper 里调 backtest 的私有函数——否则依赖方向会倒置（`paper` 不应依赖 `backtest`）。

### T-4.6 账本与 T+1 分区

- `Account`：可用资金、持仓、成本、已实现盈亏、浮动盈亏。
- `positions` 表的 `available_qty` / `frozen_qty` 分区：当日买入进 `frozen_qty`，下一个交易日开盘解冻到 `available_qty`。
- 每次写入后 assert：
  - `available_qty + frozen_qty == total_qty`（V-1）
  - `cash >= 0`（V-2）
- 成交、持仓、资金变更**必须在同一事务内**（I-2）。
- 事务内禁止网络调用（C-4）。

### T-4.7 净值曲线

- 按日绘制净值点：`{ date, equity, benchmark }`。
- 支持与基准指数对比。
- 初始资金可配（默认 1000000）。

### T-4.8 订单状态机

实现 `docs/PRD.md` §19.8 的状态机与 `docs/CONTRACT.md` §3.1 的非法迁移表。

- 合法路径：`PendingRisk → (PendingMatch | Trimmed | Rejected) → PendingMatch → (PartialFilled → Filled | Cancelled) | Filled | Cancelled | Rejected`
- 非法迁移必须被拒绝并返回 `ORDER_INVALID_STATE`。
- **订单不可从 `Rejected` 迁移到任何可成交状态**（V-3）。
- 状态迁移表用数据驱动（枚举 + 允许转移集合），便于测试穷举。

### 附加：模拟盘重置（FR-6.6，归入 T-4.6 实现）

- `paper.reset_account`：清空持仓与资金，恢复初始资金。
- **需二次确认**（API 契约要求 `confirm: true`），且操作留痕到审计日志（FR-6.6）。

---

## 交付要求

按 `prompts/_rules.md` 第二节的四段输出。第 2 段必须包含：

- `cargo test -p core --lib paper` 的真实输出
- **CT-21 的真实输出**：同一订单在回测与模拟盘中的成交结果比对，必须逐笔一致
- **V-1 / V-2 不变量的验证输出**
- **订单状态机非法迁移的测试输出**（穷举所有非法转移，逐条被拒）

---

## 验收标准

| AC | 内容 |
|---|---|
| AC-22 | 撮合正确；账本准确；T+1 分区正确；净值曲线正确；本地账本为权威源 |
| AC-23 | 订单状态机完整，非法迁移被拒 |
| AC-24 | 模拟账户重置需二次确认且留痕 |

**Gate（G4 完成）**：

- [ ] AC-22、AC-23、AC-24 全通过
- [ ] CT-21 通过（回测与模拟盘成交一致）
- [ ] V-1、V-2 断言在每次写入后生效
- [ ] 订单状态机非法迁移全部被拒
- [ ] `execute_fill` 确认为**共用实现**，paper 与 backtest 均依赖它
