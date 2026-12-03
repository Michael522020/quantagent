# QuantAgent — 量化交易終端

[![CI](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml/badge.svg)](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Michael522020/quantagent.svg)](https://github.com/Michael522020/quantagent/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/tauri-2-blue.svg)](https://tauri.app/)
[![Windows](https://img.shields.io/badge/platform-Windows%2010%2F11-lightgrey.svg)](https://github.com/Michael522020/quantagent/releases/latest)

> **適用於滬深 A 股量化交易的 Windows 桌面版 Agent 工具**：本機資料蒐集 → 因子研究 → 事件驅動回測 → 多 Agent 決策 → 確定性風控 → 模擬盤 → 決策鏈稽核回放，全部打包成單一執行檔。

<div align="center">

[English](README.md) · [简体中文](README.zh-CN.md) · **[繁體中文](README.zh-TW.md)** · [日本語](README.ja.md) · [한국어](README.ko.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Português](README.pt.md) · [العربية](README.ar.md)

</div>


| 項目 | 內容 |
|---|---|
| 文件版本 | v1.0 |
| 平台 | Windows 10 / 11 x64 |
| 技術堆疊 | Rust 核心 + Tauri 2 桌面殼層 + React/TypeScript 前端 + SQLite |
| 資料來源 | `westock` CLI（騰訊行情介面），隨套件散佈 |
| 第一期範圍 | 研究 + 回測 + 模擬盤（實盤介面保留，未實作） |
| 授權條款 | MIT |

---

## 下載與安裝

前往 **[Releases 頁面](https://github.com/Michael522020/quantagent/releases)** 下載 v0.1.0：

| 安裝程式 | 大小 | 說明 |
|---|---|---|
| `QuantAgent-0.1.0-x64-setup.exe` | 2.87 MiB | 建議使用。NSIS 精靈，中文/English 可選，無須管理員權限 |
| `QuantAgent-0.1.0-x64_zh-CN.msi` | 4.02 MiB | 標準 Windows Installer 精靈（簡體中文） |

兩種安裝程式功能完全相同，任選其一。Windows 11 已內建 WebView2 執行階段，無須額外安裝執行階段。

> 安裝程式未做程式碼簽章，首次啟動時 SmartScreen 可能會警告「未知發行者」——請選擇 **更多資訊 → 仍要執行**。

---

## 能力矩陣

| 能力 | 說明 | 第一期 | 位置 |
|---|---|---|---|
| 全市場資料蒐集 | A 股 5,581 檔標的清單、日線/分鐘線、三大財務報表、資金流向、產業別、交易日曆 | ✅ | 資料檢視 |
| 因子研究 | 9 類技術指標 + 4 類基本面 + **情緒因子（分析師評等 / 公告事件 / 新聞熱度）** + z-score 標準化 + 市值中性化 | ✅ | 因子檢視 |
| 事件驅動回測 | 內建六類 A 股規則：T+1 交割、漲跌幅限制、價格籠子、委託單位、停牌、調整；手續費/印花稅/過戶費 | ✅ | 回測檢視 |
| 多 Agent 決策 | 多頭/空頭/風控三觀點平行辯論 + 彙整，產出結構化交易意圖 | ✅ | 決策監控檢視 |
| 確定性風控 | 八道風控閘門，機械式強制執行，**無法繞過、無法關閉** | ✅ | 風控檢視 |
| 模擬盤 | 限價撮合、T+1 持倉分區、帳本守恆、淨值曲線 | ✅ | 決策監控檢視 |
| 決策鏈稽核 | 四要素可追溯 + 逐筆回放 + 稽核封包匯出 | ✅ | 合規檢視 |
| **即時訊號** | **L1 毫秒級買賣點（500 檔全市場 ≤ 50 ms）+ L2 秒級 AI 研判（非同步）+ 資料新鮮度顯示** | ✅ | 即時監控檢視 |
| **三語言核心** | Rust 編排 / C ABI 接縫 / C++ 數值運算，FFI 往返 52 ns，實測數值偏差為 0 | ✅ | 核心 |
| **終端級視覺** | 深色專業終端風格、**A 股紅漲綠跌**、等寬數字、圖表配色覆寫、訊號卡片雙重編碼 | ✅ | 全域 |
| 實盤下單 | miniQMT / PTrade 轉接器 | ❌ 第二期 | 僅保留 trait |

**關鍵指標**：冷啟動 ≤ 3 s；封裝體積 ≤ 25 MB；記憶體峰值 ≤ 2 GB；磁碟用量 ≤ 10 GB；買入最小單位 100 股；單一標的持倉上限 0.20（硬上限 0.50）。

### 核心加速實測結果（2026-11-25，完整報告見 `docs/research/性能实测报告_20261125.md`）

| 量測項目 | 實測值 |
|---|---|
| 運算層加速（C++ 對 Rust） | **4.9% ~ 11.3%** |
| FFI 跨語言淨額外成本 | **2.18 ns/call**（500 檔合計 1.09 μs） |
| **使用者可感知改善，即時路徑** | **0.017 ms（0.0002%）** |
| **使用者可感知改善，回測路徑** | **0.025 ms（2.32%）** |
| 損益平衡點 | 需要約 **14,500×** 的運算量，核心才與上游延遲相當 |

> 數值一致性：Rust 與 C++ 兩層實作的最大偏差為 **0.000e+00**（兩層可互相交叉驗證）。
> **結論：三層架構不該為了「速度」而建，而該為了將 `unsafe` 面積降到最低並維持 ABI 可攜性而建。**

### 即時路徑延遲（實測，2026-11-25）

| 階段 | Rust | C++ | 手寫組合語言 | 說明 |
|---|---|---|---|---|
| 全市場因子運算（500 檔 × 13 因子） | **1,810 μs** | 1,844 μs | — | Rust 與 C++ 相當 |
| 全市場訊號決策（500 檔） | **12 μs** | 6 μs | — | 絕對差異可忽略 |
| 風控閘門（單次呼叫） | **0.002 μs** | 0.002 μs | — | 持平 |
| z-score 縮放（200k 次迭代，同一任務） | — | **0.54 μs** | 1.13 μs | 組合語言為 **0.48×（慢 2 倍）**——已否決 |
| 二進位檔大小 | **176 KB** | 281 KB | — | Rust 小 37% |
| L1 訊號層端到端（資料已就緒） | **≤ 50 ms** | 目標值 |
| **行情擷取（單檔 / 批次 20 檔）** | **≈ 5,086 / 4,301 ms** | **瓶頸在上游，無法壓縮** |
| L2 AI 研判 | 3–10 s | LLM 推論的實體延遲 |

> 結論一：**核心比資料擷取快約三個數量級**。因此即時能力的定位是「快取新鮮度內的毫秒級訊號 + 秒級 AI 研判」，而不是「亞秒級端到端」。
> 結論二：**Rust 與 C++ 的效能相當（差異在 2% 內）**，手寫組合語言僅達 `-O3` C++ 的 **0.48×（慢 2 倍）**——更換語言對端到端延遲的影響僅在百萬分之一量級。
> 完整分析見 `PRD.md` §19.5A；基準測試程式碼見 `bench/bench.rs`。

---

## 架構

```mermaid
graph TB
    subgraph UI["Tauri 桌面殼層（React + TypeScript）"]
        U1[資料檢視]
        U2[因子檢視]
        U3[回測檢視]
        U4[決策監控檢視]
        U5[風控檢視]
        U6[合規檢視]
    end

    subgraph CORE["Rust 量化核心"]
        S1[data<br/>westock 客戶端 + 快取 + 快照]
        S2[factor<br/>因子運算 + 橫截面]
        S3[backtest<br/>事件驅動引擎]
        S4[agent<br/>3 個 Agent 平行 + 辯論彙整]
        S5[risk<br/>8 道風控閘門]
        S6[paper<br/>模擬盤撮合 + 帳本]
        S7[audit<br/>決策鏈可追溯 + 回放]
        S8[store<br/>SQLite 儲存層]
    end

    subgraph EXT["外部"]
        E1[westock.exe<br/>行情資料]
        E2[LLM 服務<br/>OpenAI 相容]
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

**依賴鐵律**（詳細內容見 `CONTRACT.md` §1.2）：

- 只有 `risk` 能判定意圖是否可執行
- 只有 `audit` 能寫入稽核日誌
- 只有 `data` 能啟動 `westock`
- 只有 `agent` 能呼叫 LLM
- 回測與模擬盤共用同一個 `execute_fill`

---

## 核心流程

### 資料到回測報告

```mermaid
flowchart TD
    A[送出回測請求] --> B[參數驗證]
    B -->|無效| B1[回傳錯誤<br/>未進入引擎]
    B -->|有效| C[檢查快取涵蓋範圍]
    C -->|找到缺口| D[增量擷取]
    D -->|失敗| D1[保留斷點<br/>以既有資料繼續]
    D -->|成功| E[計算因子]
    D1 --> E
    E --> F[橫截面標準化與中性化]
    F --> G[事件驅動迴圈]
    G --> H{賣出訊號?}
    H -->|是| I{T+1 可賣數量足夠?}
    I -->|否| I1[順延至下一交易日]
    I -->|是| J{漲停鎖死?}
    J -->|是| J1[不成交<br/>計入未成交統計]
    J -->|否| K[撮合成交並計費]
    H -->|否| L{買入訊號?}
    L -->|是| M{價格在區間內?}
    M -->|否| M1[不成交]
    M -->|是| N[整手 + 資金檢查]
    L -->|否 --> O[推進時間軸]
    N -->|資金不足| N1[略過]
    N -->|通過| K
    I1 --> O
    J1 --> O
    M1 --> O
    N1 --> O
    K --> O
    O --> P{結束?}
    P -->|否| G
    P -->|是| Q[績效指標]
    Q --> R[報告 + 逐筆明細]
```

### Agent 決策到模擬成交

```mermaid
flowchart TD
    A[觸發決策] --> B[建構上下文]
    B --> C[凍結資料快照<br/>產生 snapshot_id]
    C --> D[3 個 Agent 平行]
    D --> E1[多頭]
    D --> E2[空頭]
    D --> E3[風控觀點]
    E1 --> F[辯論彙整]
    E2 --> F
    E3 --> F
    F --> G{信心落差 > 0.3?}
    G -->|是| G1[觀望意圖]
    G -->|否| H[交易意圖]
    G1 --> I[意圖驗證]
    H --> I
    I -->|理由未引用指標| I1[拒絕]
    I -->|因子未註冊| I2[拒絕]
    I -->|通過| J[風控閘門]
    I1 --> N[寫入決策紀錄<br/>四要素可追溯]
    I2 --> N
    J --> K{判定}
    K -->|拒絕| K1[記錄風控事件<br/>回寫駁回理由]
    K -->|裁剪| K2[記錄裁剪前後數值]
    K -->|放行| L[產生訂單]
    K1 --> N
    K2 --> L
    L --> M[模擬盤撮合]
    M --> O[更新帳本與淨值]
    O --> N
    N --> P[介面即時顯示]
```

---

## 時序圖

### 單次 Agent 決策的完整互動

```mermaid
sequenceDiagram
    participant UI as 前端
    participant AG as Agent 編排
    participant DS as 資料服務
    participant ST as 稽核層
    participant RG as 風控閘門
    participant PP as 模擬盤
    participant LLM as LLM 服務

    UI->>AG: agent.trigger_decision(strategy_id)
    AG->>DS: 擷取行情 + 因子 + 持倉 + 資金
    DS-->>AG: 決策上下文
    AG->>ST: create_snapshot(context) → snapshot_id
    ST-->>AG: snapshot_id
    AG->>AG: 凍結上下文，綁定 prompt_version

    par 多頭 Agent
        AG->>LLM: 請求（多頭提示詞 + 已遮蔽上下文）
        LLM-->>AG: 推理 + 信心
    and 空頭 Agent
        AG->>LLM: 請求（空頭提示詞 + 已遮蔽上下文）
        LLM-->>AG: 推理 + 信心
    and 風控 Agent
        AG->>LLM: 請求（風控提示詞 + 已遮蔽上下文）
        LLM-->>AG: 推理 + 信心
    end

    AG->>AG: 彙整辯論（信心落差 > 0.3 → 觀望）
    AG->>AG: 意圖驗證（因子白名單 + 指標引用）
    AG->>RG: evaluate(intent, account, thresholds)
    RG-->>AG: Pass / Trim / Reject
    AG->>ST: 寫入 session + traces + intent + 風控鏈
    ST-->>AG: 已可追溯
    alt 風控放行或裁剪
        AG->>PP: 執行訂單
        PP-->>AG: 成交結果
        PP->>ST: 寫入訂單與成交
    end
    AG-->>UI: DecisionResult
    UI-->>AG: 訂閱 EVENT_* 事件串流
```

### 回測與模擬盤共用同一套成交實作

```mermaid
sequenceDiagram
    participant BT as 回測引擎
    participant PA as 模擬盤
    participant FX as execute_fill (共用)
    participant AC as Account

    BT->>FX: execute_fill(order, bar, account)
    PA->>FX: execute_fill(order, bar, account)
    Note over FX: 單一實作<br/>T+1 + 漲跌幅限制 + 整手 + 費用
    FX->>AC: apply_fill（原子交易）
    AC-->>FX: 持倉與資金已更新
    FX-->>BT: FillOutcome
    FX--->PA: FillOutcome
```

---

## 輸入 / 輸出流程

```mermaid
flowchart LR
    subgraph IN["輸入"]
        I1[使用者操作<br/>標的池 / 參數 / 門檻]
        I2[westock.exe<br/>JSON 輸出]
        I3[LLM 回應<br/>JSON]
    end

    subgraph PROC["處理"]
        P1[驗證層]
        P2[資料服務層]
        P3[因子引擎]
        P4[事件引擎]
        P5[Agent 編排]
        P6[風控閘門]
        P7[撮合與帳本]
    end

    subgraph OUT["產出物"]
        O1[行情快取<br/>Parquet]
        O2[因子數值<br/>SQLite]
        O3[回測報告<br/>CSV / HTML]
        O4[交易意圖<br/>決策紀錄]
        O5[訂單與成交]
        O6[淨值曲線]
        O7[稽核封包<br/>ZIP]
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

| 輸入 | 驗證層 | 產出物 | 落地位置 |
|---|---|---|---|
| 股票代號 | 正規表示式 `^(sh\|sz\|bj)\d{6}$` | 標的中繼資料 | `symbols` 表 |
| 名稱 | 長度 ≤ 32，限定字元集；多個候選時不自動挑選 | 候選清單 | 介面 |
| 標的池 | 指數/產業別代號必須先成功解析 | 成分股清單 | `symbols` 表 |
| 回測參數 | 日期區間、初始資金、因子 ID 白名單 | 回測工作 | `backtest_runs` |
| 風控門檻 | 數值範圍 + 硬上限檢查 + 拒絕「停用」欄位 | 門檻版本 | `risk_thresholds`（在 `audit_log` 中留痕） |
| 上游 JSON | serde schema 驗證 | 行情資料 | `bars_daily` / 快取檔案 |
| LLM 回應 | JSON 解析 + 因子白名單 + 強制引用指標 | 交易意圖 | `agent_traces` / `trade_intents` |
| 匯出路徑 | 正規化 + 允許清單目錄檢查 | 匯出檔案 | 使用者選定目錄 |

---

## 目錄結構與資料量

```text
QuantAgent/
├─ crates/
│  ├─ core/          # Rust quantitative kernel
│  │  └─ src/{data,factor,backtest,agent,risk,paper,audit,store,ipc}/
│  ├─ ui/            # Tauri frontend (React + TypeScript)
│  └─ cli/           # Command-line tool (batch backtests, data sync)
├─ docs/             # Documentation set
├─ prompts/          # Cursor prompt set
├─ .cursor/rules/    # Cursor rule files
├─ scripts/          # Validation and packaging scripts
└─ README.md
```

**執行時資料量**（`<使用者資料目錄>/QuantAgent/`）：

| 路徑 | 內容 | 備份層級 |
|---|---|---|
| `cache/` | 行情與因子快取 | L2（可重建） |
| `quantagent.db` | SQLite 主資料庫（訂單、成交、持倉、決策） | L0（關鍵） |
| `snapshots/` | 決策資料快照 | L0（關鍵） |
| `audit/` | 稽核封存 | L0（關鍵） |
| `logs/` | 輪替日誌（90 天） | L3（可重建） |
| `config/` | 策略設定與提示詞版本 | L1（重要） |

> LLM API 金鑰儲存在 Windows 認證管理員中，絕不會寫入磁碟。

---

## 常用指令

```bash
# Data sync (supports date ranges, defaults to the last 3 years; ranged fetches support
# MA200 / 52-week-high style strategies)
quantagent sync sh600519 sz000651
quantagent sync sh600519 --start 2024-01-01 --end 2026-12-02

# Single-strategy backtest (the 5th argument is the per-order amount cap; high-priced
# stocks need a larger value because one lot costs more)
quantagent backtest sh600519 2025-06-01 2026-12-02 500000

# Six-strategy comparison over the same range (exports comparison_<symbol>_<date>.csv)
quantagent backtest sh600000 2026-07-01 2026-12-02 50000 --strategy all

# Three-Agent analysis (key comes from the DPAPI keyring or an environment variable)
QUANTAGENT_LLM_KEY=sk-xxx quantagent agent sh600519

# Self-test without a key: local mock service + point at it
python scripts/mock_llm_server.py --port 8765
QUANTAGENT_LLM_KEY=test QUANTAGENT_LLM_BASE_URL=http://127.0.0.1:8765/v1 quantagent agent sh600519
```

> 策略 ID：`ma-cross` / `turtle` / `granville` / `darvas` / `elder-dual` / `canslim-tech` / `all`。
> 靜默原因會在對照表之後依類別列出（資料不足 / 條件未觸發 / 風控攔截）——絕不憑猜測。

> **第一次抓取區間資料較慢**：上游介面每次呼叫有固定的 20–55 s 額外成本（實測結果，與資料量大約無關）。回測/同步會以 180 天為單位分段抓取，每段落地即儲存，並跳過已被快取涵蓋的區段——**首次執行約需 1–3 分鐘，重跑只需補齊缺口，通常幾秒內完成**。若上游暫時失敗，已儲存的區段會保留，因此直接重跑即可從中斷處續傳。

## 建置與封裝

C++ 數值核心在 Windows 上走完整的 MSVC 工具鏈，因此必須先初始化 MSVC 環境（在一般終端機中執行 `vcvars64.bat && cargo ...` 這種組合指令）：

```bat
cd /d <project root>
call "<VS install dir>\VC\Auxiliary\Build\vcvars64.bat"
cargo test
cargo build -p quantagent-cli
npx tauri build
```

產出物：

- CLI：`target/debug/quantagent.exe`（使用 `--release` 時則為 `target/release/`）
- 桌面安裝程式：`src-tauri/target/release/bundle/msi/*.msi` 與 `src-tauri/target/release/bundle/nsis/*-setup.exe`
- 第一次封裝執行會下載 WiX / NSIS 工具鏈，需要網際網路連線

安裝程式體積與啟動時間（v0.1.0 實測）：

| 量測項目 | 數值 |
|---|---|
| NSIS 安裝程式 | 2.87 MiB |
| MSI 安裝程式 | 4.02 MiB |
| 可攜式執行檔 | 10.70 MiB |
| 原生主視窗出現 | 48 ~ 157 ms |
| 前端載入收斂 | ≈ 9.2 s（包含首次 WebView2 初始化與後端資料載入） |

重現啟動時間量測：`powershell -ExecutionPolicy Bypass -File scripts\measure_startup.ps1`

圖示由 `python scripts/make_icon.py` 產生（1024×1024 主圖），再透過 `npx tauri icon build/icon-src.png -o src-tauri/icons` 展開為各種尺寸。

---

## 設定

| 設定項目 | 預設值 | 說明 |
|---|---|---|
| `data.concurrency` | 4 | 資料蒐集並行度（上限 8） |
| `data.timeout_ms` | 30000 | 上游呼叫逾時 |
| `agent.endpoint` | *待填* | OpenAI 相容端點 URL |
| `agent.model` | *待填* | 模型名稱 |
| `agent.temperature` | 0.2 | 低溫以確保穩定 |
| `agent.timeout_ms` | 40000 | 單一 Agent 逾時 |
| `agent.max_tokens` | 2000 | 每次回應的最大權杖數 |
| `risk.single_position_max` | 0.20 | 單一標的持倉上限（硬上限 0.50） |
| `risk.total_position_max` | 0.80 | 單日總持倉上限 |
| `risk.max_trades_per_day` | 20 | 單日最大交易筆數 |
| `risk.max_amount_per_order` | 50000 | 單筆最大金額（CNY） |
| `backtest.initial_cash` | 1000000 | 初始資金 |
| `audit.retention_days` | 1095 | 稽核保留天數 |

> 參數的唯一真源在 `PRD.md` §19.12。

---

## 疑難排解

| 症狀 | 判讀順序 | 原因 | 處置 |
|---|---|---|---|
| **啟動緩慢或白畫面** | ① 檢查 `logs/` 是否有 `EV_DATA_FETCH_*` ② 檢查處理程序是否卡在快取索引 ③ 檢查記憶體用量 | 快取索引過大 / 缺少 WebView2 | 清除 `cache/` 並重建索引；確認已安裝 WebView2 Runtime |
| **資料抓取失敗** | ① 讀取錯誤碼 ② `UPSTREAM_TIMEOUT` → 降低並行度 ③ `UPSTREAM_SCHEMA` → 保留樣本比對上游欄位 ④ `UPSTREAM_RATE_LIMIT` → 等待 30 s | 上游逾時 / 介面變更 / 速率限制 | 降低 `data.concurrency`；schema 錯誤時擷取樣本並回報 `EV_DATA_FETCH_FAIL` |
| **回測結果與上次不同** | ① 以相同參數重跑 ② 檢查 `EV_BACKTEST_NONDET` 是否觸發 ③ 尋找非確定性來源 | 隨機種子未固定 / 時間未凍結 | 檢查 `CONTRACT.md` §13 CT-10；隨機性必須使用固定種子 |
| **Agent 未產生意圖** | ① 讀取 `agent.list_sessions` 的警告 ② 檢查 traces 中的 `truncated` ③ 統計 `INTENT_INVALID_REASONING` | 推理未引用指標 / 回應遭截斷 / 多空分歧過大 | 確認提示詞要求引用因子；必要時調降 `agent.max_tokens` 造成的衝突或改用單一 Agent 快速評估 |
| **風控閘門誤擋** | ① 讀取 `risk.list_events` 的規則 ② 比對裁剪前後數值 ③ 確認門檻版本 | 門檻過緊 / 門檻曾被修改 | 調整前先確認目前的門檻版本；歷史決策保留其原始門檻快照 |
| **模擬盤帳本不平衡** | ① 讀取 `EV_FILL` 事件 ② 檢查 V-1 的持倉 ③ 檢查 V-2 的資金 | 交易未具原子性 / 中途崩潰 | 以 `paper.reset_account` 重設後重跑（需要第二次確認） |
| **稽核鏈缺少要素** | ① 讀取 `audit.get_health` ② 找出缺少的欄位類型 ③ 尋找 `EV_AUDIT_WRITE_FAIL` | 快照過期 / 推理未封存 / 稽核寫入失敗 | 稽核寫入失敗會中止決策（F-3）；「決策已發生卻完全沒有留痕」絕不允許發生 |
| **exe 超過 25 MB** | ① 執行 `cargo build --release` 並檢視產物 ② 檢查前端相依套件 ③ 檢查圖片資源 | 相依套件未精簡 / 資源未壓縮 | 移除未使用的前端相依套件，圖片轉換為 SVG |
| **中文顯示成亂碼** | ① 檢查檔案編碼 ② 檢查匯出的 CSV | 編碼不一致 | CSV 使用 UTF-8 with BOM |

**判讀鐵律**：先分類再動作。上表每一列的判讀順序*就是*止血順序——不可略過步驟直接開始調參。

---

## 文件對照表

| 文件 | 內容 | 何時閱讀 |
|---|---|---|
| `docs/PRD.md` | 產品需求 + 技術設計（第 1–16 章為產品篇，第 17–26 章為技術篇） | 了解要打造什麼以及如何打造 |
| `docs/技术方案.md` | 技術設計的凍結鏡像 | 歷史評審追溯（以 PRD 為準） |
| `docs/实施计划.md` | 里程碑、工作表、相依性檢查表、關卡 | 排程與執行 |
| `docs/API.md` | IPC 命令契約、錯誤碼字典、權限點、事件串流 | 前端/後端整合 |
| `docs/CONTRACT.md` | 相依鐵律、狀態機、fail-closed 規則、不變量、測試契約 | **寫程式前必讀** |
| `docs/research/竞品分析与合规调研底稿.md` | 競品與合規的原始研究材料（含來源 URL） | 核對 `PRD.md` §1.3 與 §16.5 的依據 |
| `docs/research/性能实测报告_20261125.md` | **核心效能完整實測報告**（運算層 / FFI / 端到端） | 核對「究竟快多少」的數字 |
| `docs/design/视觉设计规范.md` | **金融終端視覺規範**（配色 / 字體 / 圖表 / 元件 / 無障礙） | 實作前端時對照 |
| `docs/research/WindowsSDK缺失诊断报告.md` | **Windows SDK 診斷報告**（結論：已安裝，並未缺失） | 排查工具鏈問題時對照 |
| `docs/research/实施交付报告_20261201.md` | **交付報告**（M0~M2 + M4 風控，91 項測試全數通過） | 了解已交付範圍與已知缺陷 |
| `docs/research/实施交付报告_M3-M6_20261201.md` | **交付報告 M3~M6**（金鑰主備災難復原 + 六項檢視 + 稽核，167 項測試全數通過） | 了解本輪交付範圍與已知限制 |
| `docs/research/测试报告.md` | **測試報告 —— 目前基準**（167 項測試全數通過 / 六策略端到端實跑 / 上游耗時實測 / 已知限制） | 核對目前測試口徑與最新驗證結果 |
| `prompts/` | Cursor 提示詞集（分階段，可獨立複製） | 使用 Cursor 實作時 |
| `.cursor/rules/` | Cursor 常駐規則（共用限制） | 規則會隨程式碼自動生效 |
| `bench/` | 核心效能基準測試（Rust / C++ / 組合語言，可重現） | 核對 `PRD.md` §18.2 與 §19.5A 的數字 |
| `bench/suite/` | **完整基準套件**（suite / e2e / ffi_precise） | 重現 `docs/research/性能实测报告_20261125.md` |
| `.cursor/rules/25-financial-visual.mdc` | 強制性金融視覺規則 | 異動前端時自動生效 |
| `bench/mixed/` | **三語言原型**（C ABI 邊界 + C++ 數值 + C 熱路徑 + Rust 編排） | 核對 `PRD.md` §18.2 的分層設計與 FFI 額外成本 |
| `scripts/check_docs_consistency.py` | 文件一致性檢查器（五層：引用 / 語意 / 數字 / 編號唯一 / 追溯） | 編輯完文件後執行一次 |
| `scripts/audit_docs.py` | **文件集全面稽核**（數量口徑 / 提示詞引用 / AC 涵蓋範圍 / 規則一致性 / 禁用字 / 結構完整性） | 交付前執行一次 |
| `scripts/check_i18n_readme.py` | **多語言 README 一致性校驗器**（十個語種的連結 / 結構 / 數字 / 符號比對） | 改動任一 `README.*.md` 後跑一次 |

> **目前基準：167 項測試全數通過。** 上方兩份交付報告是早期里程碑的歷史快照（M0~M2+M4 為 91 項，M3~M6 為 167 項）—— 目前權威測試報告以 `docs/research/测试报告.md` 為準。

---

## 目前狀態

**v1.0 已實作且可執行**：文件集、程式碼、測試與桌面殼層均已端到端完成。

| 領域 | 狀態 |
|---|---|
| 需求 | ✅ 完成（包含競品分析與合規研究） |
| 技術設計 | ✅ 完成 |
| 實作計畫 | ✅ 完成（133 人天 / 8 個里程碑 / 61 項任務 + 3 個增量套件） |
| API 與工程契約 | ✅ 完成 |
| Cursor 提示詞集 | ✅ 完成（20 條分階段提示詞 + 5 條常駐規則） |
| 文件一致性檢查 | ✅ 五層全數通過（L1 引用 / L2 語意 / L3 數字 / L4 編號唯一 / L5 追溯） |
| 文件集全面稽核 | ✅ 通過（`scripts/audit_docs.py`，六類稽核） |
| Rust 工具鏈 | ✅ 已安裝 rustc 1.100.0（本機實測可用） |
| 效能基準測試 | ✅ 已實測（`bench/`，Rust/C++/組合語言對照，2026-11-25） |
| 三語言原型 | ✅ 可運作（`bench/mixed/`，全鏈路驗證 + FFI 額外成本 52 ns） |
| 程式碼實作 | ✅ M0 ~ M6 全部落地 + M7 四流派增量套件 |
| 測試 | ✅ 167 項測試全數通過（單元 139 / 決定性 8 / FFI 3 / 真實資料 3 / M7 風控 6 / M7 策略 8） |
| 桌面版 | ✅ Tauri 2 + React 建置通過，exe ≈ 15 MB，實測可啟動 |
| 策略庫 | ✅ 六項策略（均線交叉 / 海龜 / 葛蘭碧 / 達瓦斯 / 埃爾德雙濾網近似 / CANSLIM 技術子集） |
| 風控 | ✅ 八道閘門（包含埃爾德 2% 單筆風險與 6% 月度熔斷），fail-closed |
| 資料抓取 | ✅ 支援日期區間（`--start/--end`），長週期策略可用 |

### 已知限制

1. **尚未實作實盤交易**：P0 止於模擬盤；`Broker` trait 僅定義介面（`PRD.md` §7.7）。
2. **無分鐘頻排程**：決策觸發為手動與每日收盤後，盤中定時排程屬於 P1。
3. **單一資料來源**：若 `westock` 單獨使用時覆蓋不足，需啟用 M3.5 增量套件（第二個資料來源轉接器）。
4. **模擬盤採用本機帳本**：與 `westock` 內建模擬交易介面並存時，以本機帳本為權威來源。
5. **LLM 成本尚未量化**：三個平行 Agent 的單輪成本需在 M3 實測後補充到決策表。
6. **資料來源授權鏈路待查核**：P1 之前須確認 `westock` 資料是否為持牌交易所行情資訊授權單位的授權資料（`PRD.md` §16.5 CP-5）。
7. **合規資料待準備**：證券商盡職調查所需的軟體自我說明與合規報告匯出功能會在 P0 建置（P1 進入門檻，見 FR-8.5）。
8. **資料延遲下限 4–5 s**：上游行情介面實測延遲中位數約 5 s 且無推播通道，因此即時情境的端到端延遲下限由輪詢間隔決定（預設 30 s）。要達到亞秒級必須改用 Level-2 行情服務，超出單機桌面架構的範圍。
9. **無 Tick 等級資料**：上游最細粒度為 1 分鐘分線，無法進行逐筆層級的訊號判定。

---

## 免責聲明

本軟體為個人量化研究與模擬交易工具，**不構成投資建議，也不承諾任何報酬**。所有回測結果均為基於歷史資料的模擬，不代表未來表現。實盤交易涉及風險，且程式化交易必須遵守適用的監管要求。使用者必須自行判斷並承擔所有後果。投資有風險，決策請慎重。
