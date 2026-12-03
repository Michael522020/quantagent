# QuantAgent — Quantitative Trading Terminal

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

[![CI](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml/badge.svg)](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Michael522020/quantagent.svg)](https://github.com/Michael522020/quantagent/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/tauri-2-blue.svg)](https://tauri.app/)
[![Windows](https://img.shields.io/badge/platform-Windows%2010%2F11-lightgrey.svg)](https://github.com/Michael522020/quantagent/releases/latest)

> **A Windows desktop Agent tool for quantitative trading on Shanghai/Shenzhen A-shares**: local data collection → factor research → event-driven backtesting → multi-Agent decisions → deterministic risk control → paper trading → full decision-chain audit replay, all packaged into a single executable.


<div align="center">

**[English](README.md)** · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Português](README.pt.md) · [العربية](README.ar.md)

</div>

| Item | Value |
|---|---|
| Document version | v1.0 |
| Platform | Windows 10 / 11 x64 |
| Tech stack | Rust core + Tauri 2 desktop shell + React/TypeScript frontend + SQLite |
| Data source | `westock` CLI (Tencent quote interface), shipped with the package |
| Phase-one scope | Research + backtesting + paper trading (live-trading interface reserved, not implemented) |
| License | MIT |

---

## Download & Install

Head to the **[Releases page](https://github.com/Michael522020/quantagent/releases)** and grab v0.1.0:

| Installer | Size | Notes |
|---|---|---|
| `QuantAgent-0.1.0-x64-setup.exe` | 2.87 MiB | Recommended. NSIS wizard, Chinese/English selectable, no admin rights required |
| `QuantAgent-0.1.0-x64_zh-CN.msi` | 4.02 MiB | Standard Windows Installer wizard (Simplified Chinese) |

Both installers provide identical functionality — pick either. Windows 11 ships with the WebView2 runtime, so no extra runtime install is needed.

> The installers are not code-signed. SmartScreen may warn about an "unknown publisher" on first launch — choose **More info → Run anyway**.

---

## Capability Matrix

| Capability | Description | Phase 1 | Where |
|---|---|---|---|
| Whole-market data collection | Universe of 5,581 A-share listings, daily/minute bars, three financial statements, capital flow, sectors, trading calendar | ✅ | Data view |
| Factor research | 9 technical indicator families + 4 fundamental families + **sentiment factors (analyst ratings / filings / news heat)** + z-score standardization + market-cap neutralization | ✅ | Factor view |
| Event-driven backtesting | Six built-in A-share rules: T+1 settlement, price limits, price cages, order lot size, suspension, adjustment; commission/stamp duty/transfer fee | ✅ | Backtest view |
| Multi-Agent decisions | Bull / bear / risk three-perspective parallel debate + aggregation, emitting structured trade intents | ✅ | Decision monitor view |
| Deterministic risk control | Eight risk gates, mechanically enforced, **not bypassable, not switchable off** | ✅ | Risk view |
| Paper trading | Limit-price matching, T+1 position partitioning, ledger conservation, equity curve | ✅ | Decision monitor view |
| Decision-chain audit | Four-element traceability + tick-by-tick replay + audit package export | ✅ | Compliance view |
| **Real-time signals** | **L1 millisecond buy/sell points (whole market of 500 symbols ≤ 50 ms) + L2 second-level AI analysis (async) + data-freshness display** | ✅ | Realtime monitor view |
| **Trilingual kernel** | Rust orchestration / C ABI seam / C++ numerics, 52 ns FFI round-trip, measured numerical deviation of 0 | ✅ | Kernel |
| **Terminal-grade visuals** | Dark professional terminal styling, **A-share red-up/green-down**, tabular numerals, chart palette overrides, dual-encoded signal cards | ✅ | Global |
| Live order placement | miniQMT / PTrade adapters | ❌ Phase 2 | Trait reserved only |

**Key targets**: cold start ≤ 3 s; packaged size ≤ 25 MB; peak memory ≤ 2 GB; disk usage ≤ 10 GB; minimum buy size 100 shares; single-symbol position cap 0.20 (hard ceiling 0.50).

### Measured kernel speedup (2026-11-25, full report in `docs/research/性能实测报告_20261125.md`)

| Metric | Measured |
|---|---|
| Compute-layer speedup (C++ vs Rust) | **4.9% ~ 11.3%** |
| FFI cross-language net overhead | **2.18 ns/call** (1.09 μs total for 500 symbols) |
| **User-perceivable gain, realtime path** | **0.017 ms (0.0002%)** |
| **User-perceivable gain, backtest path** | **0.025 ms (2.32%)** |
| Break-even point | Roughly **14,500×** more compute needed before the kernel rivals upstream latency |

> Numerical consistency: maximum deviation between the Rust and C++ implementations is **0.000e+00** (the two layers can cross-validate each other).
> **Conclusion: a three-layer architecture should not be built for "speed" — it should be built to minimize `unsafe` surface area and keep the ABI portable.**

### Real-time path latency (measured, 2026-11-25)

| Stage | Rust | C++ | Hand-written assembly | Notes |
|---|---|---|---|---|
| Whole-market factor computation (500 symbols × 13 factors) | **1,810 μs** | 1,844 μs | — | Rust and C++ equivalent |
| Whole-market signal decision (500 symbols) | **12 μs** | 6 μs | — | Absolute difference is negligible |
| Risk gate (single call) | **0.002 μs** | 0.002 μs | — | Parity |
| z-score scaling (200k iterations, same task) | — | **0.54 μs** | 1.13 μs | Assembly is **0.48× (2× slower)** — rejected |
| Binary size | **176 KB** | 281 KB | — | Rust is 37% smaller |
| L1 signal layer end-to-end (data already warm) | **≤ 50 ms** | Target value |
| **Quote fetch (single / batch of 20)** | **≈ 5,086 / 4,301 ms** | **Bottleneck is upstream, not compressible** |
| L2 AI analysis | 3–10 s | LLM inference physical latency |

> Conclusion 1: **the kernel is roughly three orders of magnitude faster than data acquisition.** The realtime capability is therefore positioned as "millisecond signals within cache freshness + second-level AI analysis", not "sub-second end-to-end".
> Conclusion 2: **Rust and C++ are performance-equivalent (within 2%)**, and hand-written assembly manages only **0.48× of `-O3` C++ (2× slower)** — swapping languages shifts end-to-end latency by a factor of one millionth.
> Full analysis in `PRD.md` §19.5A; benchmark code in `bench/bench.rs`.

---

## Architecture

```mermaid
graph TB
    subgraph UI["Tauri desktop shell (React + TypeScript)"]
        U1[Data view]
        U2[Factor view]
        U3[Backtest view]
        U4[Decision monitor view]
        U5[Risk view]
        U6[Compliance view]
    end

    subgraph CORE["Rust quant kernel"]
        S1[data<br/>westock client + cache + snapshot]
        S2[factor<br/>factor computation + cross-section]
        S3[backtest<br/>event-driven engine]
        S4[agent<br/>3 parallel agents + debate aggregation]
        S5[risk<br/>8 risk gates]
        S6[paper<br/>paper matching + ledger]
        S7[audit<br/>decision-chain traceability + replay]
        S8[store<br/>SQLite repository layer]
    end

    subgraph EXT["External"]
        E1[westock.exe<br/>market data]
        E2[LLM service<br/>OpenAI-compatible]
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

**Dependency iron rules** (details in `CONTRACT.md` §1.2):

- Only `risk` may decide whether an intent is executable
- Only `audit` may write audit logs
- Only `data` may spawn `westock`
- Only `agent` may call the LLM
- Backtesting and paper trading share one single `execute_fill`

---

## Core Flows

### Data to backtest report

```mermaid
flowchart TD
    A[Submit backtest request] --> B[Validate parameters]
    B -->|invalid| B1[Return error<br/>engine not entered]
    B -->|valid| C[Check cache coverage]
    C -->|gap found| D[Incremental fetch]
    D -->|failed| D1[Keep breakpoint<br/>continue with existing data]
    D -->|succeeded| E[Compute factors]
    D1 --> E
    E --> F[Cross-sectional standardization and neutralization]
    F --> G[Event-driven loop]
    G --> H{Sell signal?}
    H -->|yes| I{T+1 sellable quantity sufficient?}
    I -->|no| I1[Defer to next trading day]
    I -->|yes| J{Locked at limit-up?}
    J -->|yes| J1[No fill<br/>counted as unfilled]
    J -->|no| K[Match fill and charge fees]
    H -->|no| L{Buy signal?}
    L -->|yes| M{Price inside the band?}
    M -->|no| M1[No fill]
    M -->|yes| N[Round lot + funds check]
    L -->|no --> O[Advance the timeline]
    N -->|insufficient funds| N1[Skip]
    N -->|passed| K
    I1 --> O
    J1 --> O
    M1 --> O
    N1 --> O
    K --> O
    O --> P{Finished?}
    P -->|no| G
    P -->|yes| Q[Performance metrics]
    Q --> R[Report + tick-by-tick detail]
```

### Agent decision to simulated fill

```mermaid
flowchart TD
    A[Trigger decision] --> B[Build context]
    B --> C[Freeze data snapshot<br/>generate snapshot_id]
    C --> D[3 agents in parallel]
    D --> E1[Bull]
    D --> E2[Bear]
    D --> E3[Risk perspective]
    E1 --> F[Debate aggregation]
    E2 --> F
    E3 --> F
    F --> G{Confidence gap > 0.3?}
    G -->|yes| G1[Hold intent]
    G -->|no| H[Trade intent]
    G1 --> I[Intent validation]
    H --> I
    I -->|reasoning has no metric reference| I1[Reject]
    I -->|factor not registered| I2[Reject]
    I -->|passed| J[Risk gates]
    I1 --> N[Write decision record<br/>four-element traceability]
    I2 --> N
    J --> K{Verdict}
    K -->|reject| K1[Record risk event<br/>write back rejection reason]
    K -->|trim| K2[Record before/after values]
    K -->|pass| L[Generate order]
    K1 --> N
    K2 --> L
    L --> M[Paper matching]
    M --> O[Update ledger and equity]
    O --> N
    N --> P[Live UI display]
```

---

## Sequence Diagrams

### Full interaction of a single Agent decision

```mermaid
sequenceDiagram
    participant UI as Frontend
    participant AG as Agent orchestration
    participant DS as Data service
    participant ST as Audit layer
    participant RG as Risk gates
    participant PP as Paper trading
    participant LLM as LLM service

    UI->>AG: agent.trigger_decision(strategy_id)
    AG->>DS: fetch quotes + factors + positions + cash
    DS-->>AG: decision context
    AG->>ST: create_snapshot(context) → snapshot_id
    ST-->>AG: snapshot_id
    AG->>AG: freeze context, bind prompt_version

    par Bull agent
        AG->>LLM: request (bull prompt + redacted context)
        LLM-->>AG: reasoning + confidence
    and Bear agent
        AG->>LLM: request (bear prompt + redacted context)
        LLM-->>AG: reasoning + confidence
    and Risk agent
        AG->>LLM: request (risk prompt + redacted context)
        LLM-->>AG: reasoning + confidence
    end

    AG->>AG: aggregate debate (confidence gap > 0.3 → hold)
    AG->>AG: validate intent (factor whitelist + metric references)
    AG->>RG: evaluate(intent, account, thresholds)
    RG-->>AG: Pass / Trim / Reject
    AG->>ST: write session + traces + intent + risk chain
    ST-->>AG: traced
    alt risk passed or trimmed
        AG->>PP: execute order
        PP-->>AG: fill result
        PP->>ST: write order and fill
    end
    AG-->>UI: DecisionResult
    UI-->>AG: subscribe to EVENT_* stream
```

### Backtesting and paper trading share one fill implementation

```mermaid
sequenceDiagram
    participant BT as Backtest engine
    participant PA as Paper trading
    participant FX as execute_fill (shared)
    participant AC as Account

    BT->>FX: execute_fill(order, bar, account)
    PA->>FX: execute_fill(order, bar, account)
    Note over FX: single implementation<br/>T+1 + price limits + round lot + fees
    FX->>AC: apply_fill (atomic transaction)
    AC-->>FX: position and cash updated
    FX-->>BT: FillOutcome
    FX--->PA: FillOutcome
```

---

## Input / Output Pipeline

```mermaid
flowchart LR
    subgraph IN["Input"]
        I1[User action<br/>symbol pool / params / thresholds]
        I2[westock.exe<br/>JSON output]
        I3[LLM response<br/>JSON]
    end

    subgraph PROC["Processing"]
        P1[Validation layer]
        P2[Data service layer]
        P3[Factor engine]
        P4[Event engine]
        P5[Agent orchestration]
        P6[Risk gates]
        P7[Matching and ledger]
    end

    subgraph OUT["Artifacts"]
        O1[Quote cache<br/>Parquet]
        O2[Factor values<br/>SQLite]
        O3[Backtest report<br/>CSV / HTML]
        O4[Trade intent<br/>decision record]
        O5[Orders and fills]
        O6[Equity curve]
        O7[Audit package<br/>ZIP]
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

| Input | Validation layer | Artifact | Destination |
|---|---|---|---|
| Symbol code | Regex `^(sh\|sz\|bj)\d{6}$` | Symbol metadata | `symbols` table |
| Name | Length ≤ 32, restricted charset; never auto-picks among multiple candidates | Candidate list | UI |
| Symbol pool | Index/sector codes must resolve successfully first | Constituent list | `symbols` table |
| Backtest parameters | Date range, initial cash, factor-ID whitelist | Backtest job | `backtest_runs` |
| Risk thresholds | Numeric range + hard-ceiling check + rejection of "disable" fields | Threshold version | `risk_thresholds` (traced in `audit_log`) |
| Upstream JSON | serde schema validation | Market data | `bars_daily` / cache files |
| LLM response | JSON parsing + factor whitelist + mandatory metric references | Trade intent | `agent_traces` / `trade_intents` |
| Export path | Normalization + allow-list directory check | Export file | User-selected directory |

---

## Directory Layout & Data Volumes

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

**Runtime data volumes** (`<user data dir>/QuantAgent/`):

| Path | Contents | Backup tier |
|---|---|---|
| `cache/` | Quote and factor caches | L2 (rebuildable) |
| `quantagent.db` | Main SQLite DB (orders, fills, positions, decisions) | L0 (critical) |
| `snapshots/` | Decision data snapshots | L0 (critical) |
| `audit/` | Audit archives | L0 (critical) |
| `logs/` | Rolling logs (90 days) | L3 (rebuildable) |
| `config/` | Strategy config and prompt versions | L1 (important) |

> The LLM API key is stored in Windows Credential Manager and never touches disk.

---

## Common Commands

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

> Strategy IDs: `ma-cross` / `turtle` / `granville` / `darvas` / `elder-dual` / `canslim-tech` / `all`.
> Silence reasons are printed by category after the comparison table (insufficient data / condition not triggered / risk blocked) — never guesswork.

> **The first ranged fetch is slow**: the upstream interface has a fixed 20–55 s overhead per call (measured, largely independent of data volume). Backtest/sync fetch in 180-day segments, storing each one as it lands and skipping segments already covered by the cache — **the first run takes roughly 1–3 minutes, while re-runs only fill gaps and usually finish in seconds**. If the upstream fails transiently, already-stored segments are kept, so simply re-running resumes where it stopped.

## Build & Package

The C++ numeric kernel builds through the full MSVC toolchain on Windows, so the MSVC environment must be initialized first (run the `vcvars64.bat && cargo ...` combination in a regular terminal):

```bat
cd /d <project root>
call "<VS install dir>\VC\Auxiliary\Build\vcvars64.bat"
cargo test
cargo build -p quantagent-cli
npx tauri build
```

Artifacts:

- CLI: `target/debug/quantagent.exe` (or `target/release/` with `--release`)
- Desktop installers: `src-tauri/target/release/bundle/msi/*.msi` and `src-tauri/target/release/bundle/nsis/*-setup.exe`
- The first packaging run downloads the WiX / NSIS toolchains and needs internet access

Installer size and startup time (measured on v0.1.0):

| Metric | Value |
|---|---|
| NSIS installer | 2.87 MiB |
| MSI installer | 4.02 MiB |
| Portable executable | 10.70 MiB |
| Native main window appears | 48 ~ 157 ms |
| Frontend load settles | ≈ 9.2 s (includes first-time WebView2 init and backend data loading) |

Reproduce the startup measurement: `powershell -ExecutionPolicy Bypass -File scripts\measure_startup.ps1`

Icons are generated by `python scripts/make_icon.py` (1024×1024 master), then expanded to every size via `npx tauri icon build/icon-src.png -o src-tauri/icons`.

---

## Configuration

| Key | Default | Description |
|---|---|---|
| `data.concurrency` | 4 | Data collection concurrency (max 8) |
| `data.timeout_ms` | 30000 | Upstream call timeout |
| `agent.endpoint` | *to be filled* | OpenAI-compatible endpoint URL |
| `agent.model` | *to be filled* | Model name |
| `agent.temperature` | 0.2 | Low temperature for stability |
| `agent.timeout_ms` | 40000 | Per-agent timeout |
| `agent.max_tokens` | 2000 | Max tokens per response |
| `risk.single_position_max` | 0.20 | Single-symbol position cap (hard ceiling 0.50) |
| `risk.total_position_max` | 0.80 | Total daily position cap |
| `risk.max_trades_per_day` | 20 | Max trades per day |
| `risk.max_amount_per_order` | 50000 | Max amount per order (CNY) |
| `backtest.initial_cash` | 1000000 | Initial cash |
| `audit.retention_days` | 1095 | Audit retention days |

> The single source of truth for parameters is `PRD.md` §19.12.
---

## Troubleshooting

| Symptom | Triage order | Cause | Action |
|---|---|---|---|
| **Slow start or white screen** | ① Check `logs/` for `EV_DATA_FETCH_*` ② Check whether the process is stuck indexing the cache ③ Check memory usage | Oversized cache index / missing WebView2 | Clear `cache/` and rebuild the index; confirm the WebView2 Runtime is installed |
| **Data fetch fails** | ① Read the error code ② `UPSTREAM_TIMEOUT` → lower concurrency ③ `UPSTREAM_SCHEMA` → keep a sample and compare upstream fields ④ `UPSTREAM_RATE_LIMIT` → wait 30 s | Upstream timeout / interface change / rate limiting | Lower `data.concurrency`; on schema errors capture a sample and report `EV_DATA_FETCH_FAIL` |
| **Backtest result differs from last run** | ① Re-run with identical parameters ② Check whether `EV_BACKTEST_NONDET` fired ③ Look for non-deterministic sources | Random seed not pinned / time not frozen | Check `CONTRACT.md` §13 CT-10; randomness must use a fixed seed |
| **Agent produces no intent** | ① Read warnings from `agent.list_sessions` ② Check `truncated` in traces ③ Count `INTENT_INVALID_REASONING` | Reasoning lacks metric references / truncated response / too large bull-bear gap | Verify the prompt demands factor citations; if needed lower `agent.max_tokens` conflicts or switch to single-Agent fast evaluation |
| **Risk gate blocks incorrectly** | ① Read the rule from `risk.list_events` ② Compare values before and after trimming ③ Confirm the threshold version | Threshold too tight / threshold was modified | Confirm the current threshold version before adjusting; historical decisions keep their original threshold snapshot |
| **Paper ledger does not balance** | ① Read `EV_FILL` events ② Check positions at V-1 ③ Check cash at V-2 | Non-atomic transaction / crash midway | Reset with `paper.reset_account` and re-run (requires a second confirmation) |
| **Audit chain misses an element** | ① Read `audit.get_health` ② Identify the missing field type ③ Look for `EV_AUDIT_WRITE_FAIL` | Expired snapshot / unarchived reasoning / audit write failure | Audit write failures abort the decision (F-3); "decision happened but nothing was traced" must never occur |
| **exe larger than 25 MB** | ① Run `cargo build --release` and inspect the artifact ② Check frontend dependencies ③ Check image assets | Dependencies not pruned / assets not compressed | Drop unused frontend dependencies, convert images to SVG |
| **Chinese text renders as garbage** | ① Check file encoding ② Check exported CSV | Encoding mismatch | CSV uses UTF-8 with BOM |

**Triage iron rule**: classify first, then act. The triage order in each row above *is* the damage-control order — do not skip steps and start tuning parameters.

---

## Documentation Map

| Document | Contents | When to read |
|---|---|---|
| `docs/PRD.md` | Product requirements + technical design (chapters 1–16 product, 17–26 technical) | To learn what is being built and how |
| `docs/技术方案.md` | Frozen mirror of the technical design | Historical review traceability (PRD is authoritative) |
| `docs/实施计划.md` | Milestones, task table, dependency check table, gates | Scheduling and execution |
| `docs/API.md` | IPC command contracts, error-code dictionary, permission points, event streams | Frontend/backend integration |
| `docs/CONTRACT.md` | Dependency iron rules, state machines, fail-closed rules, invariants, test contracts | **Must read before writing code** |
| `docs/research/竞品分析与合规调研底稿.md` | Raw competitive and compliance research (with source URLs) | Verifying the basis of `PRD.md` §1.3 and §16.5 |
| `docs/research/性能实测报告_20261125.md` | **Full kernel performance report** (compute layer / FFI / end-to-end) | Verifying the real "how much faster" numbers |
| `docs/design/视觉设计规范.md` | **Financial terminal visual spec** (palette / typography / charts / components / accessibility) | While implementing the frontend |
| `docs/research/WindowsSDK缺失诊断报告.md` | **Windows SDK diagnostic report** (conclusion: installed, not missing) | When troubleshooting the toolchain |
| `docs/research/实施交付报告_20261201.md` | **Delivery report** (M0~M2 + M4 risk, 91 tests green) | Understanding delivered scope and known defects |
| `docs/research/实施交付报告_M3-M6_20261201.md` | **Delivery report M3~M6** (key disaster recovery + six views + audit, 167 tests green) | Understanding this round's scope and known limits |
| `docs/research/测试报告.md` | **Test report — current baseline** (167 tests green / six-strategy end-to-end run / upstream latency measurements / known limits) | Verifying the current test counts and the latest verification results |
| `prompts/` | Cursor prompt set (staged, independently copyable) | When implementing with Cursor |
| `.cursor/rules/` | Cursor always-on rules (shared constraints) | Rules apply automatically with the code |
| `bench/` | Kernel performance benchmarks (Rust / C++ / assembly, reproducible) | Verifying the numbers in `PRD.md` §18.2 and §19.5A |
| `bench/suite/` | **Complete benchmark suite** (suite / e2e / ffi_precise) | Reproducing `docs/research/性能实测报告_20261125.md` |
| `.cursor/rules/25-financial-visual.mdc` | Mandatory financial-visual rules | Applied automatically when touching the frontend |
| `bench/mixed/` | **Trilingual prototype** (C ABI boundary + C++ numerics + C hot path + Rust orchestration) | Verifying the layering design and FFI overhead in `PRD.md` §18.2 |
| `scripts/check_docs_consistency.py` | Documentation consistency checker (five layers: references / semantics / numbers / unique numbering / traceability) | Run once after editing docs |
| `scripts/audit_docs.py` | **Full documentation audit** (count parity / prompt references / AC coverage / rule consistency / forbidden words / structural completeness) | Run once before delivery |
| `scripts/check_i18n_readme.py` | **i18n README consistency checker** (links / structure / numbers / symbols across all ten language versions) | Run once after editing any `README.*.md` |

> **Current baseline: 167 tests green.** The two delivery reports above are historical snapshots of earlier milestones (91 tests at M0~M2+M4, 167 at M3~M6) — `docs/research/测试报告.md` is the authoritative current test report.

---

## Current Status

**v1.0 is implemented and runnable**: documentation set, code, tests and desktop shell are complete end to end.

| Area | Status |
|---|---|
| Requirements | ✅ Complete (incl. competitive analysis and compliance research) |
| Technical design | ✅ Complete |
| Implementation plan | ✅ Complete (133 person-days / 8 milestones / 61 tasks + 3 increment packages) |
| API and engineering contracts | ✅ Complete |
| Cursor prompt set | ✅ Complete (20 staged prompts + 5 always-on rules) |
| Documentation consistency check | ✅ All five layers pass (L1 references / L2 semantics / L3 numbers / L4 unique numbering / L5 traceability) |
| Full documentation audit | ✅ Passed (`scripts/audit_docs.py`, six audit categories) |
| Rust toolchain | ✅ rustc 1.100.0 installed (verified working locally) |
| Performance benchmarks | ✅ Measured (`bench/`, Rust/C++/assembly comparison, 2026-11-25) |
| Trilingual prototype | ✅ Working (`bench/mixed/`, full-chain validation + 52 ns FFI overhead) |
| Code implementation | ✅ M0 ~ M6 landed + M7 four-school increment package |
| Tests | ✅ 167 tests green (unit 139 / determinism 8 / FFI 3 / real-data 3 / M7 risk 6 / M7 strategies 8) |
| Desktop | ✅ Tauri 2 + React builds, exe ≈ 15 MB, verified launchable |
| Strategy library | ✅ Six strategies (MA crossover / Turtle / Granville / Darvas / Elder dual-filter approximation / CANSLIM technical subset) |
| Risk control | ✅ Eight gates (incl. Elder 2% single-trade risk and 6% monthly circuit breaker), fail-closed |
| Data fetching | ✅ Date ranges supported (`--start/--end`), long-horizon strategies usable |

### Known Limitations

1. **Live trading is not implemented**: P0 stops at paper trading; the `Broker` trait only defines the interface (`PRD.md` §7.7).
2. **No intraday scheduling**: decision triggers are manual and post-close; intraday scheduling is P1.
3. **Single data source**: if `westock` alone has insufficient coverage, enable the M3.5 increment package (second data source adapter).
4. **Paper trading uses a local ledger**: when it coexists with `westock`'s built-in paper-trading interface, the local ledger is authoritative.
5. **LLM cost is not quantified**: the per-round cost of three parallel agents must be added to the decision table after M3 measurement.
6. **Data-source licensing needs verification**: before P1, confirm whether `westock` data is licensed from a certified exchange market-data provider (`PRD.md` §16.5 CP-5).
7. **Compliance materials pending**: the software self-description and compliance-report export required for broker due diligence are built in P0 (P1 entry gate, see FR-8.5).
8. **Data latency floor of 4–5 s**: the upstream quote interface has a measured median latency of ~5 s and no push channel, so end-to-end latency in realtime scenarios is bounded by the polling interval (30 s by default). Sub-second latency requires a Level-2 market-data service, which is out of scope for a single-machine desktop architecture.
9. **No tick-level data**: the finest upstream granularity is 1-minute intraday bars, so tick-level signal decisions are impossible.

---

## Disclaimer

This software is a personal quantitative research and paper-trading tool. **It does not constitute investment advice and promises no returns.** All backtest results are simulations based on historical data and do not represent future performance. Live trading involves risk, and programmatic trading must comply with applicable regulatory requirements. Users must exercise their own judgment and bear all consequences. Investing carries risk; decide with care.
