# QuantAgent — Terminal de trading quantitativo

[![CI](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml/badge.svg)](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Michael522020/quantagent.svg)](https://github.com/Michael522020/quantagent/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/tauri-2-blue.svg)](https://tauri.app/)
[![Windows](https://img.shields.io/badge/platform-Windows%2010%2F11-lightgrey.svg)](https://github.com/Michael522020/quantagent/releases/latest)

> **Uma ferramenta de Agent para desktop Windows para trading quantitativo em ações A de Xangai/Shenzhen**: recolha local de dados → pesquisa de fatores → backtesting orientado a eventos → decisões multi-Agent → controlo de risco determinístico → trading simulado → reprodução da auditoria de toda a cadeia de decisões, tudo empacotado num único executável.

<div align="center">

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · **[Português](README.pt.md)** · [العربية](README.ar.md)

</div>


| Item | Valor |
|---|---|
| Versão do documento | v1.0 |
| Plataforma | Windows 10 / 11 x64 |
| Stack tecnológico | Núcleo em Rust + shell de desktop Tauri 2 + frontend React/TypeScript + SQLite |
| Fonte de dados | CLI `westock` (interface de cotações Tencent), distribuída com o pacote |
| Âmbito da fase 1 | Pesquisa + backtesting + trading simulado (interface de trading real reservada, não implementada) |
| Licença | MIT |

---

## Download e Instalação

Aceda à **[página de Releases](https://github.com/Michael522020/quantagent/releases)** e descarregue a v0.1.0:

| Instalador | Tamanho | Notas |
|---|---|---|
| `QuantAgent-0.1.0-x64-setup.exe` | 2.87 MiB | Recomendado. Assistente NSIS, com escolha entre chinês e inglês, não requer direitos de administrador |
| `QuantAgent-0.1.0-x64_zh-CN.msi` | 4.02 MiB | Assistente standard do Windows Installer (chinês simplificado) |

Ambos os instaladores oferecem funcionalidades idênticas — escolha qualquer um. O Windows 11 inclui o runtime WebView2, pelo que não é necessária a instalação de runtimes adicionais.

> Os instaladores não têm assinatura de código. O SmartScreen pode avisar sobre um "editor desconhecido" na primeira execução — escolha **Mais informações → Executar mesmo assim**.

---

## Matriz de Capacidades

| Capacidade | Descrição | Fase 1 | Onde |
|---|---|---|---|
| Recolha de dados de todo o mercado | Universo de 5,581 listagens de ações A, barras diárias e por minuto, três demonstrações financeiras, fluxo de capital, setores, calendário de negociação | ✅ | Vista de dados |
| Pesquisa de fatores | 9 famílias de indicadores técnicos + 4 famílias de fundamental + **fatores de sentimento (classificações de analistas / divulgações / intensidade noticiosa)** + padronização z-score + neutralização pela capitalização de mercado | ✅ | Vista de fatores |
| Backtesting orientado a eventos | Seis regras de ações A integradas: liquidação T+1, limites de preço, gaiolas de preço, lote mínimo de ordem, suspensão, ajuste; comissão/imposto de selo/taxa de transferência | ✅ | Vista de backtest |
| Decisões multi-Agent | Debate paralelo de três perspetivas — otimista / pessimista / risco — + agregação, emitindo intenções de trade estruturadas | ✅ | Vista de monitorização de decisões |
| Controlo de risco determinístico | Oito barreiras de risco, aplicadas mecanicamente, **não contornáveis, não desligáveis** | ✅ | Vista de risco |
| Trading simulado | Correspondência de ordens a preço limite, particionamento de posições T+1, conservação do livro-razão, curva de capital | ✅ | Vista de monitorização de decisões |
| Auditoria da cadeia de decisões | Rastreabilidade de quatro elementos + reprodução tick a tick + exportação do pacote de auditoria | ✅ | Vista de conformidade |
| **Sinais em tempo real** | **Pontos de compra/venda de nível L1 em milissegundos (todo o mercado de 500 símbolos ≤ 50 ms) + análise de IA de nível L2 ao nível do segundo (assíncrona) + exibição da frescura dos dados** | ✅ | Vista de monitorização em tempo real |
| **Núcleo trilíngue** | Orquestração em Rust / costura C ABI / numerics em C++, 52 ns de ida e volta da FFI, desvio numérico medido de 0 | ✅ | Núcleo |
| **Visual de terminal financeiro** | Estilo de terminal profissional escuro, **vermelho a subir/verde a descer das ações A**, algarismos tabulares, sobreposição da paleta de gráficos, cartões de sinal com dupla codificação | ✅ | Global |
| Envio de ordens reais | Adaptadores miniQMT / PTrade | ❌ Fase 2 | Apenas trait reservado |

**Alvos-chave**: arranque a frio ≤ 3 s; tamanho empacotado ≤ 25 MB; memória pico ≤ 2 GB; uso de disco ≤ 10 GB; tamanho mínimo de compra 100 ações; limite de posição por símbolo 0.20 (teto rígido 0.50).

### Aceleração medida do núcleo (2026-11-25, relatório completo em `docs/research/性能实测报告_20261125.md`)

| Métrica | Medido |
|---|---|
| Aceleração da camada de computação (C++ vs Rust) | **4.9% ~ 11.3%** |
| Sobrecusto líquido da FFI entre linguagens | **2.18 ns/chamada** (1.09 μs no total para 500 símbolos) |
| **Ganho percetível pelo utilizador, caminho em tempo real** | **0.017 ms (0.0002%)** |
| **Ganho percetível pelo utilizador, caminho de backtest** | **0.025 ms (2.32%)** |
| Ponto de equilíbrio | É preciso cerca de **14,500×** mais computação para o núcleo rivalizar a latência a montante |

> Consistência numérica: o desvio máximo entre as implementações em Rust e C++ é **0.000e+00** (as duas camadas podem validar-se mutuamente).
> **Conclusão: uma arquitetura de três camadas não deve ser construída pela "rapidez" — deve ser construída para minimizar a superfície de `unsafe` e manter a ABI portátil.**

### Latência do caminho em tempo real (medida, 2026-11-25)

| Etapa | Rust | C++ | Assembly escrito à mão | Notas |
|---|---|---|---|---|
| Cálculo de fatores de todo o mercado (500 símbolos × 13 fatores) | **1,810 μs** | 1,844 μs | — | Rust e C++ equivalentes |
| Decisão de sinais de todo o mercado (500 símbolos) | **12 μs** | 6 μs | — | A diferença absoluta é negligível |
| Barreira de risco (uma chamada) | **0.002 μs** | 0.002 μs | — | Paridade |
| Escala z-score (200k iterações, a mesma tarefa) | — | **0.54 μs** | 1.13 μs | A assembly é **0.48× (2× mais lenta)** — rejeitada |
| Tamanho do binário | **176 KB** | 281 KB | — | O Rust é 37% menor |
| Camada de sinal L1 ponta a ponta (dados já em cache) | **≤ 50 ms** | Valor-alvo |
| **Obtenção de cotações (individual / lote de 20)** | **≈ 5,086 / 4,301 ms** | **O gargalo está a montante, não é comprimível** |
| Análise de IA de nível L2 | 3–10 s | Latência física da inferência LLM |

> Conclusão 1: **o núcleo é aproximadamente três ordens de grandeza mais rápido do que a aquisição de dados.** Por isso, a capacidade em tempo real está posicionada como "sinais em milissegundos dentro da frescura da cache + análise de IA ao nível do segundo", e não como "ponta a ponta abaixo do segundo".
> Conclusão 2: **Rust e C++ são equivalentes em desempenho (dentro de 2%)**, e a assembly escrita à mão apenas atinge **0.48× do C++ com `-O3` (2× mais lenta)** — trocar de linguagem altera a latência ponta a ponta num fator de um milionésimo.
> Análise completa em `PRD.md` §19.5A; código de benchmark em `bench/bench.rs`.

---

## Arquitetura

```mermaid
graph TB
    subgraph UI["Invólucro de desktop Tauri (React + TypeScript)"]
        U1[Vista de dados]
        U2[Vista de fatores]
        U3[Vista de backtest]
        U4[Vista de monitorização de decisões]
        U5[Vista de risco]
        U6[Vista de conformidade]
    end

    subgraph CORE["Núcleo quantitativo em Rust"]
        S1[data<br/>cliente westock + cache + snapshot]
        S2[factor<br/>cálculo de fatores + corte transversal]
        S3[backtest<br/>motor orientado a eventos]
        S4[agent<br/>3 Agents paralelos + agregação do debate]
        S5[risk<br/>8 barreiras de controlo de risco]
        S6[paper<br/>correspondência de ordens simulada + livro-razão]
        S7[audit<br/>rastreabilidade da cadeia de decisões + reprodução]
        S8[store<br/>camada de repositório SQLite]
    end

    subgraph EXT["Externo"]
        E1[westock.exe<br/>dados de mercado]
        E2[Serviço LLM<br/>compatível com OpenAI]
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

**Regras de ferro das dependências** (detalhes em `CONTRACT.md` §1.2):

- Só `risk` pode decidir se uma intenção é executável
- Só `audit` pode escrever registos de auditoria
- Só `data` pode spawnar `westock`
- Só `agent` pode chamar o LLM
- O backtesting e o trading simulado partilham um único `execute_fill`

---

## Fluxos Principais

### Dos dados ao relatório de backtest

```mermaid
flowchart TD
    A[Submeter pedido de backtest] --> B[Validar parâmetros]
    B -->|inválido| B1[Devolver erro<br/>não entra no motor]
    B -->|válido| C[Verificar cobertura da cache]
    C -->|lacuna encontrada| D[Obtenção incremental]
    D -->|falhou| D1[Manter o ponto de rutura<br/>continuar com os dados existentes]
    D -->|bem-sucedida| E[Calcular fatores]
    D1 --> E
    E --> F[Padronização e neutralização transversais]
    F --> G[Ciclo orientado a eventos]
    G --> H{Sinal de venda?}
    H -->|sim| I{Quantidade vendível em T+1 suficiente?}
    I -->|não| I1[Adiar para o dia de negociação seguinte]
    I -->|sim| J{Bloqueado no limite superior de preço?}
    J -->|sim| J1[Sem execução<br/>contada como não executada]
    J -->|não| K[Executar a correspondência e cobrar comissões]
    H -->|não| L{Sinal de compra?}
    L -->|sim| M{Preço dentro da faixa?}
    M -->|não| M1[Sem execução]
    M -->|sim| N[Lote inteiro + verificação de fundos]
    L -->|não --> O[Avançar a linha temporal]
    N -->|fundos insuficientes| N1[Ignorar]
    N -->|aprovado| K
    I1 --> O
    J1 --> O
    M1 --> O
    N1 --> O
    K --> O
    O --> P{Terminado?}
    P -->|não| G
    P -->|sim| Q[Métricas de desempenho]
    Q --> R[Relatório + detalhe tick a tick]
```

### Da decisão do Agent à execução simulada

```mermaid
flowchart TD
    A[Disparar decisão] --> B[Construir o contexto]
    B --> C[Fixar o snapshot de dados<br/>gerar snapshot_id]
    C --> D[3 Agents em paralelo]
    D --> E1[Otimista]
    D --> E2[Pessimista]
    D --> E3[Perspetiva de risco]
    E1 --> F[Agregação do debate]
    E2 --> F
    E3 --> F
    F --> G{Diferença de confiança > 0.3?}
    G -->|sim| G1[Intenção de espera]
    G -->|não| H[Intenção de trade]
    G1 --> I[Validação da intenção]
    H --> I
    I -->|o raciocínio não tem referência a métricas| I1[Rejeitar]
    I -->|fator não registado| I2[Rejeitar]
    I -->|aprovado| J[Barreiras de risco]
    I1 --> N[Escrever o registo de decisão<br/>rastreabilidade de quatro elementos]
    I2 --> N
    J --> K{Veredicto}
    K -->|rejeitar| K1[Registar evento de risco<br/>escrever o motivo da rejeição]
    K -->|reduzir| K2[Registar os valores antes/depois]
    K -->|aprovar| L[Gerar ordem]
    K1 --> N
    K2 --> L
    L --> M[Correspondência simulada]
    M --> O[Atualizar o livro-razão e o capital]
    O --> N
    N --> P[Exibição na interface em tempo real]
```

---

## Diagramas de Sequência

### Interação completa de uma única decisão de um Agent

```mermaid
sequenceDiagram
    participant UI as Interface
    participant AG as Orquestração de Agents
    participant DS as Serviço de dados
    participant ST as Camada de auditoria
    participant RG as Barreiras de risco
    participant PP as Trading simulado
    participant LLM as Serviço LLM

    UI->>AG: agent.trigger_decision(strategy_id)
    AG->>DS: obter cotações + fatores + posições + caixa
    DS-->>AG: contexto de decisão
    AG->>ST: create_snapshot(contexto) → snapshot_id
    ST-->>AG: snapshot_id
    AG->>AG: fixar o contexto, associar prompt_version

    par Agent otimista
        AG->>LLM: pedido (prompt otimista + contexto redigido)
        LLM-->>AG: raciocínio + confiança
    and Agent pessimista
        AG->>LLM: pedido (prompt pessimista + contexto redigido)
        LLM-->>AG: raciocínio + confiança
    and Agent de risco
        AG->>LLM: pedido (prompt de risco + contexto redigido)
        LLM-->>AG: raciocínio + confiança
    end

    AG->>AG: agregar o debate (diferença de confiança > 0.3 → espera)
    AG->>AG: validar a intenção (lista branca de fatores + referências a métricas)
    AG->>RG: evaluate(intent, account, thresholds)
    RG-->>AG: Pass / Trim / Reject
    AG->>ST: escrever session + traces + intent + cadeia de risco
    ST-->>AG: registado
    alt risco aprovado ou reduzido
        AG->>PP: executar a ordem
        PP-->>AG: resultado da execução
        PP->>ST: escrever a ordem e a execução
    end
    AG-->>UI: DecisionResult
    UI-->>AG: subscrever o fluxo EVENT_*
```

### Backtesting e trading simulado partilham uma única implementação de execução

```mermaid
sequenceDiagram
    participant BT as Motor de backtest
    participant PA as Trading simulado
    participant FX as execute_fill (partilhado)
    participant AC as Account

    BT->>FX: execute_fill(order, bar, account)
    PA->>FX: execute_fill(order, bar, account)
    Note over FX: implementação única<br/>T+1 + limites de preço + lote inteiro + comissões
    FX->>AC: apply_fill (transação atómica)
    AC-->>FX: posições e caixa atualizados
    FX-->>BT: FillOutcome
    FX--->PA: FillOutcome
```

---

## Pipeline de Entrada / Saída

```mermaid
flowchart LR
    subgraph IN["Entrada"]
        I1[Ação do utilizador<br/>pool de símbolos / parâmetros / limiares]
        I2[westock.exe<br/>saída JSON]
        I3[Resposta do LLM<br/>JSON]
    end

    subgraph PROC["Processamento"]
        P1[Camada de validação]
        P2[Camada de serviço de dados]
        P3[Motor de fatores]
        P4[Motor de eventos]
        P5[Orquestração de Agents]
        P6[Barreiras de risco]
        P7[Correspondência e livro-razão]
    end

    subgraph OUT["Artefactos"]
        O1[Cache de cotações<br/>Parquet]
        O2[Valores dos fatores<br/>SQLite]
        O3[Relatório de backtest<br/>CSV / HTML]
        O4[Intenção de trade<br/>registo de decisão]
        O5[Ordens e execuções]
        O6[Curva de capital]
        O7[Pacote de auditoria<br/>ZIP]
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

| Entrada | Camada de validação | Artefacto | Destino |
|---|---|---|---|
| Código do símbolo | Expressão regular `^(sh\|sz\|bj)\d{6}$` | Metadados do símbolo | Tabela `symbols` |
| Nome | Comprimento ≤ 32, conjunto de caracteres restrito; nunca escolhe automaticamente entre vários candidatos | Lista de candidatos | Interface |
| Pool de símbolos | Os códigos de índice/setor têm de ser resolvidos com sucesso primeiro | Lista de componentes | Tabela `symbols` |
| Parâmetros de backtest | Intervalo de datas, capital inicial, lista branca de IDs de fatores | Tarefa de backtest | `backtest_runs` |
| Limiares de risco | Intervalo numérico + verificação do teto rígido + rejeição de campos de "desativação" | Versão dos limiares | `risk_thresholds` (rastreado em `audit_log`) |
| JSON a montante | Validação de esquema serde | Dados de mercado | `bars_daily` / ficheiros de cache |
| Resposta do LLM | Parsing de JSON + lista branca de fatores + referências a métricas obrigatórias | Intenção de trade | `agent_traces` / `trade_intents` |
| Caminho de exportação | Normalização + verificação do diretório da lista de permissões | Ficheiro exportado | Diretório escolhido pelo utilizador |

---

## Estrutura de Diretórios e Volumes de Dados

```text
QuantAgent/
├─ crates/
│  ├─ core/          # Núcleo quantitativo em Rust
│  │  └─ src/{data,factor,backtest,agent,risk,paper,audit,store,ipc}/
│  ├─ ui/            # Frontend Tauri (React + TypeScript)
│  └─ cli/           # Ferramenta de linha de comandos (backtests em lote, sincronização de dados)
├─ docs/             # Conjunto de documentação
├─ prompts/          # Conjunto de prompts do Cursor
├─ .cursor/rules/    # Ficheiros de regras do Cursor
├─ scripts/          # Scripts de validação e empacotamento
└─ README.md
```

**Volumes de dados em tempo de execução** (`<user data dir>/QuantAgent/`):

| Caminho | Conteúdo | Nível de cópia de segurança |
|---|---|---|
| `cache/` | Caches de cotações e de fatores | L2 (reconstruível) |
| `quantagent.db` | Base de dados SQLite principal (ordens, execuções, posições, decisões) | L0 (crítico) |
| `snapshots/` | Snapshots de dados de decisão | L0 (crítico) |
| `audit/` | Arquivos de auditoria | L0 (crítico) |
| `logs/` | Registos rotativos (90 dias) | L3 (reconstruível) |
| `config/` | Configuração de estratégias e versões de prompts | L1 (importante) |

> A chave da API do LLM é guardada no Gestor de Credenciais do Windows e nunca toca o disco.

---

## Comandos Comuns

```bash
# Sincronização de dados (suporta intervalos de datas, por omissão os últimos 3 anos; as
# obtenções por intervalo suportam estratégias do tipo MA200 / máximo de 52 semanas)
quantagent sync sh600519 sz000651
quantagent sync sh600519 --start 2024-01-01 --end 2026-12-02

# Backtest de uma única estratégia (o 5.º argumento é o limite de montante por ordem; as
# ações de preço elevado precisam de um valor maior porque um lote custa mais)
quantagent backtest sh600519 2025-06-01 2026-12-02 500000

# Comparação de seis estratégias no mesmo intervalo (exporta comparison_<symbol>_<date>.csv)
quantagent backtest sh600000 2026-07-01 2026-12-02 50000 --strategy all

# Análise com três Agents (a chave provém do keyring DPAPI ou de uma variável de ambiente)
QUANTAGENT_LLM_KEY=sk-xxx quantagent agent sh600519

# Auto-teste sem chave: serviço mock local + apontar para ele
python scripts/mock_llm_server.py --port 8765
QUANTAGENT_LLM_KEY=test QUANTAGENT_LLM_BASE_URL=http://127.0.0.1:8765/v1 quantagent agent sh600519
```

> IDs de estratégias: `ma-cross` / `turtle` / `granville` / `darvas` / `elder-dual` / `canslim-tech` / `all`.
> Os motivos de silêncio são impressos por categoria após a tabela de comparação (dados insuficientes / condição não acionada / bloqueio de risco) — nunca por adivinhação.

> **A primeira obtenção por intervalo é lenta**: a interface a montante tem um custo fixo de 20–55 s por chamada (medido, largamente independente do volume de dados). O backtest/sync obtém por segmentos de 180 dias, guardando cada um à medida que chega e ignorando os segmentos já cobertos pela cache — **a primeira execução demora cerca de 1–3 minutos, enquanto as execuções seguintes apenas preenchem as lacunas e normalmente terminam em segundos**. Se o upstream falhar transitoriamente, os segmentos já guardados são mantidos, pelo que basta reexecutar para retomar a partir de onde parou.

## Compilação e Empacotamento

O núcleo numérico em C++ compila através de toda a cadeia de ferramentas MSVC no Windows, pelo que o ambiente MSVC tem de ser inicializado primeiro (execute a combinação `vcvars64.bat && cargo ...` num terminal normal):

```bat
cd /d <project root>
call "<VS install dir>\VC\Auxiliary\Build\vcvars64.bat"
cargo test
cargo build -p quantagent-cli
npx tauri build
```

Artefactos:

- CLI: `target/debug/quantagent.exe` (ou `target/release/` com `--release`)
- Instaladores de desktop: `src-tauri/target/release/bundle/msi/*.msi` e `src-tauri/target/release/bundle/nsis/*-setup.exe`
- A primeira execução do empacotamento transfere as cadeias de ferramentas WiX / NSIS e requer acesso à Internet

Tamanho do instalador e tempo de arranque (medido na v0.1.0):

| Métrica | Valor |
|---|---|
| Instalador NSIS | 2.87 MiB |
| Instalador MSI | 4.02 MiB |
| Executável portátil | 10.70 MiB |
| Aparecimento da janela principal nativa | 48 ~ 157 ms |
| Estabilização do carregamento do frontend | ≈ 9.2 s (inclui a inicialização inicial do WebView2 e o carregamento de dados do backend) |

Reproduza a medição do arranque: `powershell -ExecutionPolicy Bypass -File scripts\measure_startup.ps1`

Os ícones são gerados por `python scripts/make_icon.py` (master 1024×1024) e depois expandidos para todos os tamanhos via `npx tauri icon build/icon-src.png -o src-tauri/icons`.

---

## Configuração

| Chave | Padrão | Descrição |
|---|---|---|
| `data.concurrency` | 4 | Concorrência da recolha de dados (máx. 8) |
| `data.timeout_ms` | 30000 | Tempo limite das chamadas a montante |
| `agent.endpoint` | *a preencher* | URL do endpoint compatível com OpenAI |
| `agent.model` | *a preencher* | Nome do modelo |
| `agent.temperature` | 0.2 | Temperatura baixa para garantir estabilidade |
| `agent.timeout_ms` | 40000 | Tempo limite por Agent |
| `agent.max_tokens` | 2000 | Máx. de tokens por resposta |
| `risk.single_position_max` | 0.20 | Limite de posição por símbolo (teto rígido 0.50) |
| `risk.total_position_max` | 0.80 | Limite de posição total diária |
| `risk.max_trades_per_day` | 20 | Máx. de trades por dia |
| `risk.max_amount_per_order` | 50000 | Montante máximo por ordem (CNY) |
| `backtest.initial_cash` | 1000000 | Capital inicial |
| `audit.retention_days` | 1095 | Dias de retenção da auditoria |

> A única fonte de verdade para os parâmetros é `PRD.md` §19.12.

---

## Diagnóstico de Problemas

| Sintoma | Ordem de triagem | Causa | Ação |
|---|---|---|---|
| **Arranque lento ou ecrã branco** | ① Verificar `logs/` para `EV_DATA_FETCH_*` ② Verificar se o processo está bloqueado a indexar a cache ③ Verificar o uso de memória | Índice de cache demasiado grande / WebView2 em falta | Limpar `cache/` e reconstruir o índice; confirmar que o WebView2 Runtime está instalado |
| **A obtenção de dados falha** | ① Ler o código de erro ② `UPSTREAM_TIMEOUT` → reduzir a concorrência ③ `UPSTREAM_SCHEMA` → guardar uma amostra e comparar os campos a montante ④ `UPSTREAM_RATE_LIMIT` → aguardar 30 s | Tempo limite a montante / alteração da interface / limitação de taxa | Reduzir `data.concurrency`; em erros de esquema capturar uma amostra e reportar `EV_DATA_FETCH_FAIL` |
| **O resultado do backtest difere da última execução** | ① Reexecutar com parâmetros idênticos ② Verificar se `EV_BACKTEST_NONDET` foi disparado ③ Procurar fontes não determinísticas | Semente aleatória não fixada / tempo não congelado | Verificar `CONTRACT.md` §13 CT-10; a aleatoriedade tem de usar uma semente fixa |
| **O Agent não produz intenções** | ① Ler os avisos de `agent.list_sessions` ② Verificar o `truncated` nas traces ③ Contar `INTENT_INVALID_REASONING` | Raciocínio sem referências a métricas / resposta truncada / divergência otimista-pessimista demasiado grande | Verificar se o prompt exige citações de fatores; se necessário reduzir os conflitos de `agent.max_tokens` ou passar a uma avaliação rápida de Agent único |
| **A barreira de risco bloqueia incorretamente** | ① Ler a regra em `risk.list_events` ② Comparar os valores antes e depois do corte ③ Confirmar a versão dos limiares | Limiar demasiado apertado / limiar foi alterado | Confirmar a versão atual dos limiares antes de ajustar; as decisões históricas mantêm o seu snapshot original de limiares |
| **O livro-razão do trading simulado não cuadra** | ① Ler os eventos `EV_FILL` ② Verificar as posições em V-1 ③ Verificar o caixa em V-2 | Transação não atómica / falha a meio | Repor com `paper.reset_account` e reexecutar (requer uma segunda confirmação) |
| **A cadeia de auditoria está em falta um elemento** | ① Ler `audit.get_health` ② Identificar o tipo de campo em falta ③ Procurar `EV_AUDIT_WRITE_FAIL` | Snapshot expirado / raciocínio não arquivado / falha de escrita da auditoria | As falhas de escrita da auditoria abortam a decisão (F-3); nunca deve ocorrer "a decisão ocorreu mas nada foi registado" |
| **exe maior do que 25 MB** | ① Executar `cargo build --release` e inspecionar o artefacto ② Verificar as dependências do frontend ③ Verificar os recursos de imagem | Dependências não podadas / recursos não comprimidos | Remover as dependências do frontend não utilizadas, converter as imagens para SVG |
| **O texto em chinês aparece com caracteres ilegíveis** | ① Verificar a codificação do ficheiro ② Verificar o CSV exportado | Codificação incompatível | O CSV usa UTF-8 com BOM |

**Regra de ferro da triagem**: classificar primeiro, depois agir. A ordem de triagem de cada linha acima *é* a ordem de contenção de danos — não salte passos nem comece a ajustar parâmetros.

---

## Mapa da Documentação

| Documento | Conteúdo | Quando ler |
|---|---|---|
| `docs/PRD.md` | Requisitos do produto + desenho técnico (capítulos 1–16 de produto, 17–26 técnicos) | Para saber o que está a ser construído e como |
| `docs/技术方案.md` | Espelho congelado do desenho técnico | Rastreabilidade das revisões históricas (o PRD é autoritativo) |
| `docs/实施计划.md` | Marcos, tabela de tarefas, tabela de verificação de dependências, gates | Planeamento e execução |
| `docs/API.md` | Contratos dos comandos IPC, dicionário de códigos de erro, pontos de permissão, fluxos de eventos | Integração frontend/backend |
| `docs/CONTRACT.md` | Regras de ferro das dependências, máquinas de estado, regras fail-closed, invariantes, contratos de teste | **Leitura obrigatória antes de escrever código** |
| `docs/research/竞品分析与合规调研底稿.md` | Investigação bruta sobre concorrentes e conformidade (com URLs de origem) | Verificar a base de `PRD.md` §1.3 e §16.5 |
| `docs/research/性能实测报告_20261125.md` | **Relatório completo de desempenho do núcleo** (camada de computação / FFI / ponta a ponta) | Verificar os números reais de "quanto mais rápido" |
| `docs/design/视觉设计规范.md` | **Especificação visual de terminal financeiro** (paleta / tipografia / gráficos / componentes / acessibilidade) | Enquanto se implementa o frontend |
| `docs/research/WindowsSDK缺失诊断报告.md` | **Relatório de diagnóstico do Windows SDK** (conclusão: instalado, não em falta) | Ao diagnosticar problemas da cadeia de ferramentas |
| `docs/research/实施交付报告_20261201.md` | **Relatório de entrega** (M0~M2 + risco M4, 91 testes a passar) | Compreender o âmbito entregue e os defeitos conhecidos |
| `docs/research/实施交付报告_M3-M6_20261201.md` | **Relatório de entrega M3~M6** (recuperação de desastres de chaves + seis vistas + auditoria, 167 testes a passar) | Compreender o âmbito desta ronda e os limites conhecidos |
| `docs/research/测试报告.md` | **Relatório de testes — referência atual** (167 testes a passar / execução ponta-a-ponta das seis estratégias / medições de latência do upstream / limites conhecidos) | Verificar as contagens de testes e os resultados de validação mais recentes |
| `prompts/` | Conjunto de prompts do Cursor (por fases, copiáveis de forma independente) | Ao implementar com o Cursor |
| `.cursor/rules/` | Regras sempre ativas do Cursor (restrições partilhadas) | As regras aplicam-se automaticamente com o código |
| `bench/` | Benchmarks de desempenho do núcleo (Rust / C++ / assembly, reproduzíveis) | Verificar os números em `PRD.md` §18.2 e §19.5A |
| `bench/suite/` | **Suíte completa de benchmarks** (suite / e2e / ffi_precise) | Reproduzir `docs/research/性能实测报告_20261125.md` |
| `.cursor/rules/25-financial-visual.mdc` | Regras obrigatórias de visual financeiro | Aplicadas automaticamente ao tocar no frontend |
| `bench/mixed/` | **Protótipo trilíngue** (fronteira C ABI + numerics C++ + hot path C + orquestração Rust) | Verificar o desenho em camadas e a sobrecarga de FFI em `PRD.md` §18.2 |
| `scripts/check_docs_consistency.py` | Verificador de consistência da documentação (cinco camadas: referências / semântica / números / numeração única / rastreabilidade) | Executar uma vez depois de editar a documentação |
| `scripts/audit_docs.py` | **Auditoria completa da documentação** (paridade de contagens / referências de prompts / cobertura de AC / consistência de regras / palavras proibidas / integridade estrutural) | Executar uma vez antes da entrega |
| `scripts/check_i18n_readme.py` | **Verificador de coerência i18n dos README** (links / estrutura / números / símbolos nas dez versões linguísticas) | Executar após alterar qualquer `README.*.md` |

> **Referência atual: 167 testes a passar.** Os dois relatórios de entrega acima são instantâneos históricos de marcos anteriores (91 testes para M0~M2+M4, 167 para M3~M6) — `docs/research/测试报告.md` é o relatório de testes vigente.

---

## Estado Atual

**A v1.0 está implementada e é executável**: o conjunto de documentação, o código, os testes e o shell de desktop estão completos de ponta a ponta.

| Área | Estado |
|---|---|
| Requisitos | ✅ Completo (incl. análise de concorrentes e investigação de conformidade) |
| Desenho técnico | ✅ Completo |
| Plano de implementação | ✅ Completo (133 pessoas-dia / 8 marcos / 61 tarefas + 3 pacotes incrementais) |
| API e contratos de engenharia | ✅ Completo |
| Conjunto de prompts do Cursor | ✅ Completo (20 prompts por fases + 5 regras sempre ativas) |
| Verificação de consistência da documentação | ✅ Todas as cinco camadas passam (L1 referências / L2 semântica / L3 números / L4 numeração única / L5 rastreabilidade) |
| Auditoria completa da documentação | ✅ Aprovada (`scripts/audit_docs.py`, seis categorias de auditoria) |
| Cadeia de ferramentas Rust | ✅ rustc 1.100.0 instalado (verificado como funcional localmente) |
| Benchmarks de desempenho | ✅ Medidos (`bench/`, comparação Rust/C++/assembly, 2026-11-25) |
| Protótipo trilíngue | ✅ Funciona (`bench/mixed/`, validação da cadeia completa + sobrecarga de FFI de 52 ns) |
| Implementação do código | ✅ M0 ~ M6 concluídos + pacote incremental M7 de quatro escolas |
| Testes | ✅ 167 testes a passar (unitários 139 / determinismo 8 / FFI 3 / dados reais 3 / risco M7 6 / estratégias M7 8) |
| Desktop | ✅ Tauri 2 + React compilam, exe ≈ 15 MB, lançamento verificado |
| Biblioteca de estratégias | ✅ Seis estratégias (cruzamento de médias móveis / Turtle / Granville / Darvas / aproximação do filtro duplo de Elder / subconjunto técnico CANSLIM) |
| Controlo de risco | ✅ Oito barreiras (incl. risco de 2% por operação do Elder e disjuntor mensal de 6%), fail-closed |
| Obtenção de dados | ✅ Intervalos de datas suportados (`--start/--end`), estratégias de longo horizonte utilizáveis |

### Limitações Conhecidas

1. **O trading real não está implementado**: o P0 termina no trading simulado; o trait `Broker` apenas define a interface (`PRD.md` §7.7).
2. **Sem agendamento intradiário**: os gatilhos de decisão são manuais e pós-fecho; o agendamento intradiário pertence ao P1.
3. **Fonte de dados única**: se o `westock` isolado tiver cobertura insuficiente, ative o pacote incremental M3.5 (adaptador de segunda fonte de dados).
4. **O trading simulado usa um livro-razão local**: quando coexiste com a interface de trading simulado embutida no `westock`, o livro-razão local é o autoritativo.
5. **O custo do LLM não está quantificado**: o custo por ronda de três Agents paralelos tem de ser acrescentado à tabela de decisões após a medição do M3.
6. **O licenciamento da fonte de dados precisa de verificação**: antes do P1, confirmar se os dados do `westock` estão licenciados por um fornecedor certificado de dados de mercado de bolsas (`PRD.md` §16.5 CP-5).
7. **Materiais de conformidade pendentes**: a auto-descrição do software e a exportação do relatório de conformidade exigidas pela diligência devida das corretoras são construídas no P0 (gate de entrada do P1, ver FR-8.5).
8. **Piso de latência de dados de 4–5 s**: a interface de cotações a montante tem uma latência mediana medida de ~5 s e não tem canal push, pelo que a latência ponta a ponta em cenários em tempo real é limitada pelo intervalo de sondagem (30 s por omissão). Latências abaixo do segundo exigem um serviço de dados de mercado de Nível 2, que está fora do âmbito de uma arquitetura de desktop de máquina única.
9. **Sem dados ao nível do tick**: a granularidade mais fina a montante são barras intradiárias de 1 minuto, pelo que são impossíveis decisões de sinal ao nível do tick.

---

## Aviso Legal

Este software é uma ferramenta pessoal de pesquisa quantitativa e de trading simulado. **Não constitui aconselhamento de investimento nem promete quaisquer retorno.** Todos os resultados de backtest são simulações baseadas em dados históricos e não representam desempenho futuro. O trading real envolve risco, e o trading programático tem de cumprir os requisitos regulamentares aplicáveis. Os utilizadores têm de exercer o seu próprio julgamento e suportar todas as consequências. Investir envolve risco; decida com cuidado.
