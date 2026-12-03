# QuantAgent — 양적 거래 터미널

[![CI](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml/badge.svg)](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Michael522020/quantagent.svg)](https://github.com/Michael522020/quantagent/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/tauri-2-blue.svg)](https://tauri.app/)
[![Windows](https://img.shields.io/badge/platform-Windows%2010%2F11-lightgrey.svg)](https://github.com/Michael522020/quantagent/releases/latest)

> **상하이·선전 A주를 대상으로 한 양적 거래용 Windows 데스크톱 Agent 도구**: 로컬 데이터 수집 → 팩터 리서치 → 이벤트 기반 백테스트 → 멀티 Agent 의사결정 → 결정론적 리스크 관리 → 모의 거래(페이퍼 트레이딩) → 전체 의사결정 체인 감사 재생, 모두 단일 실행 파일로 패키징.

<div align="center">

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · **[한국어](README.ko.md)** · [Français](README.fr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Português](README.pt.md) · [العربية](README.ar.md)

</div>


| 항목 | 내용 |
|---|---|
| 문서 버전 | v1.0 |
| 플랫폼 | Windows 10 / 11 x64 |
| 기술 스택 | Rust 코어 + Tauri 2 데스크톱 셸 + React/TypeScript 프런트엔드 + SQLite |
| 데이터 소스 | `westock` CLI(텐센트 시세 인터페이스), 패키지와 함께 배포 |
| 1단계 범위 | 리서치 + 백테스트 + 모의 거래(실거래 인터페이스는 예약만, 미구현) |
| 라이선스 | MIT |

---

## 다운로드 및 설치

**[릴리스 페이지](https://github.com/Michael522020/quantagent/releases)** 로 이동해 v0.1.0을 받아가세요:

| 설치 파일 | 크기 | 비고 |
|---|---|---|
| `QuantAgent-0.1.0-x64-setup.exe` | 2.87 MiB | 권장. NSIS 위저드, 중국어/영어 선택 가능, 관리자 권한 불필요 |
| `QuantAgent-0.1.0-x64_zh-CN.msi` | 4.02 MiB | 표준 Windows Installer 위저드(간체 중국어) |

두 설치 파일의 기능은 동일합니다 — 어느 쪽이든 선택하면 됩니다. Windows 11에는 WebView2 런타임이 기본 내장되어 있어 별도의 런타임 설치가 필요 없습니다.

> 설치 파일에는 코드 서명이 되어 있지 않습니다. 최초 실행 시 SmartScreen이 "알 수 없는 게시자"를 경고할 수 있습니다 — **자세히 정보 → 그래도 실행**을 선택하세요.

---

## 기능 매트릭스

| 기능 | 설명 | 1단계 | 위치 |
|---|---|---|---|
| 전체 시장 데이터 수집 | A주 5,581개 종목 목록, 일봉/분봉, 재무제표 3종, 자금 흐름, 섹터, 거래 일정 | ✅ | 데이터 뷰 |
| 팩터 리서치 | 기술 지표 9개군 + 펀더멘털 4개군 + **심리적 팩터(애널리스트 평가 / 공시 / 뉴스 이슈량)** + z-score 표준화 + 시가총액 중립화 | ✅ | 팩터 뷰 |
| 이벤트 기반 백테스트 | A주 규칙 6종 기본 내장: T+1 결제, 가격 제한, 가격 캔지, 주문 물량 단위, 거래 정지, 조정; 수수료/인지세/이체 수수료 | ✅ | 백테스트 뷰 |
| 멀티 Agent 의사결정 | 강세 / 약세 / 리스크 3관점 병렬 토론 + 집계, 구조화된 거래 의도 출력 | ✅ | 의사결정 모니터 뷰 |
| 결정론적 리스크 관리 | 리스크 게이트 8종, 기계적 강제 집행, **우회 불가, 해제 불가** | ✅ | 리스크 뷰 |
| 모의 거래 | 지정가 체결, T+1 포지션 분할, 원장 보존, 자산 곡선 | ✅ | 의사결정 모니터 뷰 |
| 의사결정 체인 감사 | 4요소 이력 기록 + 틱 단위 재생 + 감사 패키지 내보내기 | ✅ | 컴플라이언스 뷰 |
| **실시간 시그널** | **L1 밀리초 매수/매도 포인트(500종목 전체 시장 ≤ 50 ms) + L2 초 단위 AI 분석(비동기) + 데이터 신선도 표시** | ✅ | 실시간 모니터 뷰 |
| **3개 언어 커널** | Rust 오케스트레이션 / C ABI 경계 / C++ 수치 계산, 52 ns FFI 왕복, 측정된 수치 편차 0 | ✅ | 커널 |
| **터미널급 비주얼** | 다크 프로페셔널 터미널 스타일, **A주 빨강 상승/녹색 하락**, tabular numerals, 차트 팔레트 오버라이드, 듀얼 인코딩 시그널 카드 | ✅ | 전역 |
| 실거래 주문 | miniQMT / PTrade 어댑터 | ❌ 2단계 | trait 예약만 |

**핵심 지표**: 콜드 스타트 ≤ 3초; 패키지 크기 ≤ 25 MB; 메모리 피크 ≤ 2 GB; 디스크 사용량 ≤ 10 GB; 최소 매수 수량 100주; 종목당 포지션 상한 0.20(하드 상한 0.50).

### 커널 속도 향상 실측 (2026-11-25, 전체 보고서는 `docs/research/性能实测报告_20261125.md`)

| 지표 | 실측 |
|---|---|
| 계산 계층 속도 향상 (C++ vs Rust) | **4.9% ~ 11.3%** |
| FFI 크로스 언어 순 오버헤드 | **2.18 ns/콜** (500종목 합계 1.09 μs) |
| **사용자가 체감하는 개선, 실시간 경로** | **0.017 ms (0.0002%)** |
| **사용자가 체감하는 개선, 백테스트 경로** | **0.025 ms (2.32%)** |
| 손익분기점 | 커널이 업스트림 지연과 대등해지려면 약 **14,500배** 더 많은 연산이 필요 |

> 수치 일관성: Rust와 C++ 구현 간 최대 편차는 **0.000e+00**(두 계층이 서로 교차 검증할 수 있음).
> **결론: 3계층 아키텍처는 "속도"를 위해 구축해서는 안 됩니다 — `unsafe` 영역을 최소화하고 ABI를 이식 가능하게 유지하기 위해 구축해야 합니다.**

### 실시간 경로 지연 (실측, 2026-11-25)

| 단계 | Rust | C++ | 직접 작성한 어셈블리 | 비고 |
|---|---|---|---|---|
| 전체 시장 팩터 계산 (500종목 × 13팩터) | **1,810 μs** | 1,844 μs | — | Rust와 C++ 동등 |
| 전체 시장 시그널 판정 (500종목) | **12 μs** | 6 μs | — | 절대 차이는 무시 가능 |
| 리스크 게이트 (단일 호출) | **0.002 μs** | 0.002 μs | — | 동일 수준 |
| z-score 스케일링 (동일 작업 20만 회) | — | **0.54 μs** | 1.13 μs | 어셈블리는 **0.48× (2배 느림)** — 채택하지 않음 |
| 바이너리 크기 | **176 KB** | 281 KB | — | Rust가 37% 작음 |
| L1 시그널 계층 종단간 (데이터 이미 준비됨) | **≤ 50 ms** | 목표값 |
| **시세 조회 (단일 / 20개 배치)** | **≈ 5,086 / 4,301 ms** | **병목은 업스트림에 있으며 압축 불가** |
| L2 AI 분석 | 3–10초 | LLM 추론 물리 지연 |

> 결론 1: **커널은 데이터 수집보다 약 3자리(천 배) 빠릅니다.** 따라서 실시간 기능은 "서브초 종단간"이 아니라 "캐시 신선도 내 밀리초 시그널 + 초 단위 AI 분석"으로 포지셔닝됩니다.
> 결론 2: **Rust와 C++는 성능이 동등하며(차이 2% 이내)**, 직접 작성한 어셈블리는 `-O3` C++의 **0.48×(2배 느림)**에 불과합니다 — 언어를 바꾸어도 종단간 지연에 미치는 영향은 100만분의 1 수준입니다.
> 전체 분석은 `PRD.md` §19.5A, 벤치마크 코드는 `bench/bench.rs` 참조.

---

## 아키텍처

```mermaid
graph TB
    subgraph UI["Tauri 데스크톱 셸 (React + TypeScript)"]
        U1[데이터 뷰]
        U2[팩터 뷰]
        U3[백테스트 뷰]
        U4[의사결정 모니터 뷰]
        U5[리스크 뷰]
        U6[컴플라이언스 뷰]
    end

    subgraph CORE["Rust 양적 커널"]
        S1[data<br/>westock 클라이언트 + 캐시 + 스냅샷]
        S2[factor<br/>팩터 계산 + 횡단면]
        S3[backtest<br/>이벤트 기반 엔진]
        S4[agent<br/>3개 에이전트 병렬 + 토론 집계]
        S5[risk<br/>8개 리스크 게이트]
        S6[paper<br/>모의 거래 체결 + 원장]
        S7[audit<br/>의사결정 체인 이력 기록 + 재생]
        S8[store<br/>SQLite 리포지토리 계층]
    end

    subgraph EXT["외부"]
        E1[westock.exe<br/>시장 데이터]
        E2[LLM 서비스<br/>OpenAI 호환]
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

**의존성 철칙** (자세한 내용은 `CONTRACT.md` §1.2):

- `risk`만 의도의 실행 가능 여부를 판단할 수 있음
- `audit`만 감사 로그를 작성할 수 있음
- `data`만 `westock`를 spawn할 수 있음
- `agent`만 LLM을 호출할 수 있음
- 백테스트와 모의 거래는 동일한 `execute_fill` 하나를 공유함

---

## 핵심 흐름

### 데이터에서 백테스트 리포트까지

```mermaid
flowchart TD
    A[백테스트 요청 제출] --> B[파라미터 검증]
    B -->|잘못됨| B1[오류 반환<br/>엔진 진입 안 함]
    B -->|유효| C[캐시 커버리지 확인]
    C -->|갭 발견| D[증분 조회]
    D -->|실패| D1[중단점 유지<br/>기존 데이터로 계속 진행]
    D -->|성공| E[팩터 계산]
    D1 --> E
    E --> F[횡단면 표준화 및 중립화]
    F --> G[이벤트 기반 루프]
    G --> H{매도 신호?}
    H -->|예| I{T+1 매도 가능 수량 충분?}
    I -->|아니오| I1[다음 거래일로 이월]
    I -->|예| J{상한가로 고정?}
    J -->|예| J1[미체결<br/>미체결 통계에 포함]
    J -->|아니오| K[체결 매칭 및 수수료 부과]
    H -->|아니오| L{매수 신호?}
    L -->|예| M{가격이 밴드 안인가?}
    M -->|아니오| M1[미체결]
    M -->|예| N[정수 거래 단위 + 자금 확인]
    L -->|아니오 --> O[타임라인 전진]
    N -->|자금 부족| N1[건너뛰기]
    N -->|통과| K
    I1 --> O
    J1 --> O
    M1 --> O
    N1 --> O
    K --> O
    O --> P{종료됨?}
    P -->|아니오| G
    P -->|예| Q[성과 지표]
    Q --> R[리포트 + 틱 단위 상세]
```

### Agent 의사결정에서 모의 체결까지

```mermaid
flowchart TD
    A[의사결정 트리거] --> B[컨텍스트 구성]
    B --> C[데이터 스냅샷 동결<br/>snapshot_id 생성]
    C --> D[3개 에이전트 병렬]
    D --> E1[강세]
    D --> E2[약세]
    D --> E3[리스크 관점]
    E1 --> F[토론 집계]
    E2 --> F
    E3 --> F
    F --> G{신뢰도 차이 > 0.3?}
    G -->|예| G1[관망 의도]
    G -->|아니오| H[거래 의도]
    G1 --> I[의도 검증]
    H --> I
    I -->|추론에 지표 참조 없음| I1[거부]
    I -->|팩터 미등록| I2[거부]
    I -->|통과| J[리스크 게이트]
    I1 --> N[의사결정 기록 작성<br/>4요소 이력 기록]
    I2 --> N
    J --> K{판정}
    K -->|거부| K1[리스크 이벤트 기록<br/>거부 사유 되돌려 쓰기]
    K -->|조정| K2[조정 전후 값 기록]
    K -->|통과| L[주문 생성]
    K1 --> N
    K2 --> L
    L --> M[모의 거래 매칭]
    M --> O[원장 및 자산 갱신]
    O --> N
    N --> P[UI 실시간 표시]
```

---

## 시퀀스 다이어그램

### 단일 Agent 의사결정의 전체 상호작용

```mermaid
sequenceDiagram
    participant UI as 프런트엔드
    participant AG as 에이전트 오케스트레이션
    participant DS as 데이터 서비스
    participant ST as 감사 계층
    participant RG as 리스크 게이트
    participant PP as 모의 거래
    participant LLM as LLM 서비스

    UI->>AG: agent.trigger_decision(strategy_id)
    AG->>DS: 시세 + 팩터 + 포지션 + 자금 조회
    DS-->>AG: 의사결정 컨텍스트
    AG->>ST: create_snapshot(context) → snapshot_id
    ST-->>AG: snapshot_id
    AG->>AG: 컨텍스트 동결, prompt_version 바인딩

    par 강세 에이전트
        AG->>LLM: 요청 (강세 프롬프트 + 마스킹된 컨텍스트)
        LLM-->>AG: 추론 + 신뢰도
    and 약세 에이전트
        AG->>LLM: 요청 (약세 프롬프트 + 마스킹된 컨텍스트)
        LLM-->>AG: 추론 + 신뢰도
    and 리스크 에이전트
        AG->>LLM: 요청 (리스크 프롬프트 + 마스킹된 컨텍스트)
        LLM-->>AG: 추론 + 신뢰도
    end

    AG->>AG: 토론 집계 (신뢰도 차이 > 0.3 → 관망)
    AG->>AG: 의도 검증 (팩터 화이트리스트 + 지표 참조)
    AG->>RG: evaluate(intent, account, thresholds)
    RG-->>AG: Pass / Trim / Reject
    AG->>ST: 세션 + traces + intent + 리스크 체인 기록
    ST-->>AG: 이력 기록 완료
    alt 리스크 통과 또는 조정
        AG->>PP: 주문 실행
        PP-->>AG: 체결 결과
        PP->>ST: 주문 및 체결 기록
    end
    AG-->>UI: DecisionResult
    UI-->>AG: EVENT_* 스트림 구독
```

### 백테스트와 모의 거래는 하나의 체결 구현을 공유

```mermaid
sequenceDiagram
    participant BT as 백테스트 엔진
    participant PA as 모의 거래
    participant FX as execute_fill (공유)
    participant AC as Account

    BT->>FX: execute_fill(order, bar, account)
    PA->>FX: execute_fill(order, bar, account)
    Note over FX: 단일 구현<br/>T+1 + 가격 제한 + 정수 거래 단위 + 수수료
    FX->>AC: apply_fill (원자적 트랜잭션)
    AC-->>FX: 포지션 및 자금 갱신
    FX-->>BT: FillOutcome
    FX--->PA: FillOutcome
```

---

## 입력 / 출력 파이프라인

```mermaid
flowchart LR
    subgraph IN["입력"]
        I1[사용자 조작<br/>종목 풀 / 파라미터 / 임계값]
        I2[westock.exe<br/>JSON 출력]
        I3[LLM 응답<br/>JSON]
    end

    subgraph PROC["처리"]
        P1[검증 계층]
        P2[데이터 서비스 계층]
        P3[팩터 엔진]
        P4[이벤트 엔진]
        P5[에이전트 오케스트레이션]
        P6[리스크 게이트]
        P7[체결 및 원장]
    end

    subgraph OUT["산출물"]
        O1[시세 캐시<br/>Parquet]
        O2[팩터 값<br/>SQLite]
        O3[백테스트 리포트<br/>CSV / HTML]
        O4[거래 의도<br/>의사결정 기록]
        O5[주문 및 체결]
        O6[자산 곡선]
        O7[감사 패키지<br/>ZIP]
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

| 입력 | 검증 계층 | 산출물 | 저장 위치 |
|---|---|---|---|
| 종목 코드 | 정규식 `^(sh\|sz\|bj)\d{6}$` | 종목 메타데이터 | `symbols` 테이블 |
| 이름 | 길이 ≤ 32, 제한된 문자 집합; 여러 후보 중 자동 선택하지 않음 | 후보 목록 | UI |
| 종목 풀 | 지수/섹터 코드는 먼저 정상 해석되어야 함 | 구성 종목 목록 | `symbols` 테이블 |
| 백테스트 파라미터 | 날짜 범위, 초기 자금, 팩터 ID 화이트리스트 | 백테스트 작업 | `backtest_runs` |
| 리스크 임계값 | 수치 범위 + 하드 상한 검사 + "비활성화" 필드 거부 | 임계값 버전 | `risk_thresholds` (`audit_log`에 이력 기록) |
| 업스트림 JSON | serde 스키마 검증 | 시장 데이터 | `bars_daily` / 캐시 파일 |
| LLM 응답 | JSON 파싱 + 팩터 화이트리스트 + 지표 참조 필수 | 거래 의도 | `agent_traces` / `trade_intents` |
| 내보내기 경로 | 정규화 + 허용 목록 디렉터리 검사 | 내보낸 파일 | 사용자가 선택한 디렉터리 |

---

## 디렉터리 구조와 데이터 볼륨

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

**런타임 데이터 볼륨** (`<user data dir>/QuantAgent/`):

| 경로 | 내용 | 백업 등급 |
|---|---|---|
| `cache/` | 시세 및 팩터 캐시 | L2 (재구축 가능) |
| `quantagent.db` | 메인 SQLite DB (주문, 체결, 포지션, 의사결정) | L0 (핵심) |
| `snapshots/` | 의사결정 데이터 스냅샷 | L0 (핵심) |
| `audit/` | 감사 아카이브 | L0 (핵심) |
| `logs/` | 순환 로그 (90일) | L3 (재구축 가능) |
| `config/` | 전략 설정 및 프롬프트 버전 | L1 (중요) |

> LLM API 키는 Windows 자격 증명 관리자에 저장되며 디스크에 기록되지 않습니다.

---

## 일반 명령어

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

> 전략 ID: `ma-cross` / `turtle` / `granville` / `darvas` / `elder-dual` / `canslim-tech` / `all`.
> 무응답 사유는 비교표 이후 범주별로 출력됩니다(데이터 부족 / 조건 미발생 / 리스크 차단) — 절대 추측으로 판단하지 않습니다.

> **첫 구간 조회는 느립니다**: 업스트림 인터페이스에는 호출당 20~55초의 고정 오버헤드가 있습니다(실측, 데이터 양과 거의 무관). 백테스트/동기화는 180일 단위로 나누어 구간별로 저장하며, 이미 캐시가 덮은 구간은 건너뜁니다 — **첫 실행은 약 1~3분이 걸리지만, 재실행은 누락된 구간만 채워 보통 몇 초면 끝납니다**. 업스트림이 일시적으로 실패해도 이미 저장된 구간은 유지되므로, 그대로 재실행하면 중단 지점부터 이어서 진행됩니다.

## 빌드 및 패키징

C++ 수치 커널은 Windows에서 전체 MSVC 툴체인을 통해 빌드되므로, 먼저 MSVC 환경을 초기화해야 합니다(일반 터미널에서 `vcvars64.bat && cargo ...` 조합을 실행하세요):

```bat
cd /d <project root>
call "<VS install dir>\VC\Auxiliary\Build\vcvars64.bat"
cargo test
cargo build -p quantagent-cli
npx tauri build
```

산출물:

- CLI: `target/debug/quantagent.exe` (`--release` 사용 시 `target/release/`)
- 데스크톱 설치 파일: `src-tauri/target/release/bundle/msi/*.msi` 및 `src-tauri/target/release/bundle/nsis/*-setup.exe`
- 첫 패키징 실행은 WiX / NSIS 툴체인을 다운로드하므로 인터넷 접근이 필요합니다

설치 파일 크기와 시작 시간 (v0.1.0 실측):

| 지표 | 값 |
|---|---|
| NSIS 설치 파일 | 2.87 MiB |
| MSI 설치 파일 | 4.02 MiB |
| 포터블 실행 파일 | 10.70 MiB |
| 네이티브 메인 창 표시 | 48 ~ 157 ms |
| 프런트엔드 로드 안정화 | ≈ 9.2 s (최초 WebView2 초기화 및 백엔드 데이터 로딩 포함) |

시작 시간 측정 재현: `powershell -ExecutionPolicy Bypass -File scripts\measure_startup.ps1`

아이콘은 `python scripts/make_icon.py`로 생성되며(1024×1024 마스터), `npx tauri icon build/icon-src.png -o src-tauri/icons`로 모든 크기로 확장됩니다.

---

## 설정

| 키 | 기본값 | 설명 |
|---|---|---|
| `data.concurrency` | 4 | 데이터 수집 동시성 (최대 8) |
| `data.timeout_ms` | 30000 | 업스트림 호출 타임아웃 |
| `agent.endpoint` | *추후 기입* | OpenAI 호환 엔드포인트 URL |
| `agent.model` | *추후 기입* | 모델 이름 |
| `agent.temperature` | 0.2 | 안정성을 위한 낮은 온도 |
| `agent.timeout_ms` | 40000 | 에이전트별 타임아웃 |
| `agent.max_tokens` | 2000 | 응답당 최대 토큰 수 |
| `risk.single_position_max` | 0.20 | 종목당 포지션 상한 (하드 상한 0.50) |
| `risk.total_position_max` | 0.80 | 일별 총 포지션 상한 |
| `risk.max_trades_per_day` | 20 | 일일 최대 거래 횟수 |
| `risk.max_amount_per_order` | 50000 | 주문당 최대 금액 (CNY) |
| `backtest.initial_cash` | 1000000 | 초기 자금 |
| `audit.retention_days` | 1095 | 감사 보관 기간(일) |

> 파라미터의 단일 진실 원천은 `PRD.md` §19.12입니다.

---

## 문제 해결

| 증상 | 점검 순서 | 원인 | 조치 |
|---|---|---|---|
| **느린 시작 또는 흰 화면** | ① `logs/`에서 `EV_DATA_FETCH_*` 확인 ② 프로세스가 캐시 인덱싱에 멈췄는지 확인 ③ 메모리 사용량 확인 | 캐시 인덱스가 과도하게 큼 / WebView2 누락 | `cache/`를 지우고 인덱스 재구축; WebView2 Runtime이 설치되어 있는지 확인 |
| **데이터 조회 실패** | ① 오류 코드 확인 ② `UPSTREAM_TIMEOUT` → 동시성 낮추기 ③ `UPSTREAM_SCHEMA` → 샘플을 보관하고 업스트림 필드 비교 ④ `UPSTREAM_RATE_LIMIT` → 30초 대기 | 업스트림 타임아웃 / 인터페이스 변경 / 레이트 리밋 | `data.concurrency` 낮추기; 스키마 오류 시 샘플을 수집해 `EV_DATA_FETCH_FAIL` 보고 |
| **백테스트 결과가 직전 실행과 다름** | ① 동일 파라미터로 재실행 ② `EV_BACKTEST_NONDET` 발생 여부 확인 ③ 비결정적 원천 탐색 | 무작위 시드 고정 누락 / 시간 동결 누락 | `CONTRACT.md` §13 CT-10 확인; 무작위성은 고정 시드를 사용해야 함 |
| **Agent가 의도를 생성하지 않음** | ① `agent.list_sessions`의 경고 확인 ② traces의 `truncated` 확인 ③ `INTENT_INVALID_REASONING` 카운트 | 추론에 지표 참조가 없음 / 응답 잘림 / 강세-약세 차이 과대 | 프롬프트가 팩터 인용을 요구하는지 확인; 필요 시 `agent.max_tokens` 충돌을 낮추거나 단일 Agent 빠른 평가로 전환 |
| **리스크 게이트가 잘못 차단함** | ① `risk.list_events`의 rule 확인 ② 조정 전후 값 비교 ③ 임계값 버전 확인 | 임계값이 과도하게 엄격 / 임계값이 변경됨 | 조정 전 현재 임계값 버전을 확인; 과거 의사결정은 원래 임계값 스냅샷 유지 |
| **모의 거래 원장이 맞지 않음** | ① `EV_FILL` 이벤트 확인 ② V-1 시점 포지션 확인 ③ V-2 시점 자금 확인 | 비원자적 트랜잭션 / 중간에 크래시 | `paper.reset_account`으로 초기화 후 재실행 (2차 확인 필요) |
| **감사 체인에 요소 누락** | ① `audit.get_health` 확인 ② 누락된 필드 유형 특정 ③ `EV_AUDIT_WRITE_FAIL` 탐색 | 스냅샷 만료 / 추론 미보관 / 감사 기록 실패 | 감사 기록 실패는 의사결정을 중단함 (F-3); "의사결정은 발생했으나 아무것도 기록되지 않은" 상태가 있어서는 안 됨 |
| **exe 크기가 25 MB 초과** | ① `cargo build --release` 실행 후 산출물 확인 ② 프런트엔드 의존성 확인 ③ 이미지 자산 확인 | 의존성 정리 안 됨 / 자산 압축 안 됨 | 사용하지 않는 프런트엔드 의존성 제거, 이미지를 SVG로 변환 |
| **중국어 텍스트가 깨져 보임** | ① 파일 인코딩 확인 ② 내보낸 CSV 확인 | 인코딩 불일치 | CSV는 UTF-8 with BOM 사용 |

**점검 철칙**: 먼저 분류한 뒤 조치하세요. 위 표 각 행의 점검 순서가 곧 피해 차단 순서입니다 — 단계를 건너뛰고 파라미터 튜닝부터 하지 마세요.

---

## 문서 맵

| 문서 | 내용 | 언제 읽을까 |
|---|---|---|
| `docs/PRD.md` | 제품 요구사항 + 기술 설계 (1~16장 제품, 17~26장 기술) | 무엇을 어떻게 만드는지 알아볼 때 |
| `docs/技术方案.md` | 기술 설계의 동결 미러 | 과거 리뷰 이력 추적 (내용은 PRD 기준) |
| `docs/实施计划.md` | 마일스톤, 작업 테이블, 의존성 검사 테이블, 게이트 | 일정 관리와 실행 |
| `docs/API.md` | IPC 명령 계약, 오류 코드 사전, 권한 지점, 이벤트 스트림 | 프런트엔드/백엔드 연동 |
| `docs/CONTRACT.md` | 의존성 철칙, 상태 머신, fail-closed 규칙, 불변식, 테스트 계약 | **코드를 작성하기 전에 반드시 읽을 것** |
| `docs/research/竞品分析与合规调研底稿.md` | 경쟁 및 컴플라이언스 원천 조사 자료 (출처 URL 포함) | `PRD.md` §1.3 및 §16.5의 근거 검증 |
| `docs/research/性能实测报告_20261125.md` | **커널 성능 전체 보고서** (계산 계층 / FFI / 종단간) | 실제 "얼마나 빨라졌는가" 수치 검증 |
| `docs/design/视觉设计规范.md` | **금융 터미널 비주얼 규격** (팔레트 / 타이포그래피 / 차트 / 컴포넌트 / 접근성) | 프런트엔드 구현 시 |
| `docs/research/WindowsSDK缺失诊断报告.md` | **Windows SDK 진단 보고서** (결론: 설치되어 있음, 누락 아님) | 툴체인 문제 해결 시 |
| `docs/research/实施交付报告_20261201.md` | **납품 보고서** (M0~M2 + M4 리스크, 테스트 91개 통과) | 납품 범위와 알려진 결함 파악 |
| `docs/research/实施交付报告_M3-M6_20261201.md` | **납품 보고서 M3~M6** (키 관리 장애 대응 + 6개 뷰 + 감사, 테스트 167개 통과) | 이번 라운드의 범위와 알려진 한계 파악 |
| `docs/research/测试报告.md` | **테스트 리포트 — 현재 기준** (테스트 167개 통과 / 6개 전략 엔드투엔드 실측 / 업스트림 소요 시간 실측 / 알려진 제한) | 현재 테스트 수치와 최신 검증 결과 확인 |
| `prompts/` | Cursor 프롬프트 세트 (단계별, 독립 복사 가능) | Cursor로 구현할 때 |
| `.cursor/rules/` | Cursor 상시 규칙 (공통 제약) | 규칙은 코드와 함께 자동 적용 |
| `bench/` | 커널 성능 벤치마크 (Rust / C++ / 어셈블리, 재현 가능) | `PRD.md` §18.2 및 §19.5A의 수치 검증 |
| `bench/suite/` | **전체 벤치마크 스위트** (suite / e2e / ffi_precise) | `docs/research/性能实测报告_20261125.md` 재현 |
| `.cursor/rules/25-financial-visual.mdc` | 금융 비주얼 필수 규칙 | 프런트엔드 수정 시 자동 적용 |
| `bench/mixed/` | **3개 언어 프로토타입** (C ABI 경계 + C++ 수치 계산 + C 핫패스 + Rust 오케스트레이션) | `PRD.md` §18.2의 계층 설계와 FFI 오버헤드 검증 |
| `scripts/check_docs_consistency.py` | 문서 일관성 검사기 (5개 층: 참조 / 의미 / 수치 / 고유 번호 / 추적성) | 문서 편집 후 1회 실행 |
| `scripts/audit_docs.py` | **문서 세트 전체 감사** (수량 대조 / 프롬프트 참조 / AC 커버리지 / 규칙 일관성 / 금지어 / 구조 완결성) | 납품 전 1회 실행 |
| `scripts/check_i18n_readme.py` | **i18n README 일관성 검사기** (10개 언어의 링크 / 구조 / 숫자 / 기호 대조) | `README.*.md` 수정 후 1회 실행 |

> **현재 기준: 테스트 167개 통과.** 위의 두 납품 보고서는 초기 마일스톤의 역사적 스냅샷입니다(M0~M2+M4는 91개, M3~M6는 167개) — 현재 권위 있는 테스트 리포트는 `docs/research/测试报告.md` 를 참조하세요.

---

## 현재 상태

**v1.0은 구현되어 실행 가능합니다**: 문서 세트, 코드, 테스트, 데스크톱 셸이 종단간으로 완성되었습니다.

| 영역 | 상태 |
|---|---|
| 요구사항 | ✅ 완료 (경쟁 분석 및 컴플라이언스 조사 포함) |
| 기술 설계 | ✅ 완료 |
| 구현 계획 | ✅ 완료 (133 인일 / 8개 마일스톤 / 61개 작업 + 3개 증분 패키지) |
| API 및 엔지니어링 계약 | ✅ 완료 |
| Cursor 프롬프트 세트 | ✅ 완료 (단계별 프롬프트 20개 + 상시 규칙 5개) |
| 문서 일관성 검사 | ✅ 5개 층 모두 통과 (L1 참조 / L2 의미 / L3 수치 / L4 고유 번호 / L5 추적성) |
| 문서 세트 전체 감사 | ✅ 통과 (`scripts/audit_docs.py`, 6개 감사 범주) |
| Rust 툴체인 | ✅ rustc 1.100.0 설치됨 (로컬에서 동작 검증) |
| 성능 벤치마크 | ✅ 실측 완료 (`bench/`, Rust/C++/어셈블리 비교, 2026-11-25) |
| 3개 언어 프로토타입 | ✅ 동작 확인 (`bench/mixed/`, 종단간 검증 + 52 ns FFI 오버헤드) |
| 코드 구현 | ✅ M0 ~ M6 모두 반영 + M7 4대 학파 증분 패키지 |
| 테스트 | ✅ 167개 테스트 통과 (단위 139 / 결정성 8 / FFI 3 / 실제 데이터 3 / M7 리스크 6 / M7 전략 8) |
| 데스크톱 | ✅ Tauri 2 + React 빌드 성공, exe ≈ 15 MB, 실행 가능 확인 |
| 전략 라이브러리 | ✅ 6개 전략 (MA 교차 / 터틀 / 그랜빌 / 다르바스 / 엘더 듀얼 필터 근사 / CANSLIM 기술적 부분집합) |
| 리스크 관리 | ✅ 8개 게이트 (엘더 2% 단일 거래 리스크 및 월간 6% 서킷 브레이커 포함), fail-closed |
| 데이터 수집 | ✅ 날짜 범위 지원 (`--start/--end`), 장기 전략 사용 가능 |

### 알려진 제약

1. **실거래는 미구현**: P0은 모의 거래에서 끝나며, `Broker` trait은 인터페이스만 정의합니다 (`PRD.md` §7.7).
2. **장중 스케줄링 없음**: 의사결정 트리거는 수동이며 장 마감 후에만 동작합니다; 장중 스케줄링은 P1입니다.
3. **단일 데이터 소스**: `westock`만으로 커버리지가 부족하면 M3.5 증분 패키지(두 번째 데이터 소스 어댑터)를 활성화해야 합니다.
4. **모의 거래는 로컬 원장 사용**: `westock`의 내장 모의 거래 인터페이스와 공존하는 경우 로컬 원장이 기준입니다.
5. **LLM 비용은 미산정**: 3개 병렬 에이전트의 라운드당 비용은 M3 실측 후 의사결정 테이블에 추가해야 합니다.
6. **데이터 소스 라이선스 검증 필요**: P1 이전에 `westock` 데이터가 인증된 거래소 시세 정보 허가 기관으로부터 공급받았는지 확인해야 합니다 (`PRD.md` §16.5 CP-5).
7. **컴플라이언스 자료 대기 중**: 증권사 실사(due diligence)에 필요한 소프트웨어 자기 설명서 및 컴플라이언스 보고서 내보내기 기능은 P0에서 구축합니다 (P1 진입 게이트, FR-8.5 참조).
8. **데이터 지연 하한 4~5초**: 업스트림 시세 인터페이스의 실측 중앙 지연은 약 5초이며 푸시 채널이 없어, 실시간 시나리오의 종단간 지연은 폴링 간격(기본 30초)에 의해 제한됩니다. 서브초 지연에는 레벨-2 시세 서비스가 필요하며, 이는 단일 머신 데스크톱 아키텍처의 범위를 벗어납니다.
9. **틱 레벨 데이터 없음**: 업스트림의 가장 세밀한 단위는 1분 분봉이므로 틱 레벨 시그널 판정은 불가능합니다.

---

## 면책 조항

이 소프트웨어는 개인 양적 리서치 및 모의 거래 도구입니다. **투자 자문이 아니며 수익을 보장하지 않습니다.** 모든 백테스트 결과는 과거 데이터를 기반으로 한 시뮬레이션이며 미래 성과를 나타내지 않습니다. 실거래에는 위험이 따르며, 프로그램 트레이딩은 적용되는 관련 규제를 준수해야 합니다. 사용자는 스스로 판단하고 모든 결과를 부담해야 합니다. 투자에는 위험이 있습니다. 신중하게 결정하세요.
