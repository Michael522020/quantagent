# QuantAgent — Terminal für quantitatives Trading

[![CI](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml/badge.svg)](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Michael522020/quantagent.svg)](https://github.com/Michael522020/quantagent/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/tauri-2-blue.svg)](https://tauri.app/)
[![Windows](https://img.shields.io/badge/platform-Windows%2010%2F11-lightgrey.svg)](https://github.com/Michael522020/quantagent/releases/latest)

> **Ein Windows-Desktop-Agentenwerkzeug für quantitatives Trading an den A-Aktien in Shanghai und Shenzhen**: lokale Datenerhebung → Faktorresearch → ereignisgetriebenes Backtesting → Multi-Agent-Entscheidungen → deterministische Risikokontrolle → Paper Trading (simuliertes Trading) → vollständige Audit-Wiedergabe der Entscheidungskette, alles in einer einzigen ausführbaren Datei gebündelt.

<div align="center">

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Français](README.fr.md) · **[Deutsch](README.de.md)** · [Español](README.es.md) · [Português](README.pt.md) · [العربية](README.ar.md)

</div>


| Element | Wert |
|---|---|
| Dokumentversion | v1.0 |
| Plattform | Windows 10 / 11 x64 |
| Tech-Stack | Rust-Kern + Tauri-2-Desktop-Shell + React/TypeScript-Frontend + SQLite |
| Datenquelle | `westock` CLI (Tencent-Kursschnittstelle), im Paket enthalten |
| Umfang der ersten Phase | Research + Backtesting + Paper Trading (Schnittstelle für Live-Trading reserviert, nicht implementiert) |
| Lizenz | MIT |

---

## Herunterladen und Installieren

Besuchen Sie die **[Releases-Seite](https://github.com/Michael522020/quantagent/releases)** und holen Sie sich v0.1.0:

| Installationsprogramm | Größe | Hinweise |
|---|---|---|
| `QuantAgent-0.1.0-x64-setup.exe` | 2.87 MiB | Empfohlen. NSIS-Assistent, Chinesisch/Englisch wählbar, keine Administratorrechte erforderlich |
| `QuantAgent-0.1.0-x64_zh-CN.msi` | 4.02 MiB | Standard-Windows-Installer-Assistent (vereinfachtes Chinesisch) |

Beide Installationsprogramme bieten denselben Funktionsumfang — wählen Sie eines davon. Windows 11 bringt die WebView2-Laufzeit bereits mit, daher ist keine zusätzliche Laufzeitinstallation nötig.

> Die Installationsprogramme sind nicht mit einem Codezertifikat signiert. SmartScreen meldet beim ersten Start möglicherweise einen „unbekannten Herausgeber" — wählen Sie **Weitere Informationen → Trotzdem ausführen**.

---

## Fähigkeitsmatrix

| Fähigkeit | Beschreibung | Phase 1 | Ort |
|---|---|---|---|
| Datenerhebung für den Gesamtmarkt | Universum von 5,581 A-Aktien-Titeln, Tages-/Minutenbalken, drei Finanzberichte, Kapitalfluss, Sektoren, Handelskalender | ✅ | Datenansicht |
| Faktorresearch | 9 Familien technischer Indikatoren + 4 Familien Fundamentalindikatoren + **Sentiment-Faktoren (Analystenbewertungen / Unternehmensmeldungen / Nachrichtenaufkommen)** + z-score-Standardisierung + Neutralisierung nach Marktkapitalisierung | ✅ | Faktoransicht |
| Ereignisgetriebenes Backtesting | Sechs integrierte A-Aktien-Regeln: T+1-Abrechnung, Kursgrenzen, Preiskäfige, Losgröße, Handelsaussetzung, Anpassung; Provision/Stempelsteuer/Übertragungsgebühr | ✅ | Backtest-Ansicht |
| Multi-Agent-Entscheidungen | Parallele Debatte aus drei Perspektiven (Hausse / Baisse / Risiko) + Aggregation, mit strukturierten Handelsabsichten | ✅ | Entscheidungsmonitor-Ansicht |
| Deterministische Risikokontrolle | Acht Risikogatter, mechanisch durchgesetzt, **nicht umgehbar, nicht abschaltbar** | ✅ | Risikoansicht |
| Paper Trading (simuliertes Trading) | Abgleich von Limit-Orders, T+1-Positionspartitionierung, Kontenbuchkonservation, Eigenkapitalkurve | ✅ | Entscheidungsmonitor-Ansicht |
| Audit der Entscheidungskette | Vier-Elemente-Nachvollziehbarkeit + Tick-für-Tick-Wiedergabe + Export des Audit-Pakets | ✅ | Compliance-Ansicht |
| **Echtzeit-Signale** | **L1-Kauf-/Verkaufspunkte auf Millisekundenebene (Gesamtmarkt mit 500 Symbolen ≤ 50 ms) + L2-KI-Analyse auf Sekundenebene (asynchron) + Anzeige der Datenaktualität** | ✅ | Echtzeitmonitor-Ansicht |
| **Dreischichtiger Kern** | Rust-Orchestrierung / C-ABI-Naht / C++-Numerik, 52 ns FFI-Roundtrip, gemessene numerische Abweichung 0 | ✅ | Kern |
| **Terminal-Qualität der Darstellung** | Dunkler professioneller Terminal-Look, **A-Aktien rot hoch/grün runter**, Tabellenziffern, Diagramm-Farbpaletten-Overrides, doppelt kodierte Signalkarten | ✅ | Global |
| Live-Orderplatzierung | miniQMT- / PTrade-Adapter | ❌ Phase 2 | Nur Trait reserviert |

**Schlüsselwerte**: Kaltstart ≤ 3 s; Paketgröße ≤ 25 MB; Speicher-Spitzenlast ≤ 2 GB; Plattenbelegung ≤ 10 GB; kleinste Kaufgröße 100 Stück; Positionsobergrenze je Einzeltitel 0.20 (harte Obergrenze 0.50).

### Gemessene Beschleunigung des Kernels (2026-11-25, vollständiger Bericht in `docs/research/性能实测报告_20261125.md`)

| Metrik | Messwert |
|---|---|
| Beschleunigung der Rechenebene (C++ vs. Rust) | **4.9% ~ 11.3%** |
| Netto-Overhead des FFI-Zugriffs über Sprachgrenzen hinweg | **2.18 ns/Aufruf** (insgesamt 1.09 μs für 500 Symbole) |
| **Vom Benutzer wahrnehmbarer Gewinn, Echtzeitpfad** | **0.017 ms (0.0002%)** |
| **Vom Benutzer wahrnehmbarer Gewinn, Backtest-Pfad** | **0.025 ms (2.32%)** |
| Break-even-Punkt | Etwa **14,500×** mehr Rechenaufwand nötig, bevor der Kern mit der Upstream-Latenz gleichzieht |

> Numerische Konsistenz: Die maximale Abweichung zwischen den Rust- und C++-Implementierungen beträgt **0.000e+00** (die beiden Ebenen können sich gegenseitig validieren).
> **Fazit: Eine dreischichtige Architektur sollte nicht für „Geschwindigkeit" gebaut werden — sie sollte gebaut werden, um die `unsafe`-Fläche zu minimieren und die ABI portabel zu halten.**

### Latenz des Echtzeitpfads (gemessen, 2026-11-25)

| Stufe | Rust | C++ | Handgeschriebener Assembler | Hinweise |
|---|---|---|---|---|
| Berechnung der Faktoren über den Gesamtmarkt (500 Symbole × 13 Faktoren) | **1,810 μs** | 1,844 μs | — | Rust und C++ gleichwertig |
| Signalentscheidung über den Gesamtmarkt (500 Symbole) | **12 μs** | 6 μs | — | Die absolute Differenz ist vernachlässigbar |
| Risikogatter (einzelner Aufruf) | **0.002 μs** | 0.002 μs | — | Parität |
| z-score-Skalierung (200k Iterationen, dieselbe Aufgabe) | — | **0.54 μs** | 1.13 μs | Assembler ist **0.48× (2× langsamer)** — verworfen |
| Binärgröße | **176 KB** | 281 KB | — | Rust ist 37 % kleiner |
| L1-Signalebene End-to-End (Daten bereits im Cache) | **≤ 50 ms** | Zielwert |
| **Kursabruf (einzeln / Stapel von 20)** | **≈ 5,086 / 4,301 ms** | **Der Engpass liegt upstream und ist nicht komprimierbar** |
| L2-KI-Analyse | 3–10 s | Physische Latenz der LLM-Inferenz |

> Fazit 1: **Der Kern ist rund drei Größenordnungen schneller als die Datenerfassung.** Die Echtzeitfähigkeit ist daher als „Millisekunden-Signale innerhalb der Cache-Frische + KI-Analyse auf Sekundenebene" positioniert, nicht als „End-to-End unter einer Sekunde".
> Fazit 2: **Rust und C++ sind performanzgleich (innerhalb von 2 %)**, und handgeschriebener Assembler erreicht nur **0.48× von `-O3`-C++ (2× langsamer)** — ein Sprachwechsel verschiebt die End-to-End-Latenz lediglich um den Faktor einer Millionstel.
> Vollständige Analyse in `PRD.md` §19.5A; Benchmark-Code in `bench/bench.rs`.

---

## Architektur

```mermaid
graph TB
    subgraph UI["Tauri-Desktop-Shell (React + TypeScript)"]
        U1[Datenansicht]
        U2[Faktoransicht]
        U3[Backtest-Ansicht]
        U4[Entscheidungsmonitor-Ansicht]
        U5[Risikoansicht]
        U6[Compliance-Ansicht]
    end

    subgraph CORE["Rust-Quant-Kern"]
        S1[data<br/>westock-Client + Cache + Snapshot]
        S2[factor<br/>Faktorberechnung + Querschnitt]
        S3[backtest<br/>ereignisgetriebene Engine]
        S4[agent<br/>3 parallele Agenten + Debattenaggregation]
        S5[risk<br/>8 Risikogatter]
        S6[paper<br/>Paper-Abgleich + Kontenbuch]
        S7[audit<br/>Nachvollziehbarkeit der Entscheidungskette + Wiedergabe]
        S8[store<br/>SQLite-Repository-Schicht]
    end

    subgraph EXT["Extern"]
        E1[westock.exe<br/>Marktdaten]
        E2[LLM-Dienst<br/>OpenAI-kompatibel]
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

**Abhängigkeits-Eisengesetze** (Details in `CONTRACT.md` §1.2):

- Nur `risk` darf entscheiden, ob eine Absicht ausführbar ist
- Nur `audit` darf Audit-Protokolle schreiben
- Nur `data` darf `westock` starten
- Nur `agent` darf das LLM aufrufen
- Backtesting und Paper Trading teilen sich eine einzige `execute_fill`

---

## Kernabläufe

### Von den Daten zum Backtest-Bericht

```mermaid
flowchart TD
    A[Backtest-Anfrage senden] --> B[Parameter validieren]
    B -->|ungültig| B1[Fehler zurückgeben<br/>Engine wird nicht betreten]
    B -->|gültig| C[Cache-Abdeckung prüfen]
    C -->|Lücke gefunden| D[Inkrementeller Abruf]
    D -->|fehlgeschlagen| D1[Bruchstelle beibehalten<br/>mit vorhandenen Daten fortfahren]
    D -->|erfolgreich| E[Faktoren berechnen]
    D1 --> E
    E --> F[Querschnittsstandardisierung und -neutralisierung]
    F --> G[Ereignisgetriebene Schleife]
    G --> H{Verkaufssignal?}
    H -->|ja| I{T+1-verkaufbare Menge ausreichend?}
    I -->|nein| I1[Auf den nächsten Handelstag verschieben]
    I -->|ja| J{Bei Obergrenze festverschlossen?}
    J -->|ja| J1[Keine Ausführung<br/>zählt als nicht ausgeführt]
    J -->|nein| K[Ausführung abgleichen und Gebühren berechnen]
    H -->|nein| L{Kaufsignal?}
    L -->|ja| M{Preis innerhalb des Bandes?}
    M -->|nein| M1[Keine Ausführung]
    M -->|ja| N[Ganzes Lot + Kapitalprüfung]
    L -->|nein --> O[Zeitleiste fortschreiben]
    N -->|Kapital unzureichend| N1[Überspringen]
    N -->|bestanden| K
    I1 --> O
    J1 --> O
    M1 --> O
    N1 --> O
    K --> O
    O --> P{Fertig?}
    P -->|nein| G
    P -->|ja| Q[Performance-Metriken]
    Q --> R[Bericht + Tick-für-Tick-Einzelheiten]
```

### Von der Agent-Entscheidung zur simulierten Ausführung

```mermaid
flowchart TD
    A[Entscheidung auslösen] --> B[Kontext aufbauen]
    B --> C[Daten-Snapshot einfrieren<br/>snapshot_id erzeugen]
    C --> D[3 Agenten parallel]
    D --> E1[Hausse]
    D --> E2[Baisse]
    D --> E3[Risikoperspektive]
    E1 --> F[Debattenaggregation]
    E2 --> F
    E3 --> F
    F --> G{Konfidenzdifferenz > 0.3?}
    G -->|ja| G1[Abwarten]
    G -->|nein| H[Handelsabsicht]
    G1 --> I[Absicht validieren]
    H --> I
    I -->|Begründung ohne Metrikverweis| I1[Ablehnen]
    I -->|Faktor nicht registriert| I2[Ablehnen]
    I -->|bestanden| J[Risikogatter]
    I1 --> N[Entscheidungsprotokoll schreiben<br/>Vier-Elemente-Nachvollziehbarkeit]
    I2 --> N
    J --> K{Entscheidung}
    K -->|ablehnen| K1[Risikoereignis protokollieren<br/>Ablehnungsgrund zurückschreiben]
    K -->|kürzen| K2[Werte vor/nach dem Kürzen protokollieren]
    K -->|durchlassen| L[Order erzeugen]
    K1 --> N
    K2 --> L
    L --> M[Paper-Abgleich]
    M --> O[Kontenbuch und Eigenkapital aktualisieren]
    O --> N
    N --> P[Live-Anzeige in der Oberfläche]
```

---

## Sequenzdiagramme

### Vollständige Interaktion einer einzelnen Agent-Entscheidung

```mermaid
sequenceDiagram
    participant UI as Frontend
    participant AG as Agent-Orchestrierung
    participant DS as Datendienst
    participant ST as Audit-Schicht
    participant RG as Risikogatter
    participant PP as Paper Trading
    participant LLM as LLM-Dienst

    UI->>AG: agent.trigger_decision(strategy_id)
    AG->>DS: Kurse + Faktoren + Positionen + Kapital abrufen
    DS-->>AG: Entscheidungskontext
    AG->>ST: create_snapshot(context) → snapshot_id
    ST-->>AG: snapshot_id
    AG->>AG: Kontext einfrieren, prompt_version binden

    par Hause-Agent
        AG->>LLM: Anfrage (Hausse-Prompt + maskierter Kontext)
        LLM-->>AG: Begründung + Konfidenz
    and Baisse-Agent
        AG->>LLM: Anfrage (Baisse-Prompt + maskierter Kontext)
        LLM-->>AG: Begründung + Konfidenz
    and Risiko-Agent
        AG->>LLM: Anfrage (Risiko-Prompt + maskierter Kontext)
        LLM-->>AG: Begründung + Konfidenz
    end

    AG->>AG: Debatte aggregieren (Konfidenzdifferenz > 0.3 → Abwarten)
    AG->>AG: Absicht validieren (Faktor-Whitelist + Metrikverweise)
    AG->>RG: evaluate(intent, account, thresholds)
    RG-->>AG: Pass / Trim / Reject
    AG->>ST: session + traces + intent + Risikokette schreiben
    ST-->>AG: protokolliert
    alt Risiko durchgelassen oder gekürzt
        AG->>PP: Order ausführen
        PP-->>AG: Ausführungsergebnis
        PP->>ST: Order und Ausführung schreiben
    end
    AG-->>UI: DecisionResult
    UI-->>AG: EVENT_*-Stream abonnieren
```

### Backtesting und Paper Trading teilen sich eine Fill-Implementierung

```mermaid
sequenceDiagram
    participant BT as Backtest-Engine
    participant PA as Paper Trading
    participant FX as execute_fill (geteilt)
    participant AC as Account

    BT->>FX: execute_fill(order, bar, account)
    PA->>FX: execute_fill(order, bar, account)
    Note over FX: einzige Implementierung<br/>T+1 + Kursgrenzen + ganzes Lot + Gebühren
    FX->>AC: apply_fill (atomare Transaktion)
    AC-->>FX: Positionen und Kapital aktualisiert
    FX-->>BT: FillOutcome
    FX--->PA: FillOutcome
```

---

## Eingabe-/Ausgabe-Pipeline

```mermaid
flowchart LR
    subgraph IN["Eingabe"]
        I1[Benutzeraktion<br/>Symbolpool / Parameter / Schwellenwerte]
        I2[westock.exe<br/>JSON-Ausgabe]
        I3[LLM-Antwort<br/>JSON]
    end

    subgraph PROC["Verarbeitung"]
        P1[Validierungsschicht]
        P2[Datendienst-Schicht]
        P3[Faktor-Engine]
        P4[Ereignis-Engine]
        P5[Agent-Orchestrierung]
        P6[Risikogatter]
        P7[Abgleich und Kontenbuch]
    end

    subgraph OUT["Artefakte"]
        O1[Kurs-Cache<br/>Parquet]
        O2[Faktorwerte<br/>SQLite]
        O3[Backtest-Bericht<br/>CSV / HTML]
        O4[Handelsabsicht<br/>Entscheidungsprotokoll]
        O5[Orders und Ausführungen]
        O6[Eigenkapitalkurve]
        O7[Audit-Paket<br/>ZIP]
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

| Eingabe | Validierungsschicht | Artefakt | Ziel |
|---|---|---|---|
| Symbolcode | Regex `^(sh\|sz\|bj)\d{6}$` | Symbol-Metadaten | Tabelle `symbols` |
| Name | Länge ≤ 32, eingeschränkter Zeichensatz; bei mehreren Kandidaten wird nie automatisch gewählt | Kandidatenliste | Oberfläche |
| Symbolpool | Index-/Sektorcodes müssen zuerst erfolgreich aufgelöst werden | Bestandteilliste | Tabelle `symbols` |
| Backtest-Parameter | Zeitraum, Startkapital, Faktor-ID-Whitelist | Backtest-Auftrag | `backtest_runs` |
| Risikoschwellen | Zahlenbereich + Prüfung der harten Obergrenze + Ablehnung von „abschaltbar"-Feldern | Schwellenversion | `risk_thresholds` (protokolliert in `audit_log`) |
| Upstream-JSON | serde-Schema-Validierung | Marktdaten | `bars_daily` / Cache-Dateien |
| LLM-Antwort | JSON-Parsing + Faktor-Whitelist + verpflichtende Metrikverweise | Handelsabsicht | `agent_traces` / `trade_intents` |
| Exportpfad | Normalisierung + Prüfung des erlaubten Verzeichnisses | Exportdatei | Vom Benutzer gewähltes Verzeichnis |

---

## Verzeichnisstruktur & Datenmengen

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

**Laufzeit-Datenmengen** (`<user data dir>/QuantAgent/`):

| Pfad | Inhalt | Backup-Stufe |
|---|---|---|
| `cache/` | Kurs- und Faktor-Caches | L2 (rekonstruierbar) |
| `quantagent.db` | Haupt-SQLite-DB (Orders, Ausführungen, Positionen, Entscheidungen) | L0 (kritisch) |
| `snapshots/` | Daten-Snapshots der Entscheidungen | L0 (kritisch) |
| `audit/` | Audit-Archive | L0 (kritisch) |
| `logs/` | Rolierende Logs (90 Tage) | L3 (rekonstruierbar) |
| `config/` | Strategie-Konfiguration und Prompt-Versionen | L1 (wichtig) |

> Der LLM-API-Schlüssel wird im Windows Credential Manager gespeichert und berührt niemals die Festplatte.

---

## Häufige Befehle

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

> Strategie-IDs: `ma-cross` / `turtle` / `granville` / `darvas` / `elder-dual` / `canslim-tech` / `all`.
> Stille Gründe werden nach der Vergleichstabelle nach Kategorie ausgegeben (unzureichende Daten / Bedingung nicht erfüllt / durch Risikokontrolle blockiert) — niemals geraten.

> **Der erste zeiträumliche Abruf ist langsam**: Die Upstream-Schnittstelle hat pro Aufruf einen festen Overhead von 20–55 s (gemessen, weitgehend unabhängig vom Datenvolumen). Backtest/Sync lädt in 180-Tage-Segmenten, speichert jedes Segment beim Eintreffen und überspringt bereits vom Cache abgedeckte Segmente — **der erste Durchlauf dauert etwa 1–3 Minuten, während Wiederholungen nur Lücken schließen und meist in Sekunden fertig sind**. Scheitert der Upstream vorübergehend, bleiben die bereits gespeicherten Segmente erhalten, sodass ein erneuter Durchlauf dort fortsetzt, wo er abgebrochen wurde.

## Build & Paketierung

Der numerische C++-Kernel wird unter Windows über die vollständige MSVC-Toolchain gebaut, daher muss die MSVC-Umgebung zuerst initialisiert werden (führen Sie die Kombination `vcvars64.bat && cargo ...` in einem normalen Terminal aus):

```bat
cd /d <project root>
call "<VS install dir>\VC\Auxiliary\Build\vcvars64.bat"
cargo test
cargo build -p quantagent-cli
npx tauri build
```

Artefakte:

- CLI: `target/debug/quantagent.exe` (oder `target/release/` mit `--release`)
- Desktop-Installationsprogramme: `src-tauri/target/release/bundle/msi/*.msi` und `src-tauri/target/release/bundle/nsis/*-setup.exe`
- Der erste Packaging-Lauf lädt die WiX-/NSIS-Toolchains herunter und benötigt Internetzugang

Größe des Installationsprogramms und Startzeit (gemessen bei v0.1.0):

| Metrik | Wert |
|---|---|
| NSIS-Installationsprogramm | 2.87 MiB |
| MSI-Installationsprogramm | 4.02 MiB |
| Portable ausführbare Datei | 10.70 MiB |
| Natives Hauptfenster erscheint | 48 ~ 157 ms |
| Frontend-Laden abgeschlossen | ≈ 9.2 s (einschließlich erstmaliger WebView2-Initialisierung und Laden der Backend-Daten) |

Startzeitmessung reproduzieren: `powershell -ExecutionPolicy Bypass -File scripts\measure_startup.ps1`

Icons werden von `python scripts/make_icon.py` erzeugt (1024×1024-Master) und anschließend auf alle Größen expandiert via `npx tauri icon build/icon-src.png -o src-tauri/icons`.

---

## Konfiguration

| Schlüssel | Standard | Beschreibung |
|---|---|---|
| `data.concurrency` | 4 | Parallelität der Datenerhebung (max. 8) |
| `data.timeout_ms` | 30000 | Timeout für Upstream-Aufrufe |
| `agent.endpoint` | *noch auszufüllen* | OpenAI-kompatible Endpunkt-URL |
| `agent.model` | *noch auszufüllen* | Modellname |
| `agent.temperature` | 0.2 | Niedrige Temperatur für Stabilität |
| `agent.timeout_ms` | 40000 | Timeout pro Agent |
| `agent.max_tokens` | 2000 | Maximale Anzahl Token pro Antwort |
| `risk.single_position_max` | 0.20 | Positionsobergrenze je Einzeltitel (harte Obergrenze 0.50) |
| `risk.total_position_max` | 0.80 | Obergrenze der Gesamtposition pro Tag |
| `risk.max_trades_per_day` | 20 | Maximale Anzahl Trades pro Tag |
| `risk.max_amount_per_order` | 50000 | Maximalbetrag pro Order (CNY) |
| `backtest.initial_cash` | 1000000 | Startkapital |
| `audit.retention_days` | 1095 | Aufbewahrungsdauer des Audits in Tagen |

> Die einzige Quelle der Wahrheit für die Parameter ist `PRD.md` §19.12.

---

## Fehlerbehebung

| Symptom | Diagnose-Reihenfolge | Ursache | Maßnahme |
|---|---|---|---|
| **Langer Start oder weißer Bildschirm** | ① `logs/` auf `EV_DATA_FETCH_*` prüfen ② Prüfen, ob der Prozess beim Indizieren des Caches hängt ③ Speicherverbrauch prüfen | Zu großer Cache-Index / fehlendes WebView2 | `cache/` leeren und Index neu aufbauen; bestätigen, dass die WebView2 Runtime installiert ist |
| **Datenabruf schlägt fehl** | ① Fehlercode lesen ② `UPSTREAM_TIMEOUT` → Parallelität senken ③ `UPSTREAM_SCHEMA` → Beispiel behalten und Upstream-Felder vergleichen ④ `UPSTREAM_RATE_LIMIT` → 30 s warten | Upstream-Timeout / Schnittstellenänderung / Rate-Limit | `data.concurrency` senken; bei Schema-Fehlern ein Beispiel erfassen und `EV_DATA_FETCH_FAIL` melden |
| **Backtest-Ergebnis weicht vom letzten Lauf ab** | ① Mit identischen Parametern erneut ausführen ② Prüfen, ob `EV_BACKTEST_NONDET` ausgelöst wurde ③ Nicht-deterministische Quellen suchen | Zufalls-Seed nicht fixiert / Zeit nicht eingefroren | `CONTRACT.md` §13 CT-10 prüfen; Zufall muss einen festen Seed verwenden |
| **Agent erzeugt keine Absicht** | ① Warnungen von `agent.list_sessions` lesen ② `truncated` in den Traces prüfen ③ `INTENT_INVALID_REASONING` zählen | Begründung ohne Metrikverweise / abgeschnittene Antwort / zu große Hausse-Baisse-Differenz | Prüfen, ob der Prompt Faktor-Referenzen verlangt; falls nötig `agent.max_tokens` senken (Konflikte vermeiden) oder auf die schnelle Einzel-Agent-Bewertung wechseln |
| **Risikogatter blockiert fälschlich** | ① Regel aus `risk.list_events` lesen ② Werte vor und nach dem Kürzen vergleichen ③ Schwellenversion bestätigen | Schwelle zu eng / Schwelle wurde geändert | Aktuelle Schwellenversion vor der Anpassung bestätigen; historische Entscheidungen behalten ihren ursprünglichen Schwellen-Snapshot |
| **Paper-Kontenbuch geht nicht auf** | ① `EV_FILL`-Events lesen ② Positionen bei V-1 prüfen ③ Kapital bei V-2 prüfen | Nicht-atomare Transaktion / Absturz mitten im Vorgang | Mit `paper.reset_account` zurücksetzen und erneut ausführen (erfordert eine zweite Bestätigung) |
| **Audit-Kette lässt ein Element aus** | ① `audit.get_health` lesen ② Fehlenden Feldtyp bestimmen ③ Nach `EV_AUDIT_WRITE_FAIL` suchen | Abgelaufener Snapshot / nicht archivierte Begründung / Audit-Schreibfehler | Audit-Schreibfehler brechen die Entscheidung ab (F-3); „Entscheidung ist erfolgt, aber nichts wurde protokolliert" darf niemals auftreten |
| **exe größer als 25 MB** | ① `cargo build --release` ausführen und das Artefakt prüfen ② Frontend-Abhängigkeiten prüfen ③ Bildressourcen prüfen | Abhängigkeiten nicht bereinigt / Ressourcen nicht komprimiert | Ungenutzte Frontend-Abhängigkeiten entfernen, Bilder in SVG umwandeln |
| **Chinesischer Text wird als Müllzeichen dargestellt** | ① Dateikodierung prüfen ② Exportierte CSV prüfen | Kodierung stimmt nicht überein | CSV verwendet UTF-8 mit BOM |

**Eisengesetz der Diagnose**: Erst klassifizieren, dann handeln. Die Diagnose-Reihenfolge in jeder Zeile oben *ist* die Reihenfolge zur Schadensbegrenzung — überspringen Sie keine Schritte und beginnen Sie nicht mit dem Tuning von Parametern.

---

## Dokumentationsübersicht

| Dokument | Inhalt | Wann zu lesen |
|---|---|---|
| `docs/PRD.md` | Produkth Anforderungen + technisches Design (Kapitel 1–16 Produkt, 17–26 Technik) | Um zu verstehen, was gebaut wird und wie |
| `docs/技术方案.md` | Eingefrorene Spiegelung des technischen Designs | Nachvollziehbarkeit historischer Reviews (PRD ist maßgeblich) |
| `docs/实施计划.md` | Meilensteine, Aufgabentabelle, Abhängigkeitsprüfungstabelle, Gates | Planung und Ausführung |
| `docs/API.md` | IPC-Befehlsverträge, Fehlercode-Verzeichnis, Berechtigungspunkte, Event-Streams | Frontend/Backend-Integration |
| `docs/CONTRACT.md` | Abhängigkeits-Eisengesetze, Zustandsautomaten, fail-closed-Regeln, Invarianten, Testverträge | **Vor dem Schreiben von Code zwingend zu lesen** |
| `docs/research/竞品分析与合规调研底稿.md` | Rohes Wettbewerbs- und Compliance-Research (mit Quell-URLs) | Prüfen der Grundlage von `PRD.md` §1.3 und §16.5 |
| `docs/research/性能实测报告_20261125.md` | **Vollständiger Performance-Bericht des Kernels** (Rechenebene / FFI / End-to-End) | Prüfen der realen Zahlen zum „wie viel schneller" |
| `docs/design/视觉设计规范.md` | **Visuelle Spezifikation für Finanzterminals** (Palette / Typografie / Diagramme / Komponenten / Barrierefreiheit) | Bei der Umsetzung des Frontends |
| `docs/research/WindowsSDK缺失诊断报告.md` | **Windows-SDK-Diagnosebericht** (Fazit: installiert, nicht fehlend) | Bei der Fehlersuche in der Toolchain |
| `docs/research/实施交付报告_20261201.md` | **Lieferbericht** (M0~M2 + M4 Risiko, 91 Tests grün) | Verständnis des gelieferten Umfangs und bekannter Fehler |
| `docs/research/实施交付报告_M3-M6_20261201.md` | **Lieferbericht M3~M6** (Schlüssel-Haupt-/Backup-Notfallschutz + sechs Ansichten + Audit, 167 Tests grün) | Verständnis des Umfangs und der Grenzen dieser Runde |
| `docs/research/测试报告.md` | **Testbericht — aktuelle Referenz** (167 Tests grün / End-to-End-Lauf der sechs Strategien / Upstream-Latenzmessungen / bekannte Grenzen) | Aktuelle Testzahlen und die neuesten Validierungsergebnisse prüfen |
| `prompts/` | Cursor-Prompt-Satz (stufenweise, eigenständig kopierbar) | Bei der Umsetzung mit Cursor |
| `.cursor/rules/` | Cursor-Dauerregeln (gemeinsame Randbedingungen) | Regeln gelten automatisch mit dem Code |
| `bench/` | Performance-Benchmarks des Kernels (Rust / C++ / Assembler, reproduzierbar) | Prüfen der Zahlen in `PRD.md` §18.2 und §19.5A |
| `bench/suite/` | **Vollständige Benchmark-Suite** (suite / e2e / ffi_precise) | Reproduktion von `docs/research/性能实测报告_20261125.md` |
| `.cursor/rules/25-financial-visual.mdc` | Verbindende Regeln für die Finanzvisualisierung | Werden automatisch angewendet, wenn das Frontend angefasst wird |
| `bench/mixed/` | **Dreischichtiger Prototyp** (C-ABI-Grenze + C++-Numerik + C-Hot-Path + Rust-Orchestrierung) | Prüfen des Schichten-Designs und des FFI-Overheads in `PRD.md` §18.2 |
| `scripts/check_docs_consistency.py` | Konsistenzprüfer der Dokumentation (fünf Ebenen: Referenzen / Semantik / Zahlen / eindeutige Nummerierung / Nachvollziehbarkeit) | Einmal nach dem Bearbeiten der Dokumentation ausführen |
| `scripts/audit_docs.py` | **Vollständiges Dokumentations-Audit** (Anzahl-Parität / Prompt-Referenzen / AC-Abdeckung / Regelkonsistenz / verbotene Wörter / strukturelle Vollständigkeit) | Einmal vor der Auslieferung ausführen |
| `scripts/check_i18n_readme.py` | **i18n-README-Konsistenzprüfer** (Links / Struktur / Zahlen / Symbole über alle zehn Sprachversionen) | Nach jeder Änderung an einer `README.*.md` ausführen |

> **Aktuelle Referenz: 167 Tests grün.** Die beiden Lieferberichte oben sind historische Momentaufnahmen früherer Meilensteine (91 Tests für M0~M2+M4, 167 für M3~M6) — `docs/research/测试报告.md` ist der maßgebliche Testbericht.

---

## Aktueller Stand

**v1.0 ist implementiert und lauffähig**: Dokumentationsbestand, Code, Tests und Desktop-Shell sind durchgängig vollständig.

| Bereich | Status |
|---|---|
| Anforderungsdefinition | ✅ Vollständig (inkl. Wettbewerbsanalyse und Compliance-Research) |
| Technisches Design | ✅ Vollständig |
| Umsetzungsplan | ✅ Vollständig (133 Personentage / 8 Meilensteine / 61 Aufgaben + 3 Inkrementpakete) |
| API- und Engineering-Verträge | ✅ Vollständig |
| Cursor-Prompt-Satz | ✅ Vollständig (20 gestufte Prompts + 5 Dauerregeln) |
| Konsistenzprüfung der Dokumentation | ✅ Alle fünf Ebenen bestanden (L1 Referenzen / L2 Semantik / L3 Zahlen / L4 eindeutige Nummerierung / L5 Nachvollziehbarkeit) |
| Vollständiges Dokumentations-Audit | ✅ Bestanden (`scripts/audit_docs.py`, sechs Audit-Kategorien) |
| Rust-Toolchain | ✅ rustc 1.100.0 installiert (lokal funktionsfähig verifiziert) |
| Performance-Benchmarks | ✅ Gemessen (`bench/`, Vergleich Rust/C++/Assembler, 2026-11-25) |
| Dreischichtiger Prototyp | ✅ Lauffähig (`bench/mixed/`, Validierung der gesamten Kette + FFI-Overhead 52 ns) |
| Code-Implementierung | ✅ M0 ~ M6 umgesetzt + M7-Inkrementpaket der vier Schulen |
| Tests | ✅ 167 Tests grün (Unit 139 / Determinismus 8 / FFI 3 / Echtdaten 3 / M7 Risiko 6 / M7 Strategien 8) |
| Desktop | ✅ Tauri 2 + React baut, exe ≈ 15 MB, Startfähigkeit verifiziert |
| Strategiebibliothek | ✅ Sechs Strategien (MA-Cross / Turtle / Granville / Darvas / Elder-Dual-Filter-Näherung / CANSLIM-Technik-Teilmenge) |
| Risikokontrolle | ✅ Acht Gatter (inkl. Elder 2 % Einzeltrade-Risiko und 6 % monatlicher Circuit Breaker), fail-closed |
| Datenabruf | ✅ Zeiträume unterstützt (`--start/--end`), Langfrist-Strategien nutzbar |

### Bekannte Einschränkungen

1. **Live-Trading ist nicht implementiert**: P0 endet beim Paper Trading; das `Broker`-Trait definiert nur die Schnittstelle (`PRD.md` §7.7).
2. **Keine Intraday-Planung**: Entscheidungsauslöser sind manuell und erfolgen nach Börsenschluss; die Intraday-Planung gehört zu P1.
3. **Einzelne Datenquelle**: Wenn `westock` allein nicht ausreichend abdeckt, das M3.5-Inkrementpaket aktivieren (Adapter für eine zweite Datenquelle).
4. **Paper Trading nutzt ein lokales Kontenbuch**: Wenn es neben der integrierten Paper-Trading-Schnittstelle von `westock` existiert, ist das lokale Kontenbuch maßgeblich.
5. **LLM-Kosten sind nicht quantifiziert**: Die Kosten pro Runde der drei parallelen Agenten müssen nach der Messung in M3 zur Entscheidungstabelle ergänzt werden.
6. **Lizenzierung der Datenquelle muss geprüft werden**: Vor P1 bestätigen, ob die `westock`-Daten von einem lizenzierten Börsen-Marktdatenanbieter stammen (`PRD.md` §16.5 CP-5).
7. **Compliance-Unterlagen ausstehend**: Die für die Sorgfaltspflichtprüfung des Brokers erforderliche Selbstbeschreibung der Software und der Export des Compliance-Berichts werden in P0 gebaut (P1-Eintrittsbedingung, siehe FR-8.5).
8. **Latenzuntergrenze von 4–5 s bei Daten**: Die Upstream-Kursschnittstelle hat eine gemessene Medianlatenz von ~5 s und keinen Push-Kanal, daher ist die End-to-End-Latenz in Echtzeitszenarien durch das Abfrageintervall begrenzt (standardmäßig 30 s). Latenzen unter einer Sekunde erfordern einen Level-2-Marktdatendienst, was für eine Desktop-Architektur auf einer einzelnen Maschine außerhalb des Umfangs liegt.
9. **Keine Tick-Level-Daten**: Die feinste Upstream-Auflösung sind 1-Minuten-Intraday-Balken, daher sind Tick-Level-Signalentscheidungen unmöglich.

---

## Haftungsausschluss

Diese Software ist ein persönliches Werkzeug für quantitative Forschung und Paper Trading. **Sie stellt keine Investmentberatung dar und verspricht keine Renditen.** Alle Backtest-Ergebnisse sind Simulationen auf Basis historischer Daten und stellen keine zukünftige Wertentwicklung dar. Live-Trading birgt Risiken, und programmatischer Handel muss die geltenden regulatorischen Anforderungen einhalten. Benutzer müssen selbst entscheiden und tragen alle Folgen. Investitionen bergen Risiken; entscheiden Sie mit Vorsicht.
