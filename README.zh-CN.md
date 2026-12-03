# 量化智投终端（QuantAgent）

[![CI](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml/badge.svg)](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Michael522020/quantagent.svg)](https://github.com/Michael522020/quantagent/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/tauri-2-blue.svg)](https://tauri.app/)
[![Windows](https://img.shields.io/badge/platform-Windows%2010%2F11-lightgrey.svg)](https://github.com/Michael522020/quantagent/releases/latest)

> **Windows 桌面端的沪深 A 股量化交易 Agent 工具**：本地数据采集 → 因子研究 → 事件驱动回测 → 多 Agent 决策 → 确定性风控 → 模拟盘 → 决策链审计回放，全部打包成一个 exe。


<div align="center">

[English](README.md) · **[简体中文](README.zh-CN.md)** · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Português](README.pt.md) · [العربية](README.ar.md)

</div>

| 项目 | 内容 |
|---|---|
| 文档版本 | v1.0 |
| 平台 | Windows 10 / 11 x64 |
| 技术栈 | Rust 内核 + Tauri 2 桌面壳 + React/TypeScript 前端 + SQLite |
| 数据源 | `westock` CLI（腾讯自选股数据接口），随包分发 |
| 一期范围 | 研究 + 回测 + 模拟盘（实盘接口预留，不实现） |
| 许可协议 | MIT |

---

## 下载安装

前往 **[Releases 页面](https://github.com/Michael522020/quantagent/releases)** 下载 v0.1.0：

| 安装包 | 体积 | 说明 |
|---|---|---|
| `QuantAgent-0.1.0-x64-setup.exe` | 2.87 MiB | 推荐。NSIS 向导，中文/English 可选，免管理员权限 |
| `QuantAgent-0.1.0-x64_zh-CN.msi` | 4.02 MiB | Windows Installer 标准向导（简体中文） |

两种安装包功能一致，任选其一。Windows 11 自带 WebView2 运行时，无需另行安装。

> 安装包未做代码签名，首次运行 SmartScreen 可能提示"未知发布者"，选择「更多信息 → 仍要运行」即可。

---

## 能力表

| 能力 | 说明 | 一期 | 位置 |
|---|---|---|---|
| 全市场数据采集 | A 股 5,581 只标的清单、日线/分钟线、财务三表、资金流、板块、交易日历 | ✅ | 数据视图 |
| 因子研究 | 技术指标 9 类 + 基本面 4 类 + **舆情因子（研报评级 / 公告事件 / 新闻热度）** + z-score 标准化 + 市值中性化 | ✅ | 因子视图 |
| 事件驱动回测 | T+1、涨跌停、价格笼子、申报数量、停牌、复权六类 A 股规则内置；佣金/印花税/过户费 | ✅ | 回测视图 |
| 多 Agent 决策 | 多头/空头/风控三视角并行辩论 + 聚合，输出结构化交易意图 | ✅ | 决策监控视图 |
| 确定性风控 | 八类风控闸门，机械拦截，**不可绕过、不可关闭** | ✅ | 风控视图 |
| 模拟盘 | 限价撮合、T+1 持仓分区、账本守恒、净值曲线 | ✅ | 决策监控视图 |
| 决策链审计 | 四要素留痕 + 逐笔回放 + 审计包导出 | ✅ | 合规视图 |
| **实时信号** | **L1 毫秒级买卖点（500 标的全市场 ≤ 50 ms）+ L2 秒级 AI 研判（异步）+ 数据新鲜度展示** | ✅ | 实时监控视图 |
| **三语言内核** | Rust 编排 / C ABI 接缝 / C++ 数值，FFI 往返 52 ns，实测数值一致性 0 偏差 | ✅ | 内核 |
| **金融终端视觉** | 深色专业终端风格、**A股红涨绿跌**、等宽数字、图表配色覆盖、信号卡片双编码 | ✅ | 全局 |
| 实盘下单 | miniQMT / PTrade 适配器 | ❌ 二期 | 仅预留 trait |

**关键口径**：冷启动 ≤ 3 秒；打包体积 ≤ 25 MB；内存峰值 ≤ 2 GB；磁盘占用 ≤ 10 GB；买入最小单位 100 股；单票仓位上限 0.20（硬顶 0.50）。

### 内核提速实测结论（2026-11-25，完整报告见 `docs/research/性能实测报告_20261125.md`）

| 口径 | 实测 |
|---|---|
| 计算层提速（C++ vs Rust） | **4.9% ~ 11.3%** |
| FFI 跨语言净开销 | **2.18 ns/次**（500 标的合计 1.09 μs） |
| **实时场景用户可感知改善** | **0.017 ms（0.0002%）** |
| **回测场景用户可感知改善** | **0.025 ms（2.32%）** |
| 临界点 | 需约 **14 500 倍**计算量，内核才与上游延迟相当 |

> 数值一致性：Rust 与 C++ 两层实现最大偏差 **0.000e+00**（两层可互为交叉验证）。
> **结论：三层架构不该为「提速」做，该为 unsafe 面积最小 + ABI 可移植做。**

### 实时链路延迟（实测，2026-11-25）

| 环节 | Rust | C++ | 手写汇编 | 说明 |
|---|---|---|---|---|
| 全市场因子计算（500 标的 × 13 因子） | **1 810 μs** | 1 844 μs | — | Rust 与 C++ 等价 |
| 全市场买卖点判定（500 标的） | **12 μs** | 6 μs | — | 绝对差可忽略 |
| 风控闸门（单次） | **0.002 μs** | 0.002 μs | — | 持平 |
| z-score 缩放（同任务 20 万次） | — | **0.54 μs** | 1.13 μs | 汇编 **0.48x（慢 2 倍）**，故否决 |
| 二进制体积 | **176 KB** | 281 KB | — | Rust 小 37% |
| L1 信号层端到端（数据已就绪） | **≤ 50 ms** | 目标值 |
| **行情拉取（单只 / 批量 20 只）** | **约 5 086 / 4 301 ms** | **瓶颈在上游，不可压缩** |
| L2 AI 研判 | 3–10 秒 | LLM 推理物理延迟 |

> 结论一：**内核比数据获取快约三个数量级**。实时能力定位为「缓存新鲜度内的毫秒级信号 + 秒级 AI 研判」，而不是「亚秒级全链路」。
> 结论二：**Rust 与 C++ 性能等价（差异 2% 内）**，手写汇编只有 `-O3` C++ 的 **0.48x（慢 2 倍）**——换语言对端到端延迟的影响在百万分之一量级。
> 完整分析见 `PRD.md` §19.5A，基准代码见 `bench/bench.rs`。

---

## 架构图

```mermaid
graph TB
    subgraph UI["Tauri 桌面壳（React + TypeScript）"]
        U1[数据视图]
        U2[因子视图]
        U3[回测视图]
        U4[决策监控视图]
        U5[风控视图]
        U6[合规视图]
    end

    subgraph CORE["Rust 量化内核"]
        S1[data<br/>westock 客户端 + 缓存 + 快照]
        S2[factor<br/>因子计算 + 横截面]
        S3[backtest<br/>事件驱动引擎]
        S4[agent<br/>三 Agent 并行 + 辩论聚合]
        S5[risk<br/>八类风控闸门]
        S6[paper<br/>模拟盘撮合 + 账本]
        S7[audit<br/>决策链留痕 + 回放]
        S8[store<br/>SQLite 仓储层]
    end

    subgraph EXT["外部"]
        E1[westock.exe<br/>行情数据]
        E2[LLM 服务<br/>OpenAI 兼容]
    end

    U1 --> S1
    U2 --> S2
    U3 --> S3
    U4 --> S4
    U5 --> S5
    U6 --> S7
    S3 --> S2
    S2 --> S1
    S4 --> S5
    S5 --> S6
    S4 --> S2
    S6 --> S7
    S1 --> S8
    S2 --> S8
    S3 --> S8
    S4 --> S8
    S6 --> S8
    S7 --> S8
    S1 --> E1
    S4 --> E2
```

**依赖铁律**（详见 `CONTRACT.md` §1.2）：

- 只有 `risk` 能判定意图是否可执行
- 只有 `audit` 能写审计日志
- 只有 `data` 能 spawn `westock`
- 只有 `agent` 能调 LLM
- 回测与模拟盘共用同一个 `execute_fill`

---

## 核心流程图

### 数据到回测报告

```mermaid
flowchart TD
    A[提交回测请求] --> B[参数校验]
    B -->|非法| B1[返回错误<br/>不进引擎]
    B -->|合法| C[查缓存覆盖区间]
    C -->|有缺口| D[增量拉取]
    D -->|失败| D1[保留断点<br/>允许用已有数据继续]
    D -->|成功| E[计算因子]
    D1 --> E
    E --> F[横截面标准化与中性化]
    F --> G[事件驱动循环]
    G --> H{卖出信号?}
    H -->|是| I{T+1 可卖足够?}
    I -->|否| I1[顺延下一交易日]
    I -->|是| J{涨停封板?}
    J -->|是| J1[不成交<br/>计入未成交统计]
    J -->|否| K[撮合成交并计费]
    H -->|否| L{买入信号?}
    L -->|是| M{价格在带内?}
    M -->|否| M1[不成交]
    M -->|是| N[整手 + 资金检查]
    L -->|否 --> O[推进时间轴]
    N -->|资金不足| N1[跳过]
    N -->|通过| K
    I1 --> O
    J1 --> O
    M1 --> O
    N1 --> O
    K --> O
    O --> P{结束?}
    P -->|否| G
    P -->|是| Q[绩效指标]
    Q --> R[报告 + 逐笔明细]
```

### Agent 决策到模拟成交

```mermaid
flowchart TD
    A[触发决策] --> B[构建上下文]
    B --> C[冻结数据快照<br/>生成 snapshot_id]
    C --> D[三 Agent 并行]
    D --> E1[多头]
    D --> E2[空头]
    D --> E3[风控视角]
    E1 --> F[辩论聚合]
    E2 --> F
    E3 --> F
    F --> G{置信度差 > 0.3?}
    G -->|是| G1[观望意图]
    G -->|否| H[交易意图]
    G1 --> I[意图校验]
    H --> I
    I -->|理由无指标引用| I1[拒绝]
    I -->|因子未注册| I2[拒绝]
    I -->|通过| J[风控闸门]
    I1 --> N[写决策记录<br/>四要素留痕]
    I2 --> N
    J --> K{判定}
    K -->|拒绝| K1[记风控事件<br/>回写驳回理由]
    K -->|裁剪| K2[记裁剪前后值]
    K -->|放行| L[生成订单]
    K1 --> N
    K2 --> L
    L --> M[模拟盘撮合]
    M --> O[更新账本与净值]
    O --> N
    N --> P[界面实时展示]
```

---

## 时序图

### 一次 Agent 决策的完整交互

```mermaid
sequenceDiagram
    participant UI as 前端
    participant AG as Agent 编排
    participant DS as 数据服务
    participant ST as 审计层
    participant RG as 风控闸门
    participant PP as 模拟盘
    participant LLM as LLM 服务

    UI->>AG: agent.trigger_decision(strategy_id)
    AG->>DS: 取行情片段 + 因子 + 持仓 + 资金
    DS-->>AG: 决策上下文
    AG->>ST: create_snapshot(上下文) → snapshot_id
    ST-->>AG: snapshot_id
    AG->>AG: 冻结上下文，绑定 prompt_version

    par 多头 Agent
        AG->>LLM: 请求（多头提示词 + 脱敏上下文）
        LLM-->>AG: 推理 + 置信度
    and 空头 Agent
        AG->>LLM: 请求（空头提示词 + 脱敏上下文）
        LLM-->>AG: 推理 + 置信度
    and 风控视角 Agent
        AG->>LLM: 请求（风控提示词 + 脱敏上下文）
        LLM-->>AG: 推理 + 置信度
    end

    AG->>AG: 聚合辩论（置信度差 > 0.3 → 观望）
    AG->>AG: 意图校验（因子白名单 + 指标引用）
    AG->>RG: evaluate(intent, account, thresholds)
    RG-->>AG: Pass / Trim / Reject
    AG->>ST: 写 session + traces + intent + 风控链
    ST-->>AG: 已留痕
    alt 风控放行或裁剪
        AG->>PP: 执行订单
        PP-->>AG: 成交结果
        PP->>ST: 写订单与成交
    end
    AG-->>UI: DecisionResult
    UI-->>AG: 订阅 EVENT_* 事件流
```

### 回测与模拟盘共用成交实现

```mermaid
sequenceDiagram
    participant BT as 回测引擎
    participant PA as 模拟盘
    participant FX as execute_fill (共享)
    participant AC as Account

    BT->>FX: execute_fill(order, bar, account)
    PA->>FX: execute_fill(order, bar, account)
    Note over FX: 唯一实现<br/>T+1 + 涨跌停 + 整手 + 费用
    FX->>AC: apply_fill（原子事务）
    AC-->>FX: 持仓与资金更新
    FX-->>BT: FillOutcome
    FX-->>PA: FillOutcome
```

---

## 输入输出流程

```mermaid
flowchart LR
    subgraph IN["输入"]
        I1[用户操作<br/>标的池 / 参数 / 阈值]
        I2[westock.exe<br/>JSON 输出]
        I3[LLM 响应<br/>JSON]
    end

    subgraph PROC["处理"]
        P1[参数校验层]
        P2[数据服务层]
        P3[因子引擎]
        P4[事件引擎]
        P5[Agent 编排]
        P6[风控闸门]
        P7[撮合与账本]
    end

    subgraph OUT["产物"]
        O1[行情缓存<br/>Parquet]
        O2[因子值<br/>SQLite]
        O3[回测报告<br/>CSV / HTML]
        O4[交易意图<br/>决策记录]
        O5[订单与成交]
        O6[净值曲线]
        O7[审计包<br/>ZIP]
    end

    I1 --> P1
    I1 --> P6
    I2 --> P2 --> O1
    O1 --> P3 --> O2
    O2 --> P4
    O1 --> P4
    P4 --> O3
    O2 --> P5
    I3 --> P5 --> O4
    O4 --> P6 --> P7 --> O5
    P7 --> O6
    P5 --> P7
    O4 --> O7
    O5 --> O7
```

| 输入 | 校验层 | 产物 | 落点 |
|---|---|---|---|
| 股票代码 | 正则 `^(sh\|sz\|bj)\d{6}$` | 标的元信息 | `symbols` 表 |
| 名称 | 长度 ≤ 32，字符集限定；多候选不自动选 | 候选列表 | 界面 |
| 标的池 | 指数/板块代码必须先解析成功 | 成分股列表 | `symbols` 表 |
| 回测参数 | 日期区间、初始资金、因子 ID 白名单 | 回测任务 | `backtest_runs` |
| 风控阈值 | 数值范围 + 硬顶校验 + 关闭字段拒绝 | 阈值版本 | `risk_thresholds`（`audit_log` 留痕） |
| 上游 JSON | serde schema 校验 | 行情数据 | `bars_daily` / 缓存文件 |
| LLM 响应 | JSON 解析 + 因子白名单 + 指标引用必填 | 交易意图 | `agent_traces` / `trade_intents` |
| 导出路径 | 规范化 + 允许目录校验 | 导出文件 | 用户选定目录 |

---

## 目录结构与数据卷

```text
QuantAgent/
├─ crates/
│  ├─ core/          # Rust 量化内核
│  │  └─ src/{data,factor,backtest,agent,risk,paper,audit,store,ipc}/
│  ├─ ui/            # Tauri 前端（React + TypeScript）
│  └─ cli/           # 命令行工具（批量回测、数据同步）
├─ docs/             # 文档集
├─ prompts/          # Cursor 提示词集
├─ .cursor/rules/    # Cursor 规则文件
├─ scripts/          # 校验与打包脚本
└─ README.md
```

**运行时数据卷**（`<用户数据目录>/QuantAgent/`）：

| 路径 | 内容 | 备份等级 |
|---|---|---|
| `cache/` | 行情与因子缓存 | L2（可重建） |
| `quantagent.db` | SQLite 主库（订单、成交、持仓、决策） | L0（关键） |
| `snapshots/` | 决策数据快照 | L0（关键） |
| `audit/` | 审计归档 | L0（关键） |
| `logs/` | 滚动日志（90 天） | L3（可重建） |
| `config/` | 策略配置与提示词版本 | L1（重要） |

> LLM API Key 存在 Windows 凭据管理器，不落盘。

---

## 常用命令

```bash
# 数据同步（支持区间，默认近 3 年；区间拉取可支撑 MA200 / 52 周新高类策略）
quantagent sync sh600519 sz000651
quantagent sync sh600519 --start 2024-01-01 --end 2026-12-02

# 单策略回测（第 5 个参数是单笔金额上限；高价股一手金额大，需相应提高）
quantagent backtest sh600519 2025-06-01 2026-12-02 500000

# 六策略同区间对比（导出 comparison_<代码>_<日期>.csv）
quantagent backtest sh600000 2026-07-01 2026-12-02 50000 --strategy all

# 三 Agent 研判（密钥来自 DPAPI 密钥环或环境变量）
QUANTAGENT_LLM_KEY=sk-xxx quantagent agent sh600519

# 无密钥环境自测：本地 mock 服务 + 指向它
python scripts/mock_llm_server.py --port 8765
QUANTAGENT_LLM_KEY=test QUANTAGENT_LLM_BASE_URL=http://127.0.0.1:8765/v1 quantagent agent sh600519
```

> 策略 ID：`ma-cross` / `turtle` / `granville` / `darvas` / `elder-dual` / `canslim-tech` / `all`。
> 静默原因会在对比表后分类打印（数据不足 / 条件未触发 / 风控拦截），不靠猜。

> **首次拉取区间数据较慢**：上游接口单次调用有 20~55 秒固定开销（实测与数据量关系不大）。回测/同步会按 180 天分段逐段入库，已被缓存覆盖的段自动跳过——**第一次约 1~3 分钟，重跑只需补缺口，通常秒级**。若上游临时失败，已入库的段保留，直接重跑即可续传。

## 构建与打包

C++ 数值内核在 Windows 上走 MSVC 全链路，构建前必须先初始化 MSVC 环境（在普通终端里执行 `vcvars64.bat && cargo ...` 这种组合命令）：

```bat
cd /d <项目根目录>
call "<VS 安装目录>\VC\Auxiliary\Build\vcvars64.bat"
cargo test
cargo build -p quantagent-cli
npx tauri build
```

产物：

- CLI：`target/debug/quantagent.exe`（`--release` 则为 `target/release/`）
- 桌面安装包：`src-tauri/target/release/bundle/msi/*.msi`、`src-tauri/target/release/bundle/nsis/*-setup.exe`
- 首次打包会自动下载 WiX / NSIS 工具链，需可访问外网

安装包体积与启动耗时（v0.1.0 实测）：

| 指标 | 数值 |
|---|---|
| NSIS 安装包 | 2.87 MiB |
| MSI 安装包 | 4.02 MiB |
| 免安装主程序 | 10.70 MiB |
| 原生主窗口出现 | 48 ~ 157 ms |
| 前端加载收敛 | 约 9.2 s（含 WebView2 首次初始化与后端数据加载） |

复现启动耗时测量：`powershell -ExecutionPolicy Bypass -File scripts\measure_startup.ps1`

图标由 `python scripts/make_icon.py` 生成 1024×1024 源图，再经 `npx tauri icon build/icon-src.png -o src-tauri/icons` 生成全套尺寸。

---

## 配置表

| 配置项 | 默认值 | 说明 |
|---|---|---|
| `data.concurrency` | 4 | 数据采集并发度（上限 8） |
| `data.timeout_ms` | 30000 | 上游调用超时 |
| `agent.endpoint` | 待填 | OpenAI 兼容接口地址 |
| `agent.model` | 待填 | 模型名 |
| `agent.temperature` | 0.2 | 低温保证稳定 |
| `agent.timeout_ms` | 40000 | 单 Agent 超时 |
| `agent.max_tokens` | 2000 | 单次响应上限 |
| `risk.single_position_max` | 0.20 | 单票仓位上限（硬顶 0.50） |
| `risk.total_position_max` | 0.80 | 单日总仓位上限 |
| `risk.max_trades_per_day` | 20 | 单日最大交易笔数 |
| `risk.max_amount_per_order` | 50000 | 单笔最大金额（元） |
| `backtest.initial_cash` | 1000000 | 初始资金 |
| `audit.retention_days` | 1095 | 审计保留天数 |

> 参数唯一真源在 `PRD.md` §19.12。

---

## 故障排查

| 症状 | 判定顺序 | 原因 | 动作 |
|---|---|---|---|
| **启动慢或白屏** | ① 看 `logs/` 是否有 `EV_DATA_FETCH_*` ② 看进程是否卡在缓存索引 ③ 看内存占用 | 缓存索引过大 / WebView2 缺失 | 清 `cache/` 重建索引；确认已装 WebView2 Runtime |
| **拉取数据失败** | ① 看错误码 ② `UPSTREAM_TIMEOUT` → 降并发 ③ `UPSTREAM_SCHEMA` → 保留样本对比上游字段 ④ `UPSTREAM_RATE_LIMIT` → 等 30 秒 | 上游超时 / 接口变更 / 限流 | 降 `data.concurrency`；schema 报错时抓取样本报 `EV_DATA_FETCH_FAIL` |
| **回测结果与上次不同** | ① 重跑同参数 ② 看 `EV_BACKTEST_NONDET` 是否触发 ③ 检查是否有非确定性来源 | 随机种子未固定 / 时间未冻结 | 检查 `CONTRACT.md` §13 CT-10；随机须用固定种子 |
| **Agent 不产出意图** | ① 看 `agent.list_sessions` 的 warnings ② 看 traces 的 `truncated` ③ 看 `INTENT_INVALID_REASONING` 计数 | 理由无指标引用 / 响应截断 / 多空分歧过大 | 检查提示词是否要求引用因子；必要时降 `agent.max_tokens` 冲突或改用单 Agent 快评 |
| **风控误拦** | ① 看 `risk.list_events` 的 rule ② 看裁剪前后值 ③ 确认阈值版本 | 阈值偏紧 / 阈值被改过 | 确认当前阈值版本后调整；历史决策保留旧阈值快照 |
| **模拟盘账本对不上** | ① 看 `EV_FILL` 事件 ② 查持仓 V-1 ③ 查资金 V-2 | 事务未原子 / 中途崩溃 | 用 `paper.reset_account` 重置并重跑（需二次确认） |
| **审计链缺要素** | ① 看 `audit.get_health` ② 定位缺失字段类型 ③ 看 `EV_AUDIT_WRITE_FAIL` | 快照过期 / 推理未归档 / 审计写入失败 | 审计写入失败会中止决策（F-3），不应出现"决策已发生但没留痕" |
| **exe 体积超 25MB** | ① `cargo build --release` 后看产物 ② 查前端依赖 ③ 查图片资源 | 依赖未裁剪 / 资源未压缩 | 关未用前端依赖，图片转 SVG |
| **中文显示成乱码** | ① 看文件编码 ② 检查导出 CSV | 编码不匹配 | CSV 用 UTF-8 with BOM |

**排查铁律**：先分类再动手。上表每行的判定顺序本身就是止血顺序，不要跳步调参。

---

## 文档地图

| 文档 | 内容 | 什么时候看 |
|---|---|---|
| `docs/PRD.md` | 产品需求 + 技术方案（第一至十六章为产品篇，第十七至二十六章为技术篇） | 了解要做什么、怎么实现 |
| `docs/技术方案.md` | 技术方案的冻结镜像 | 历史评审记录追溯（内容以 PRD 为准） |
| `docs/实施计划.md` | 里程碑、任务表、依赖校验表、Gate | 排期与执行 |
| `docs/API.md` | IPC 命令契约、错误码字典、权限点、事件流 | 前后端对接 |
| `docs/CONTRACT.md` | 依赖铁律、状态机、fail-closed、不变量、测试契约 | **写代码前必读** |
| `docs/research/竞品分析与合规调研底稿.md` | 竞品与合规的原始调研材料（含来源 URL） | 核对 `PRD.md` §1.3 与 §16.5 的依据 |
| `docs/research/性能实测报告_20261125.md` | **内核性能完整实测报告**（计算层 / FFI / 端到端三口径） | 核对「提速多少」的真实数字 |
| `docs/design/视觉设计规范.md` | **金融终端视觉规范**（配色 / 字体 / 图表 / 组件 / 可访问性） | 实现前端时对照 |
| `docs/research/WindowsSDK缺失诊断报告.md` | **Windows SDK 诊断报告**（结论：在 E 盘，未缺失） | 排查工具链问题时对照 |
| `docs/research/实施交付报告_20261201.md` | **实施交付报告**（M0~M2 + M4 风控，91 测试全绿） | 了解已交付内容与已知缺陷 |
| `docs/research/实施交付报告_M3-M6_20261201.md` | **实施交付报告 M3~M6**（密钥主备防灾 + 六视图 + 审计，167 测试全绿） | 了解本轮交付内容与已知限制 |
| `docs/research/测试报告.md` | **测试报告 —— 当前基线**（167 测试全绿 / 六策略端到端实跑 / 上游耗时实测 / 已知限制） | 核对当前测试口径与最新验证结果 |
| `prompts/` | Cursor 提示词集（分阶段，可独立复制） | 用 Cursor 实现时 |
| `.cursor/rules/` | Cursor 常驻规则（公共约束） | 规则会随代码自动生效 |
| `bench/` | 内核性能基准（Rust / C++ / 汇编三语言对照 + 完整套件，可复现） | 核对 `PRD.md` §18.2 与 §19.5A 的性能数字 |
| `bench/suite/` | **完整基准套件**（suite / e2e / ffi_precise） | 复现 `docs/research/性能实测报告_20261125.md` |
| `.cursor/rules/25-financial-visual.mdc` | 金融视觉强制规则 | 改前端时自动生效 |
| `bench/mixed/` | **三语言协同原型**（C ABI 边界 + C++ 数值 + C 热路径 + Rust 编排） | 核对 `PRD.md` §18.2 的分层设计与 FFI 开销 |
| `scripts/check_docs_consistency.py` | 文档一致性校验器（五层：引用 / 语义 / 数字 / 编号唯一 / 追溯） | 改完文档后跑一次 |
| `scripts/audit_docs.py` | **文档集全量核查**（数量口径 / 提示词引用 / AC 覆盖 / 规则一致 / 禁用词 / 结构完整） | 交付前跑一次 |
| `scripts/check_i18n_readme.py` | **多语言 README 一致性校验器**（十个语种的链接 / 结构 / 数字 / 符号比对） | 改动任一 `README.*.md` 后跑一次 |

> **当前基线：167 个测试全绿。** 上方两份实施交付报告是早期里程碑的历史快照（M0~M2+M4 为 91 个测试，M3~M6 为 167 个）—— 当前权威测试报告以 `docs/research/测试报告.md` 为准。

---

## 当前状态

**v1.0 已实现并可运行**：文档集、代码、测试、桌面壳全链路完成。

| 领域 | 状态 |
|---|---|
| 需求定义 | ✅ 完成（含竞品分析与合规调研） |
| 技术方案 | ✅ 完成 |
| 实施计划 | ✅ 完成（133 人日 / 8 里程碑 / 61 任务 + 3 个增量包） |
| API 与工程契约 | ✅ 完成 |
| Cursor 提示词集 | ✅ 完成（20 条阶段提示词 + 5 个常驻规则） |
| 文档一致性校验 | ✅ 五层全通过（L1 引用 / L2 语义 / L3 数字 / L4 编号唯一 / L5 追溯） |
| 文档集全量核查 | ✅ 通过（`scripts/audit_docs.py`，六类核查） |
| Rust 工具链 | ✅ 已装 rustc 1.100.0（本机实测可用） |
| 性能基准 | ✅ 已实测（`bench/`，Rust/C++/汇编三语言对照，2026-11-25） |
| 三语言协同原型 | ✅ 已跑通（`bench/mixed/`，全链路验证 + FFI 开销 52 ns） |
| 代码实现 | ✅ M0 ~ M6 全部落地 + M7 四流派增量包 |
| 测试 | ✅ 167 个测试全绿（单元 139 / 确定性 8 / FFI 3 / 真实数据 3 / M7 风控 6 / M7 策略 8） |
| 桌面端 | ✅ Tauri 2 + React 构建通过，exe 约 15 MB 实测可启动 |
| 策略库 | ✅ 六策略（均线交叉 / 海龟 / 葛兰碧 / 达瓦斯 / 埃尔德双滤网近似 / CANSLIM 技术子集） |
| 风控 | ✅ 八类闸门（含埃尔德 2% 单笔风险与 6% 月度熔断），fail-closed |
| 数据拉取 | ✅ 支持日期区间（`--start/--end`），长周期策略可用 |

### 已知限制

1. **实盘未实现**：P0 止于模拟盘，`Broker` trait 仅定义接口（`PRD.md` §7.7）。
2. **无分钟频调度**：决策触发为手动与每日收盘后，盘中定时调度属 P1。
3. **单数据源**：`westock` 单独使用时若出现覆盖不足，需启用 M3.5 增量包（第二数据源适配器）。
4. **模拟盘为本地账本**：与 `westock` 内置模拟交易接口并存时，以本地账本为权威源。
5. **LLM 成本未量化**：三 Agent 并行的单轮成本需在 M3 实测后补充到决策表。
6. **数据源授权链路待核查**：P1 前须确认 `westock` 数据是否为持牌交易所行情信息许可单位授权数据（`PRD.md` §16.5 CP-5）。
7. **合规材料待准备**：券商尽职调查所需的软件自述与合规报告导出能力在 P0 建设（P1 准入门槛，见 FR-8.5）。
8. **数据延迟下限 4–5 秒**：上游行情接口实测延迟中位约 5 秒且无推送通道，因此实时场景的端到端延迟下限由轮询间隔决定（默认 30 秒）。要做到亚秒级须换 Level-2 行情服务，不在个人单机架构范围。
9. **无 Tick 级数据**：上游最细粒度为 1 分钟分时，无法做逐笔级别的信号判定。

---

## 免责声明

本软件为个人量化研究与模拟交易工具，**不构成投资建议，不承诺任何收益**。所有回测结果均为基于历史数据的模拟，不代表未来表现。实盘交易涉及风险，且程序化交易须遵守相关监管要求。使用者须自行判断并承担全部后果。投资有风险，决策需谨慎。
