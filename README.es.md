# QuantAgent — Terminal de trading cuantitativo

[![CI](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml/badge.svg)](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Michael522020/quantagent.svg)](https://github.com/Michael522020/quantagent/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/tauri-2-blue.svg)](https://tauri.app/)
[![Windows](https://img.shields.io/badge/platform-Windows%2010%2F11-lightgrey.svg)](https://github.com/Michael522020/quantagent/releases/latest)

> **Una herramienta de Agent de escritorio para Windows para el trading cuantitativo sobre acciones A de Shanghái/Shenzhen**: recogida local de datos → investigación de factores → backtest dirigido por eventos → decisiones multi-Agent → control de riesgos determinista → trading simulado (paper trading) → reproducción de la auditoría de la cadena de decisión, todo empaquetado en un único ejecutable.

<div align="center">

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · **[Español](README.es.md)** · [Português](README.pt.md) · [العربية](README.ar.md)

</div>


| Elemento | Valor |
|---|---|
| Versión del documento | v1.0 |
| Plataforma | Windows 10 / 11 x64 |
| Pila tecnológica | Núcleo Rust + shell de escritorio Tauri 2 + frontend React/TypeScript + SQLite |
| Fuente de datos | CLI `westock` (interfaz de cotizaciones de Tencent), incluida en el paquete |
| Alcance de la fase uno | Investigación + backtest + trading simulado (interfaz de trading en vivo reservada, no implementada) |
| Licencia | MIT |

---

## Descarga e instalación

Dirígete a la **[página de Releases](https://github.com/Michael522020/quantagent/releases)** y descarga v0.1.0:

| Instalador | Tamaño | Notas |
|---|---|---|
| `QuantAgent-0.1.0-x64-setup.exe` | 2.87 MiB | Recomendado. Asistente NSIS, chino/inglés seleccionable, no requiere permisos de administrador |
| `QuantAgent-0.1.0-x64_zh-CN.msi` | 4.02 MiB | Asistente estándar de Windows Installer (chino simplificado) |

Ambos instaladores ofrecen una funcionalidad idéntica: elige cualquiera de los dos. Windows 11 incluye el runtime de WebView2, por lo que no hace falta instalar ningún runtime adicional.

> Los instaladores no están firmados con código. SmartScreen puede avisar de un «editor desconocido» en la primera ejecución: elige **Más información → Ejecutar de todas formas**.

---

## Matriz de capacidades

| Capacidad | Descripción | Fase 1 | Ubicación |
|---|---|---|---|
| Recogida de datos de todo el mercado | Universo de 5,581 listados de acciones A, barras diarias/minutales, tres estados financieros, flujo de capital, sectores, calendario bursátil | ✅ | Vista de datos |
| Investigación de factores | 9 familias de indicadores técnicos + 4 familias de factores fundamentales + **factores de sentimiento (valoraciones de analistas / presentaciones al regulador / intensidad de noticias)** + estandarización z-score + neutralización por capitalización bursátil | ✅ | Vista de factores |
| Backtest dirigido por eventos | Seis reglas de acciones A integradas: liquidación T+1, límites de precio, jaula de precios, lote mínimo de orden, suspensión, ajuste; comisión/impuesto de sellos/comisión de traspaso | ✅ | Vista de backtest |
| Decisiones multi-Agent | Debate paralelo de tres perspectivas (alcista / bajista / riesgos) + agregación, que emite intenciones de operación estructuradas | ✅ | Vista de monitor de decisiones |
| Control de riesgos determinista | Ocho compuertas de riesgo, de aplicación mecánica, **no se pueden eludir ni desactivar** | ✅ | Vista de riesgos |
| Trading simulado (paper trading) | Cruce de órdenes a precio limitado, partición de posiciones T+1, conservación del libro mayor, curva de capital | ✅ | Vista de monitor de decisiones |
| Auditoría de la cadena de decisión | Trazabilidad de cuatro elementos + reproducción tick a tick + exportación del paquete de auditoría | ✅ | Vista de cumplimiento |
| **Señales en tiempo real** | **Puntos de compra/venta de nivel L1 en milisegundos (mercado completo de 500 símbolos ≤ 50 ms) + análisis de IA de nivel L2 a nivel de segundo (asíncrono) + visualización de la frescura de los datos** | ✅ | Vista de monitor en tiempo real |
| **Núcleo trilingüe** | Orquestación en Rust / costura C ABI / cómputo numérico en C++, 52 ns por ida y vuelta de FFI, desviación numérica medida de 0 | ✅ | Núcleo |
| **Visuales de calidad terminal** | Estilo de terminal profesional oscuro, **rojo al alza / verde a la baja en acciones A**, cifras tabulares, anulación de la paleta de gráficos, tarjetas de señales con doble codificación | ✅ | Global |
| Colocación de órdenes en vivo | Adaptadores miniQMT / PTrade | ❌ Fase 2 | Solo se reserva el trait |

**Objetivos clave**: arranque en frío ≤ 3 s; tamaño del paquete ≤ 25 MB; pico de memoria ≤ 2 GB; uso de disco ≤ 10 GB; tamaño mínimo de compra 100 acciones; tope de posición por símbolo 0.20 (límite estricto 0.50).

### Aceleración medida del núcleo (2026-11-25, informe completo en `docs/research/性能实测报告_20261125.md`)

| Métrica | Valor medido |
|---|---|
| Aceleración de la capa de cómputo (C++ vs Rust) | **4.9% ~ 11.3%** |
| Sobrecosto neto de FFI entre lenguajes | **2.18 ns/llamada** (1.09 μs en total para 500 símbolos) |
| **Ganancia perceptible por el usuario, ruta de tiempo real** | **0.017 ms (0.0002%)** |
| **Ganancia perceptible por el usuario, ruta de backtest** | **0.025 ms (2.32%)** |
| Punto de equilibrio | Se necesita aproximadamente **14,500×** más cómputo para que el núcleo iguale la latencia aguas arriba |

> Consistencia numérica: la desviación máxima entre las implementaciones de Rust y C++ es **0.000e+00** (las dos capas pueden validarse mutuamente).
> **Conclusión: una arquitectura de tres capas no debe construirse por «velocidad», sino para minimizar la superficie de `unsafe` y mantener la ABI portable.**

### Latencia de la ruta de tiempo real (medida, 2026-11-25)

| Etapa | Rust | C++ | Ensamblador escrito a mano | Notas |
|---|---|---|---|---|
| Cómputo de factores de todo el mercado (500 símbolos × 13 factores) | **1,810 μs** | 1,844 μs | — | Rust y C++ son equivalentes |
| Decisión de señal de todo el mercado (500 símbolos) | **12 μs** | 6 μs | — | La diferencia absoluta es insignificante |
| Compuerta de riesgo (una sola llamada) | **0.002 μs** | 0.002 μs | — | Paridad |
| Escalado z-score (200k iteraciones, misma tarea) | — | **0.54 μs** | 1.13 μs | El ensamblador es **0.48× (2× más lento)** — descartado |
| Tamaño del binario | **176 KB** | 281 KB | — | Rust es un 37% más pequeño |
| Capa de señal L1 de extremo a extremo (datos ya listos) | **≤ 50 ms** | Valor objetivo |
| **Obtención de cotizaciones (individual / lote de 20)** | **≈ 5,086 / 4,301 ms** | **El cuello de botella está aguas arriba y no es comprimible** |
| Análisis de IA de nivel L2 | 3–10 s | Latencia física de inferencia del LLM |

> Conclusión 1: **el núcleo es aproximadamente tres órdenes de magnitud más rápido que la obtención de datos.** Por tanto, la capacidad de tiempo real se posiciona como «señales en milisegundos dentro de la frescura de la caché + análisis de IA a nivel de segundo», y no como «extremo a extremo por debajo de un segundo».
> Conclusión 2: **Rust y C++ son equivalentes en rendimiento (dentro del 2%)**, y el ensamblador escrito a mano solo alcanza **0.48× de C++ con `-O3` (2× más lento)** — cambiar de lenguaje desplaza la latencia de extremo a extremo en un factor de un millón.
> Análisis completo en `PRD.md` §19.5A; código de benchmark en `bench/bench.rs`.

---

## Arquitectura

```mermaid
graph TB
    subgraph UI["Shell de escritorio Tauri (React + TypeScript)"]
        U1[Vista de datos]
        U2[Vista de factores]
        U3[Vista de backtest]
        U4[Vista de monitor de decisiones]
        U5[Vista de riesgos]
        U6[Vista de cumplimiento]
    end

    subgraph CORE["Núcleo cuantitativo Rust"]
        S1[data<br/>cliente westock + caché + instantánea]
        S2[factor<br/>cómputo de factores + corte transversal]
        S3[backtest<br/>motor dirigido por eventos]
        S4[agent<br/>3 agentes en paralelo + agregación del debate]
        S5[risk<br/>8 compuertas de riesgo]
        S6[paper<br/>cruce de órdenes simulado + libro mayor]
        S7[audit<br/>trazabilidad de la cadena de decisión + reproducción]
        S8[store<br/>capa de repositorio SQLite]
    end

    subgraph EXT["Externo"]
        E1[westock.exe<br/>datos de mercado]
        E2[Servicio LLM<br/>compatible con OpenAI]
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

**Reglas de hierro de dependencias** (detalles en `CONTRACT.md` §1.2):

- Solo `risk` puede decidir si una intención es ejecutable
- Solo `audit` puede escribir registros de auditoría
- Solo `data` puede lanzar `westock`
- Solo `agent` puede llamar al LLM
- El backtest y el trading simulado comparten un mismo `execute_fill`

---

## Flujos principales

### De los datos al informe de backtest

```mermaid
flowchart TD
    A[Enviar solicitud de backtest] --> B[Validar parámetros]
    B -->|inválidos| B1[Devolver error<br/>no se entra al motor]
    B -->|válidos| C[Comprobar la cobertura de la caché]
    C -->|hueco encontrado| D[Obtención incremental]
    D -->|fallo| D1[Conservar el punto de corte<br/>continuar con los datos existentes]
    D -->|éxito| E[Calcular los factores]
    D1 --> E
    E --> F[Estandarización transversal y neutralización]
    F --> G[Bucle dirigido por eventos]
    G --> H{¿Señal de venta?}
    H -->|sí| I{¿Cantidad vendible T+1 suficiente?}
    I -->|no| I1[Aplazar al siguiente día de negociación]
    I -->|sí| J{¿Bloqueada en el límite superior?}
    J -->|sí| J1[Sin ejecución<br/>cuenta como no ejecutado]
    J -->|no| K[Cruzar la orden y cobrar las comisiones]
    H -->|no| L{¿Señal de compra?}
    L -->|sí| M{¿Precio dentro de la banda?}
    M -->|no| M1[Sin ejecución]
    M -->|sí| N[Lote entero + comprobación de fondos]
    L -->|no --> O[Avanzar la línea temporal]
    N -->|fondos insuficientes| N1[Omitir]
    N -->|superado| K
    I1 --> O
    J1 --> O
    M1 --> O
    N1 --> O
    K --> O
    O --> P{¿Terminado?}
    P -->|no| G
    P -->|sí| Q[Métricas de rendimiento]
    Q --> R[Informe + detalle tick a tick]
```

### De la decisión del Agent a la ejecución simulada

```mermaid
flowchart TD
    A[Disparar la decisión] --> B[Construir el contexto]
    B --> C[Congelar la instantánea de datos<br/>generar snapshot_id]
    C --> D[3 agentes en paralelo]
    D --> E1[Alcista]
    D --> E2[Bajista]
    D --> E3[Perspectiva de riesgos]
    E1 --> F[Agregación del debate]
    E2 --> F
    E3 --> F
    F --> G{¿Brecha de confianza > 0.3?}
    G -->|sí| G1[Intención de mantener]
    G -->|no| H[Intención de operación]
    G1 --> I[Validación de la intención]
    H --> I
    I -->|el razonamiento no cita métricas| I1[Rechazar]
    I -->|factor no registrado| I2[Rechazar]
    I -->|superada| J[Compuertas de riesgo]
    I1 --> N[Escribir el registro de decisión<br/>trazabilidad de cuatro elementos]
    I2 --> N
    J --> K{Veredicto}
    K -->|rechazar| K1[Registrar el evento de riesgo<br/>escribir el motivo del rechazo]
    K -->|recortar| K2[Registrar los valores antes/después]
    K -->|aprobar| L[Generar la orden]
    K1 --> N
    K2 --> L
    L --> M[Simulación de cruce de órdenes]
    M --> O[Actualizar el libro mayor y el capital]
    O --> N
    N --> P[Visualización en la interfaz]
```

---

## Diagramas de secuencia

### Interacción completa de una sola decisión del Agent

```mermaid
sequenceDiagram
    participant UI as Frontend
    participant AG as Orquestación de Agents
    participant DS as Servicio de datos
    participant ST as Capa de auditoría
    participant RG as Compuertas de riesgo
    participant PP as Trading simulado
    participant LLM as Servicio LLM

    UI->>AG: agent.trigger_decision(strategy_id)
    AG->>DS: obtener cotizaciones + factores + posiciones + efectivo
    DS-->>AG: contexto de decisión
    AG->>ST: create_snapshot(contexto) → snapshot_id
    ST-->>AG: snapshot_id
    AG->>AG: congelar el contexto y vincular prompt_version

    par Agente alcista
        AG->>LLM: solicitud (prompt alcista + contexto saneado)
        LLM-->>AG: razonamiento + confianza
    and Agente bajista
        AG->>LLM: solicitud (prompt bajista + contexto saneado)
        LLM-->>AG: razonamiento + confianza
    and Agente de riesgos
        AG->>LLM: solicitud (prompt de riesgos + contexto saneado)
        LLM-->>AG: razonamiento + confianza
    end

    AG->>AG: agregar el debate (brecha de confianza > 0.3 → mantener)
    AG->>AG: validar la intención (lista blanca de factores + referencias a métricas)
    AG->>RG: evaluate(intent, account, thresholds)
    RG-->>AG: Pass / Trim / Reject
    AG->>ST: escribir session + traces + intent + cadena de riesgo
    ST-->>AG: trazado
    alt riesgo aprobado o recortado
        AG->>PP: ejecutar la orden
        PP-->>AG: resultado de la ejecución
        PP->>ST: escribir la orden y la ejecución
    end
    AG-->>UI: DecisionResult
    UI-->>AG: suscribirse al flujo EVENT_*
```

### El backtest y el trading simulado comparten una única implementación de ejecución

```mermaid
sequenceDiagram
    participant BT as Motor de backtest
    participant PA as Trading simulado
    participant FX as execute_fill (compartido)
    participant AC as Account

    BT->>FX: execute_fill(order, bar, account)
    PA->>FX: execute_fill(order, bar, account)
    Note over FX: implementación única<br/>T+1 + límites de precio + lote entero + comisiones
    FX->>AC: apply_fill (transacción atómica)
    AC-->>FX: posiciones y efectivo actualizados
    FX-->>BT: FillOutcome
    FX--->PA: FillOutcome
```

---

## Flujo de entrada / salida

```mermaid
flowchart LR
    subgraph IN["Entrada"]
        I1[Acción del usuario<br/>universo de símbolos / parámetros / umbrales]
        I2[westock.exe<br/>salida JSON]
        I3[Respuesta del LLM<br/>JSON]
    end

    subgraph PROC["Procesamiento"]
        P1[Capa de validación]
        P2[Capa de servicio de datos]
        P3[Motor de factores]
        P4[Motor de eventos]
        P5[Orquestación de Agents]
        P6[Compuertas de riesgo]
        P7[Cruce de órdenes y libro mayor]
    end

    subgraph OUT["Artefactos"]
        O1[Caché de cotizaciones<br/>Parquet]
        O2[Valores de los factores<br/>SQLite]
        O3[Informe de backtest<br/>CSV / HTML]
        O4[Intención de operación<br/>registro de decisión]
        O5[Órdenes y ejecuciones]
        O6[Curva de capital]
        O7[Paquete de auditoría<br/>ZIP]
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

| Entrada | Capa de validación | Artefacto | Destino |
|---|---|---|---|
| Código de símbolo | Expresión regular `^(sh\|sz\|bj)\d{6}$` | Metadatos del símbolo | Tabla `symbols` |
| Nombre | Longitud ≤ 32, conjunto de caracteres restringido; nunca elige automáticamente entre varios candidatos | Lista de candidatos | Interfaz |
| Universo de símbolos | Los códigos de índice/sector deben resolverse correctamente primero | Lista de componentes | Tabla `symbols` |
| Parámetros del backtest | Rango de fechas, efectivo inicial, lista blanca de IDs de factores | Tarea de backtest | `backtest_runs` |
| Umbrales de riesgo | Rango numérico + comprobación del límite estricto + rechazo de campos de «desactivación» | Versión de los umbrales | `risk_thresholds` (trazado en `audit_log`) |
| JSON de origen | Validación del esquema serde | Datos de mercado | `bars_daily` / archivos de caché |
| Respuesta del LLM | Análisis de JSON + lista blanca de factores + referencias obligatorias a métricas | Intención de operación | `agent_traces` / `trade_intents` |
| Ruta de exportación | Normalización + comprobación del directorio de la lista permitida | Archivo exportado | Directorio elegido por el usuario |

---

## Estructura de directorios y volúmenes de datos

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

**Volúmenes de datos en tiempo de ejecución** (`<directorio de datos del usuario>/QuantAgent/`):

| Ruta | Contenido | Nivel de copia de seguridad |
|---|---|---|
| `cache/` | Cachés de cotizaciones y de factores | L2 (reconstruible) |
| `quantagent.db` | Base de datos SQLite principal (órdenes, ejecuciones, posiciones, decisiones) | L0 (crítico) |
| `snapshots/` | Instantáneas de datos de decisión | L0 (crítico) |
| `audit/` | Archivos de auditoría | L0 (crítico) |
| `logs/` | Registros rotativos (90 días) | L3 (reconstruible) |
| `config/` | Configuración de estrategias y versiones de los prompts | L1 (importante) |

> La clave de API del LLM se almacena en el Administrador de credenciales de Windows y nunca toca el disco.

---

## Comandos habituales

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

> IDs de estrategia: `ma-cross` / `turtle` / `granville` / `darvas` / `elder-dual` / `canslim-tech` / `all`.
> Los motivos de silencio se imprimen por categoría después de la tabla comparativa (datos insuficientes / condición no activada / bloqueo por control de riesgos): nunca se deducen por conjetura.

> **La primera obtención por rango es lenta**: la interfaz de origen tiene un coste fijo de 20–55 s por llamada (medido, en gran medida independiente del volumen de datos). El backtest y la sincronización obtienen los datos en segmentos de 180 días, almacenando cada uno a medida que llega y omitiendo los segmentos ya cubiertos por la caché: **la primera ejecución tarda aproximadamente 1–3 minutos, mientras que las reejecuciones solo rellenan los huecos y suelen terminar en segundos**. Si el origen falla de forma transitoria, los segmentos ya almacenados se conservan, de modo que basta con reejecutar para reanudar donde se detuvo.

## Compilación y empaquetado

El núcleo numérico en C++ se compila con toda la cadena de herramientas de MSVC en Windows, por lo que primero hay que inicializar el entorno de MSVC (ejecuta la combinación `vcvars64.bat && cargo ...` en una terminal normal):

```bat
cd /d <project root>
call "<VS install dir>\VC\Auxiliary\Build\vcvars64.bat"
cargo test
cargo build -p quantagent-cli
npx tauri build
```

Artefactos:

- CLI: `target/debug/quantagent.exe` (o `target/release/` con `--release`)
- Instaladores de escritorio: `src-tauri/target/release/bundle/msi/*.msi` y `src-tauri/target/release/bundle/nsis/*-setup.exe`
- La primera ejecución de empaquetado descarga las cadenas de herramientas WiX / NSIS y necesita acceso a internet

Tamaño del instalador y tiempo de arranque (medidos en v0.1.0):

| Métrica | Valor |
|---|---|
| Instalador NSIS | 2.87 MiB |
| Instalador MSI | 4.02 MiB |
| Ejecutable portátil | 10.70 MiB |
| Aparece la ventana principal nativa | 48 ~ 157 ms |
| La carga del frontend se estabiliza | ≈ 9.2 s (incluye la primera inicialización de WebView2 y la carga de datos del backend) |

Reproduce la medición del arranque: `powershell -ExecutionPolicy Bypass -File scripts\measure_startup.ps1`

Los iconos se generan con `python scripts/make_icon.py` (maestro de 1024×1024) y luego se amplían a todos los tamaños con `npx tauri icon build/icon-src.png -o src-tauri/icons`.

---

## Configuración

| Clave | Predeterminado | Descripción |
|---|---|---|
| `data.concurrency` | 4 | Concurrencia de la recogida de datos (máximo 8) |
| `data.timeout_ms` | 30000 | Tiempo de espera de las llamadas al origen |
| `agent.endpoint` | *por rellenar* | URL del endpoint compatible con OpenAI |
| `agent.model` | *por rellenar* | Nombre del modelo |
| `agent.temperature` | 0.2 | Temperatura baja para garantizar la estabilidad |
| `agent.timeout_ms` | 40000 | Tiempo de espera por Agent |
| `agent.max_tokens` | 2000 | Máximo de tokens por respuesta |
| `risk.single_position_max` | 0.20 | Tope de posición por símbolo (límite estricto 0.50) |
| `risk.total_position_max` | 0.80 | Tope de posición total diaria |
| `risk.max_trades_per_day` | 20 | Máximo de operaciones por día |
| `risk.max_amount_per_order` | 50000 | Importe máximo por orden (CNY) |
| `backtest.initial_cash` | 1000000 | Efectivo inicial |
| `audit.retention_days` | 1095 | Días de retención de la auditoría |

> La única fuente de verdad de los parámetros es `PRD.md` §19.12.

---

## Resolución de problemas

| Síntoma | Orden de diagnóstico | Causa | Acción |
|---|---|---|---|
| **Arranque lento o pantalla en blanco** | ① Revisa `logs/` en busca de `EV_DATA_FETCH_*` ② Comprueba si el proceso se ha quedado indexando la caché ③ Comprueba el uso de memoria | Índice de caché sobredimensionado / WebView2 ausente | Vacía `cache/` y reconstruye el índice; confirma que el WebView2 Runtime está instalado |
| **La obtención de datos falla** | ① Lee el código de error ② `UPSTREAM_TIMEOUT` → reduce la concurrencia ③ `UPSTREAM_SCHEMA` → conserva una muestra y compara los campos de origen ④ `UPSTREAM_RATE_LIMIT` → espera 30 s | Tiempo de espera del origen / cambio de interfaz / limitación de tasa | Reduce `data.concurrency`; ante errores de esquema, captura una muestra e informa `EV_DATA_FETCH_FAIL` |
| **El resultado del backtest difiere de la ejecución anterior** | ① Reejecuta con los mismos parámetros ② Comprueba si se activó `EV_BACKTEST_NONDET` ③ Busca fuentes no deterministas | Semilla aleatoria no fijada / tiempo no congelado | Revisa `CONTRACT.md` §13 CT-10; la aleatoriedad debe usar una semilla fija |
| **El Agent no produce ninguna intención** | ① Lee los avisos de `agent.list_sessions` ② Comprueba `truncated` en las trazas ③ Cuenta `INTENT_INVALID_REASONING` | El razonamiento carece de referencias a métricas / respuesta truncada / brecha alcista-bajista demasiado grande | Verifica que el prompt exige citar factores; si hace falta, reduce los conflictos de `agent.max_tokens` o cambia a la evaluación rápida con un único Agent |
| **La compuerta de riesgo bloquea por error** | ① Lee la regla de `risk.list_events` ② Compara los valores antes y después del recorte ③ Confirma la versión de los umbrales | Umbral demasiado estricto / el umbral fue modificado | Confirma la versión actual de los umbrales antes de ajustarlos; las decisiones históricas conservan su instantánea de umbrales original |
| **El libro mayor del trading simulado no cuadra** | ① Lee los eventos `EV_FILL` ② Comprueba las posiciones en V-1 ③ Comprueba el efectivo en V-2 | Transacción no atómica / caída a mitad de proceso | Restablece con `paper.reset_account` y reejecuta (requiere una segunda confirmación) |
| **A la cadena de auditoría le falta un elemento** | ① Lee `audit.get_health` ② Identifica el tipo de campo que falta ③ Busca `EV_AUDIT_WRITE_FAIL` | Instantánea caducada / razonamiento sin archivar / fallo de escritura de auditoría | Los fallos de escritura de auditoría abortan la decisión (F-3): nunca debe ocurrir «la decisión ocurrió pero no quedó trazada» |
| **exe de más de 25 MB** | ① Ejecuta `cargo build --release` e inspecciona el artefacto ② Comprueba las dependencias del frontend ③ Comprueba los recursos gráficos | Dependencias sin podar / recursos sin comprimir | Elimina las dependencias del frontend sin usar y convierte las imágenes a SVG |
| **El texto chino se muestra como caracteres basura** | ① Comprueba la codificación del archivo ② Comprueba el CSV exportado | Codificación incorrecta | El CSV usa UTF-8 con BOM |

**Regla de hierro del diagnóstico**: clasifica primero y luego actúa. El orden de diagnóstico de cada fila *es* el orden de control de daños: no te saltes pasos y empieces a ajustar parámetros.

---

## Mapa de documentación

| Documento | Contenido | Cuándo leerlo |
|---|---|---|
| `docs/PRD.md` | Requisitos de producto + diseño técnico (capítulos 1–16 de producto, 17–26 de técnica) | Para saber qué se está construyendo y cómo |
| `docs/技术方案.md` | Espejo congelado del diseño técnico | Trazabilidad de revisiones históricas (el PRD es la fuente autorizada) |
| `docs/实施计划.md` | Hitos, tabla de tareas, tabla de comprobación de dependencias, compuertas | Planificación y ejecución |
| `docs/API.md` | Contratos de comandos IPC, diccionario de códigos de error, puntos de permiso, flujos de eventos | Integración frontend/backend |
| `docs/CONTRACT.md` | Reglas de hierro de dependencias, máquinas de estado, reglas de cierre por defecto, invariantes, contratos de pruebas | **Lectura obligatoria antes de escribir código** |
| `docs/research/竞品分析与合规调研底稿.md` | Investigación original sobre competencia y cumplimiento (con las URL de origen) | Para verificar la base de `PRD.md` §1.3 y §16.5 |
| `docs/research/性能实测报告_20261125.md` | **Informe completo de rendimiento del núcleo** (capa de cómputo / FFI / extremo a extremo) | Para verificar las cifras reales de «cuánto más rápido» |
| `docs/design/视觉设计规范.md` | **Especificación visual de terminal financiera** (paleta / tipografía / gráficos / componentes / accesibilidad) | Durante la implementación del frontend |
| `docs/research/WindowsSDK缺失诊断报告.md` | **Informe de diagnóstico del Windows SDK** (conclusión: está instalado, no falta) | Al resolver problemas de la cadena de herramientas |
| `docs/research/实施交付报告_20261201.md` | **Informe de entrega** (M0~M2 + riesgo de M4, 91 pruebas en verde) | Para entender el alcance entregado y los defectos conocidos |
| `docs/research/实施交付报告_M3-M6_20261201.md` | **Informe de entrega M3~M6** (recuperación de claves + seis vistas + auditoría, 167 pruebas en verde) | Para entender el alcance de esta ronda y sus límites conocidos |
| `docs/research/测试报告.md` | **Informe de pruebas — referencia actual** (167 pruebas en verde / ejecución de extremo a extremo de las seis estrategias / mediciones de latencia del upstream / límites conocidos) | Verificar los recuentos de pruebas y los últimos resultados de validación |
| `prompts/` | Conjunto de prompts de Cursor (por etapas, copiables de forma independiente) | Al implementar con Cursor |
| `.cursor/rules/` | Reglas permanentes de Cursor (restricciones comunes) | Las reglas se aplican automáticamente junto con el código |
| `bench/` | Benchmarks de rendimiento del núcleo (Rust / C++ / ensamblador, reproducibles) | Para verificar las cifras de `PRD.md` §18.2 y §19.5A |
| `bench/suite/` | **Suite completa de benchmarks** (suite / e2e / ffi_precise) | Para reproducir `docs/research/性能实测报告_20261125.md` |
| `.cursor/rules/25-financial-visual.mdc` | Reglas obligatorias de estilo visual financiero | Se aplican automáticamente al tocar el frontend |
| `bench/mixed/` | **Prototipo trilingüe** (frontera C ABI + cómputo numérico en C++ + ruta crítica en C + orquestación en Rust) | Para verificar el diseño por capas y el sobrecosto de FFI de `PRD.md` §18.2 |
| `scripts/check_docs_consistency.py` | Verificador de consistencia documental (cinco capas: referencias / semántica / cifras / numeración única / trazabilidad) | Ejecútalo una vez tras editar la documentación |
| `scripts/audit_docs.py` | **Auditoría completa de la documentación** (paridad de cifras / referencias a prompts / cobertura de AC / consistencia de reglas / palabras prohibidas / completitud estructural) | Ejecútalo una vez antes de la entrega |
| `scripts/check_i18n_readme.py` | **Verificador de coherencia i18n de los README** (enlaces / estructura / números / símbolos en las diez versiones lingüísticas) | Ejecutar tras modificar cualquier `README.*.md` |

> **Referencia actual: 167 pruebas en verde.** Los dos informes de entrega anteriores son instantáneas históricas de hitos anteriores (91 pruebas para M0~M2+M4, 167 para M3~M6) — `docs/research/测试报告.md` es el informe de pruebas vigente.

---

## Estado actual

**v1.0 está implementado y es ejecutable**: el conjunto de documentación, el código, las pruebas y el shell de escritorio están completos de extremo a extremo.

| Área | Estado |
|---|---|
| Requisitos | ✅ Completo (incl. análisis competitivo e investigación de cumplimiento) |
| Diseño técnico | ✅ Completo |
| Plan de implementación | ✅ Completo (133 días-persona / 8 hitos / 61 tareas + 3 paquetes incrementales) |
| API y contratos de ingeniería | ✅ Completo |
| Conjunto de prompts de Cursor | ✅ Completo (20 prompts por etapas + 5 reglas permanentes) |
| Verificación de consistencia documental | ✅ Las cinco capas pasan (L1 referencias / L2 semántica / L3 cifras / L4 numeración única / L5 trazabilidad) |
| Auditoría completa de la documentación | ✅ Aprobada (`scripts/audit_docs.py`, seis categorías de auditoría) |
| Cadena de herramientas Rust | ✅ rustc 1.100.0 instalado (verificado en local) |
| Benchmarks de rendimiento | ✅ Medidos (`bench/`, comparación Rust/C++/ensamblador, 2026-11-25) |
| Prototipo trilingüe | ✅ Funcionando (`bench/mixed/`, validación de cadena completa + sobrecosto FFI de 52 ns) |
| Implementación de código | ✅ M0 ~ M6 entregados + paquete incremental M7 de cuatro estilos |
| Pruebas | ✅ 167 pruebas en verde (unitarias 139 / determinismo 8 / FFI 3 / datos reales 3 / riesgos M7 6 / estrategias M7 8) |
| Escritorio | ✅ Tauri 2 + React compila, exe ≈ 15 MB, arranque verificado |
| Biblioteca de estrategias | ✅ Seis estrategias (cruce de medias móviles / Tortuga / Granville / Darvas / aproximación del doble filtro de Elder / subconjunto técnico de CANSLIM) |
| Control de riesgos | ✅ Ocho compuertas (incl. el riesgo del 2% por operación de Elder y el disyuntor mensual del 6%), cierre por defecto |
| Obtención de datos | ✅ Admite rangos de fechas (`--start/--end`), estrategias de largo plazo usables |

### Limitaciones conocidas

1. **El trading en vivo no está implementado**: P0 se detiene en el trading simulado; el trait `Broker` solo define la interfaz (`PRD.md` §7.7).
2. **Sin programación intradía**: los disparadores de decisión son manuales y posteriores al cierre; la programación intradía corresponde a P1.
3. **Fuente de datos única**: si `westock` por sí solo tiene cobertura insuficiente, activa el paquete incremental M3.5 (adaptador de una segunda fuente de datos).
4. **El trading simulado usa un libro mayor local**: cuando coexiste con la interfaz de trading simulado integrada en `westock`, el libro mayor local es la fuente autorizada.
5. **El coste del LLM no está cuantificado**: el coste por ronda de tres agentes en paralelo debe añadirse a la tabla de decisiones tras la medición de M3.
6. **Hay que verificar la licencia de la fuente de datos**: antes de P1, confirma si los datos de `westock` están licenciados por un proveedor de datos de mercado autorizado (`PRD.md` §16.5 CP-5).
7. **Materiales de cumplimiento pendientes**: la autodescripción del software y la exportación del informe de cumplimiento exigidas para la diligencia debida del bróker se construyen en P0 (compuerta de entrada a P1, ver FR-8.5).
8. **Suelo de latencia de datos de 4–5 s**: la interfaz de cotizaciones de origen tiene una latencia mediana medida de ~5 s y ningún canal de push, por lo que la latencia de extremo a extremo en escenarios de tiempo real está limitada por el intervalo de sondeo (30 s por defecto). Una latencia inferior a un segundo exige un servicio de datos de mercado de Nivel 2, fuera del alcance de una arquitectura de escritorio de un solo equipo.
9. **Sin datos a nivel de tick**: la granularidad más fina del origen son las barras intradía de 1 minuto, por lo que es imposible tomar decisiones de señal a nivel de tick.

---

## Aviso legal

Este software es una herramienta personal de investigación cuantitativa y de trading simulado. **No constituye asesoramiento de inversión ni promete ningún rendimiento.** Todos los resultados de backtest son simulaciones basadas en datos históricos y no representan el rendimiento futuro. El trading en vivo implica riesgo, y el trading programático debe cumplir los requisitos regulatorios aplicables. Los usuarios deben ejercer su propio criterio y asumir todas las consecuencias. Invertir conlleva riesgo; decide con cuidado.
