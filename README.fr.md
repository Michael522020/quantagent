# QuantAgent — Terminal de trading quantitatif

[![CI](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml/badge.svg)](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Michael522020/quantagent.svg)](https://github.com/Michael522020/quantagent/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/tauri-2-blue.svg)](https://tauri.app/)
[![Windows](https://img.shields.io/badge/platform-Windows%2010%2F11-lightgrey.svg)](https://github.com/Michael522020/quantagent/releases/latest)

> **Un outil Agent de bureau sous Windows pour le trading quantitatif sur les actions A de Shanghai et Shenzhen** : collecte locale de données → recherche de facteurs → backtest piloté par les événements → décisions multi-Agents → contrôle des risques déterministe → trading simulé → rejeu d'audit complet de la chaîne de décision, le tout empaqueté dans un seul exécutable.

<div align="center">

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · **[Français](README.fr.md)** · [Deutsch](README.de.md) · [Español](README.es.md) · [Português](README.pt.md) · [العربية](README.ar.md)

</div>


| Élément | Valeur |
|---|---|
| Version du document | v1.0 |
| Plateforme | Windows 10 / 11 x64 |
| Pile technologique | Noyau Rust + coque de bureau Tauri 2 + frontend React/TypeScript + SQLite |
| Source de données | CLI `westock` (interface de cotation Tencent), fournie avec le paquet |
| Périmètre de la phase 1 | Recherche + backtest + trading simulé (interface de trading réel réservée, non implémentée) |
| Licence | MIT |

---

## Téléchargement et installation

Rendez-vous sur la **[page Releases](https://github.com/Michael522020/quantagent/releases)** et récupérez la v0.1.0 :

| Installeur | Taille | Remarques |
|---|---|---|
| `QuantAgent-0.1.0-x64-setup.exe` | 2.87 MiB | Recommandé. Assistant NSIS, chinois/anglais au choix, aucun droit d'administrateur requis |
| `QuantAgent-0.1.0-x64_zh-CN.msi` | 4.02 MiB | Assistant Windows Installer standard (chinois simplifié) |

Les deux installeurs offrent des fonctionnalités identiques — choisissez celui qui vous convient. Windows 11 embarque le runtime WebView2, aucune installation supplémentaire n'est donc nécessaire.

> Les installeurs ne portent pas de signature de code. SmartScreen peut signaler un « éditeur inconnu » au premier lancement — choisissez **Plus d'informations → Exécuter quand même**.

---

## Matrice des capacités

| Capacité | Description | Phase 1 | Emplacement |
|---|---|---|---|
| Collecte de données sur l'ensemble du marché | Univers de 5,581 titres A, barres journalières/minutaires, trois états financiers, flux de capitaux, secteurs, calendrier de cotation | ✅ | Vue Données |
| Recherche de facteurs | 9 familles d'indicateurs techniques + 4 familles fondamentales + **facteurs de sentiment (notes d'analystes / dépôts réglementaires / intensité des actualités)** + standardisation z-score + neutralisation par capitalisation | ✅ | Vue Facteurs |
| Backtest piloté par les événements | Six règles A intégrées : règlement T+1, limites de prix, couloir de prix, taille de lot d'ordre, suspension, ajustement ; commission/droit de timbre/frais de transfert | ✅ | Vue Backtest |
| Décisions multi-Agents | Débat parallèle à trois perspectives (haussier / baissier / risque) + agrégation, émettant des intentions de trade structurées | ✅ | Vue de suivi des décisions |
| Contrôle des risques déterministe | Huit portes de contrôle des risques, appliquées mécaniquement, **non contournables et non désactivables** | ✅ | Vue Risques |
| Trading simulé | Appariement des ordres à prix limité, partition des positions en T+1, conservation du registre, courbe d'équité | ✅ | Vue de suivi des décisions |
| Audit de la chaîne de décision | Traçabilité à quatre éléments + rejeu tick par tick + export du paquet d'audit | ✅ | Vue Conformité |
| **Signaux temps réel** | **Points d'achat/vente L1 à la milliseconde (marché entier de 500 titres ≤ 50 ms) + analyse IA L2 à la seconde (asynchrone) + affichage de la fraîcheur des données** | ✅ | Vue de suivi temps réel |
| **Noyau trilingue** | Orchestration Rust / jointure C ABI / calcul numérique C++, aller-retour FFI 52 ns, écart numérique mesuré de 0 | ✅ | Noyau |
| **Visuels de qualité terminal** | Style de terminal professionnel sombre, **rouge à la hausse / vert à la baisse pour les actions A**, chiffres tabulaires, surcharges de palette de graphiques, cartes de signaux à double encodage | ✅ | Global |
| Passage d'ordres en réel | Adaptateurs miniQMT / PTrade | ❌ Phase 2 | Trait réservé uniquement |

**Indicateurs clés** : démarrage à froid ≤ 3 s ; taille du paquet ≤ 25 MB ; pic de mémoire ≤ 2 GB ; occupation du disque ≤ 10 GB ; taille d'achat minimale 100 actions ; plafond de position par titre 0.20 (plafond strict 0.50).

### Accélération mesurée du noyau (2026-11-25, rapport complet dans `docs/research/性能实测报告_20261125.md`)

| Métrique | Mesure |
|---|---|
| Accélération de la couche de calcul (C++ vs Rust) | **4.9% ~ 11.3%** |
| Surcoût net inter-langages de la FFI | **2.18 ns/appel** (1.09 μs au total pour 500 titres) |
| **Gain perceptible par l'utilisateur, chemin temps réel** | **0.017 ms (0.0002%)** |
| **Gain perceptible par l'utilisateur, chemin backtest** | **0.025 ms (2.32%)** |
| Point d'équilibre | Il faut environ **14,500×** plus de calcul pour que le noyau rivalise avec la latence amont |

> Cohérence numérique : l'écart maximal entre les implémentations Rust et C++ est de **0.000e+00** (les deux couches peuvent se valider mutuellement).
> **Conclusion : une architecture à trois couches ne doit pas être construite pour « la vitesse » — elle doit être construite pour minimiser la surface `unsafe` et garder l'ABI portable.**

### Latence du chemin temps réel (mesurée, 2026-11-25)

| Étape | Rust | C++ | Assembleur écrit à la main | Remarques |
|---|---|---|---|---|
| Calcul des facteurs sur l'ensemble du marché (500 titres × 13 facteurs) | **1,810 μs** | 1,844 μs | — | Rust et C++ équivalents |
| Décision de signal sur l'ensemble du marché (500 titres) | **12 μs** | 6 μs | — | L'écart absolu est négligeable |
| Porte de contrôle des risques (appel unique) | **0.002 μs** | 0.002 μs | — | Parité |
| Mise à l'échelle z-score (200k itérations, même tâche) | — | **0.54 μs** | 1.13 μs | L'assembleur est **0.48× (2× plus lent)** — rejeté |
| Taille du binaire | **176 KB** | 281 KB | — | Rust est 37 % plus petit |
| Couche de signal L1 de bout en bout (données déjà en cache) | **≤ 50 ms** | Valeur cible |
| **Récupération des cotations (unique / lot de 20)** | **≈ 5,086 / 4,301 ms** | **Le goulot d'étranglement est en amont, non compressible** |
| Analyse IA L2 | 3–10 s | Latence physique d'inférence du LLM |

> Conclusion 1 : **le noyau est environ trois ordres de grandeur plus rapide que l'acquisition des données.** La capacité temps réel est donc positionnée comme « signaux à la milliseconde dans la fraîcheur du cache + analyse IA à la seconde », et non comme « bout en bout sous la seconde ».
> Conclusion 2 : **Rust et C++ sont équivalents en performance (à moins de 2 % près)**, et l'assembleur écrit à la main n'atteint que **0.48× du C++ compilé en `-O3` (2× plus lent)** — changer de langage ne déplace la latence de bout en bout que d'un millionième.
> Analyse complète dans `PRD.md` §19.5A ; code de benchmark dans `bench/bench.rs`.

---

## Architecture

```mermaid
graph TB
    subgraph UI["Coque de bureau Tauri (React + TypeScript)"]
        U1[Vue Données]
        U2[Vue Facteurs]
        U3[Vue Backtest]
        U4[Vue de suivi des décisions]
        U5[Vue Risques]
        U6[Vue Conformité]
    end

    subgraph CORE["Noyau quantitatif Rust"]
        S1[data<br/>client westock + cache + instantané]
        S2[factor<br/>calcul des facteurs + section transversale]
        S3[backtest<br/>moteur piloté par les événements]
        S4[agent<br/>3 agents parallèles + agrégation du débat]
        S5[risk<br/>8 portes de contrôle des risques]
        S6[paper<br/>appariement simulé + registre]
        S7[audit<br/>traçabilité de la chaîne de décision + rejeu]
        S8[store<br/>couche de persistance SQLite]
    end

    subgraph EXT["Externe"]
        E1[westock.exe<br/>données de marché]
        E2[Service LLM<br/>compatible OpenAI]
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

**Règles d'or des dépendances** (détails dans `CONTRACT.md` §1.2) :

- Seul `risk` peut décider si une intention est exécutable
- Seul `audit` peut écrire les journaux d'audit
- Seul `data` peut lancer `westock`
- Seul `agent` peut appeler le LLM
- Le backtest et le trading simulé partagent une unique `execute_fill`

---

## Flux principaux

### Des données au rapport de backtest

```mermaid
flowchart TD
    A[Soumettre une requête de backtest] --> B[Valider les paramètres]
    B -->|invalide| B1[Retourner une erreur<br/>le moteur n'est pas lancé]
    B -->|valide| C[Vérifier la couverture du cache]
    C -->|lacune détectée| D[Récupération incrémentale]
    D -->|échec| D1[Conserver le point de reprise<br/>poursuivre avec les données existantes]
    D -->|succès| E[Calculer les facteurs]
    D1 --> E
    E --> F[Standardisation et neutralisation en section transversale]
    F --> G[Boucle pilotée par les événements]
    G --> H{Signal de vente ?}
    H -->|oui| I{Quantité vendable en T+1 suffisante ?}
    I -->|non| I1[Reporter au jour de séance suivant]
    I -->|oui| J{Bloqué à la limite de hausse ?}
    J -->|oui| J1[Aucune exécution<br/>comptée comme non exécutée]
    J -->|non| K[Apparier l'exécution et facturer les frais]
    H -->|non| L{Signal d'achat ?}
    L -->|oui| M{Prix dans la fourchette ?}
    M -->|non| M1[Aucune exécution]
    M -->|oui| N[Lot entier + contrôle des fonds]
    L -->|non --> O[Avancer la chronologie]
    N -->|fonds insuffisants| N1[Ignorer]
    N -->|validé| K
    I1 --> O
    J1 --> O
    M1 --> O
    N1 --> O
    K --> O
    O --> P{Terminé ?}
    P -->|non| G
    P -->|oui| Q[Indicateurs de performance]
    Q --> R[Rapport + détail tick par tick]
```

### De la décision de l'Agent à l'exécution simulée

```mermaid
flowchart TD
    A[Déclencher la décision] --> B[Construire le contexte]
    B --> C[Figer l'instantané des données<br/>générer snapshot_id]
    C --> D[3 agents en parallèle]
    D --> E1[Haussier]
    D --> E2[Baissier]
    D --> E3[Perspective risque]
    E1 --> F[Agrégation du débat]
    E2 --> F
    E3 --> F
    F --> G{Écart de confiance > 0.3 ?}
    G -->|oui| G1[Intention d'attente]
    G -->|non| H[Intention de trade]
    G1 --> I[Validation de l'intention]
    H --> I
    I -->|le raisonnement ne cite aucune métrique| I1[Rejet]
    I -->|facteur non enregistré| I2[Rejet]
    I -->|validé| J[Portes de contrôle des risques]
    I1 --> N[Écrire l'enregistrement de décision<br/>traçabilité à quatre éléments]
    I2 --> N
    J --> K{Décision}
    K -->|rejet| K1[Enregistrer l'événement de risque<br/>écrire le motif de rejet]
    K -->|réduction| K2[Enregistrer les valeurs avant/après]
    K -->|autorisation| L[Générer l'ordre]
    K1 --> N
    K2 --> L
    L --> M[Appariement simulé]
    M --> O[Mettre à jour le registre et l'équité]
    O --> N
    N --> P[Affichage en temps réel dans l'interface]
```

---

## Diagrammes de séquence

### Interaction complète d'une décision d'Agent

```mermaid
sequenceDiagram
    participant UI as Frontend
    participant AG as Orchestration des agents
    participant DS as Service de données
    participant ST as Couche d'audit
    participant RG as Portes de contrôle des risques
    participant PP as Trading simulé
    participant LLM as Service LLM

    UI->>AG: agent.trigger_decision(strategy_id)
    AG->>DS: cotations + facteurs + positions + trésorerie
    DS-->>AG: contexte de décision
    AG->>ST: create_snapshot(context) → snapshot_id
    ST-->>AG: snapshot_id
    AG->>AG: figer le contexte, lier prompt_version

    par Agent haussier
        AG->>LLM: requête (prompt haussier + contexte expurgé)
        LLM-->>AG: raisonnement + confiance
    and Agent baissier
        AG->>LLM: requête (prompt baissier + contexte expurgé)
        LLM-->>AG: raisonnement + confiance
    and Agent risque
        AG->>LLM: requête (prompt risque + contexte expurgé)
        LLM-->>AG: raisonnement + confiance
    end

    AG->>AG: agréger le débat (écart de confiance > 0.3 → attente)
    AG->>AG: valider l'intention (liste blanche de facteurs + références métriques)
    AG->>RG: evaluate(intent, account, thresholds)
    RG-->>AG: Pass / Trim / Reject
    AG->>ST: écrire session + traces + intent + chaîne de risque
    ST-->>AG: tracé
    alt risque autorisé ou réduit
        AG->>PP: exécuter l'ordre
        PP-->>AG: résultat d'exécution
        PP->>ST: écrire l'ordre et l'exécution
    end
    AG-->>UI: DecisionResult
    UI-->>AG: s'abonner au flux EVENT_*
```

### Le backtest et le trading simulé partagent une implémentation d'exécution

```mermaid
sequenceDiagram
    participant BT as Moteur de backtest
    participant PA as Trading simulé
    participant FX as execute_fill (partagé)
    participant AC as Account

    BT->>FX: execute_fill(order, bar, account)
    PA->>FX: execute_fill(order, bar, account)
    Note over FX: implémentation unique<br/>T+1 + limites de prix + lot entier + frais
    FX->>AC: apply_fill (transaction atomique)
    AC-->>FX: positions et trésorerie mises à jour
    FX-->>BT: FillOutcome
    FX--->PA: FillOutcome
```

---

## Pipeline d'entrée / sortie

```mermaid
flowchart LR
    subgraph IN["Entrée"]
        I1[Action utilisateur<br/>pool de titres / paramètres / seuils]
        I2[westock.exe<br/>sortie JSON]
        I3[Réponse du LLM<br/>JSON]
    end

    subgraph PROC["Traitement"]
        P1[Couche de validation]
        P2[Couche de service des données]
        P3[Moteur de facteurs]
        P4[Moteur d'événements]
        P5[Orchestration des agents]
        P6[Portes de contrôle des risques]
        P7[Appariement et registre]
    end

    subgraph OUT["Livrables"]
        O1[Cache de cotations<br/>Parquet]
        O2[Valeurs de facteurs<br/>SQLite]
        O3[Rapport de backtest<br/>CSV / HTML]
        O4[Intention de trade<br/>enregistrement de décision]
        O5[Ordres et exécutions]
        O6[Courbe d'équité]
        O7[Paquet d'audit<br/>ZIP]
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

| Entrée | Couche de validation | Livrable | Destination |
|---|---|---|---|
| Code de titre | Expression régulière `^(sh\|sz\|bj)\d{6}$` | Métadonnées du titre | Table `symbols` |
| Nom | Longueur ≤ 32, jeu de caractères restreint ; ne choisit jamais automatiquement parmi plusieurs candidats | Liste de candidats | Interface |
| Pool de titres | Les codes d'indice ou de secteur doivent d'abord être résolus avec succès | Liste des titres composants | Table `symbols` |
| Paramètres de backtest | Plage de dates, capital initial, liste blanche d'identifiants de facteurs | Tâche de backtest | `backtest_runs` |
| Seuils de risque | Plage de valeurs + contrôle du plafond strict + rejet des champs de « désactivation » | Version des seuils | `risk_thresholds` (tracé dans `audit_log`) |
| JSON amont | Validation du schéma serde | Données de marché | `bars_daily` / fichiers de cache |
| Réponse du LLM | Analyse JSON + liste blanche de facteurs + références métriques obligatoires | Intention de trade | `agent_traces` / `trade_intents` |
| Chemin d'export | Normalisation + vérification du répertoire autorisé | Fichier exporté | Répertoire choisi par l'utilisateur |

---

## Arborescence et volumes de données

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

**Volumes de données à l'exécution** (`<user data dir>/QuantAgent/`) :

| Chemin | Contenu | Niveau de sauvegarde |
|---|---|---|
| `cache/` | Caches de cotations et de facteurs | L2 (reconstituable) |
| `quantagent.db` | Base SQLite principale (ordres, exécutions, positions, décisions) | L0 (critique) |
| `snapshots/` | Instantanés des données de décision | L0 (critique) |
| `audit/` | Archives d'audit | L0 (critique) |
| `logs/` | Journaux rotatifs (90 jours) | L3 (reconstituable) |
| `config/` | Configuration des stratégies et versions des prompts | L1 (important) |

> La clé API du LLM est stockée dans le Gestionnaire d'identification Windows et n'atteint jamais le disque.

---

## Commandes courantes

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

> Identifiants de stratégie : `ma-cross` / `turtle` / `granville` / `darvas` / `elder-dual` / `canslim-tech` / `all`.
> Les motifs de silence sont affichés par catégorie après le tableau de comparaison (données insuffisantes / condition non déclenchée / blocage par le contrôle des risques) — jamais de supposition.

> **La première récupération par plage est lente** : l'interface amont impose un surcoût fixe de 20 à 55 s par appel (mesuré, largement indépendant du volume de données). Le backtest/la synchronisation récupèrent les données par segments de 180 jours, en stockant chaque segment dès qu'il arrive et en sautant ceux déjà couverts par le cache — **la première exécution prend environ 1 à 3 minutes, tandis que les réexécutions ne comblent que les trous et se terminent généralement en quelques secondes**. Si l'amont échoue de façon transitoire, les segments déjà stockés sont conservés : il suffit donc de relancer pour reprendre où l'exécution s'était arrêtée.

## Compilation et empaquetage

Le noyau numérique C++ se compile avec la chaîne d'outils MSVC complète sous Windows : l'environnement MSVC doit donc être initialisé au préalable (exécutez la combinaison `vcvars64.bat && cargo ...` dans un terminal classique) :

```bat
cd /d <project root>
call "<VS install dir>\VC\Auxiliary\Build\vcvars64.bat"
cargo test
cargo build -p quantagent-cli
npx tauri build
```

Livrables :

- CLI : `target/debug/quantagent.exe` (ou `target/release/` avec `--release`)
- Installeurs de bureau : `src-tauri/target/release/bundle/msi/*.msi` et `src-tauri/target/release/bundle/nsis/*-setup.exe`
- La première session d'empaquetage télécharge les chaînes d'outils WiX / NSIS et nécessite un accès à Internet

Taille des installeurs et temps de démarrage (mesurés sur v0.1.0) :

| Métrique | Valeur |
|---|---|
| Installeur NSIS | 2.87 MiB |
| Installeur MSI | 4.02 MiB |
| Exécutable portable | 10.70 MiB |
| Apparition de la fenêtre principale native | 48 ~ 157 ms |
| Stabilisation du chargement du frontend | ≈ 9.2 s (inclut la première initialisation de WebView2 et le chargement des données par le backend) |

Reproduisez la mesure de démarrage : `powershell -ExecutionPolicy Bypass -File scripts\measure_startup.ps1`

Les icônes sont générées par `python scripts/make_icon.py` (image maître 1024×1024), puis déclinées dans toutes les tailles via `npx tauri icon build/icon-src.png -o src-tauri/icons`.

---

## Configuration

| Clé | Valeur par défaut | Description |
|---|---|---|
| `data.concurrency` | 4 | Concurrence de la collecte de données (maximum 8) |
| `data.timeout_ms` | 30000 | Délai d'attente des appels amont |
| `agent.endpoint` | *à remplir* | URL du point de terminaison compatible OpenAI |
| `agent.model` | *à remplir* | Nom du modèle |
| `agent.temperature` | 0.2 | Température basse pour la stabilité |
| `agent.timeout_ms` | 40000 | Délai d'attente par agent |
| `agent.max_tokens` | 2000 | Nombre maximal de jetons par réponse |
| `risk.single_position_max` | 0.20 | Plafond de position par titre (plafond strict 0.50) |
| `risk.total_position_max` | 0.80 | Plafond de position total journalier |
| `risk.max_trades_per_day` | 20 | Nombre maximal de trades par jour |
| `risk.max_amount_per_order` | 50000 | Montant maximal par ordre (CNY) |
| `backtest.initial_cash` | 1000000 | Capital initial |
| `audit.retention_days` | 1095 | Jours de conservation des audits |

> La source unique de vérité des paramètres est `PRD.md` §19.12.

---

## Dépannage

| Symptôme | Ordre de diagnostic | Cause | Action |
|---|---|---|---|
| **Démarrage lent ou écran blanc** | ① Vérifier `logs/` pour `EV_DATA_FETCH_*` ② Vérifier si le processus est bloqué sur l'indexation du cache ③ Vérifier l'usage de la mémoire | Index de cache trop volumineux / WebView2 manquant | Vider `cache/` et reconstruire l'index ; confirmer que le WebView2 Runtime est installé |
| **Échec de la récupération des données** | ① Lire le code d'erreur ② `UPSTREAM_TIMEOUT` → réduire la concurrence ③ `UPSTREAM_SCHEMA` → conserver un échantillon et comparer les champs amont ④ `UPSTREAM_RATE_LIMIT` → attendre 30 s | Délai d'attente amont / changement d'interface / limitation de débit | Réduire `data.concurrency` ; en cas d'erreur de schéma, capturer un échantillon et signaler `EV_DATA_FETCH_FAIL` |
| **Le résultat du backtest diffère de la dernière exécution** | ① Relancer avec des paramètres identiques ② Vérifier si `EV_BACKTEST_NONDET` s'est déclenché ③ Chercher des sources non déterministes | Graine aléatoire non fixée / temps non gelé | Consulter `CONTRACT.md` §13 CT-10 ; l'aléatoire doit utiliser une graine fixe |
| **L'Agent ne produit aucune intention** | ① Lire les avertissements de `agent.list_sessions` ② Vérifier `truncated` dans les traces ③ Compter les `INTENT_INVALID_REASONING` | Raisonnement sans références métriques / réponse tronquée / divergence haussier-baissier trop forte | Vérifier que le prompt exige des citations de facteurs ; si nécessaire, réduire les conflits de `agent.max_tokens` ou passer à l'évaluation rapide par Agent unique |
| **La porte de contrôle des risques bloque à tort** | ① Lire la règle dans `risk.list_events` ② Comparer les valeurs avant et après réduction ③ Confirmer la version des seuils | Seuil trop serré / seuil modifié | Confirmer la version actuelle des seuils avant d'ajuster ; les décisions historiques conservent leur instantané de seuils d'origine |
| **Le registre du trading simulé ne s'équilibre pas** | ① Lire les événements `EV_FILL` ② Contrôler les positions en V-1 ③ Contrôler la trésorerie en V-2 | Transaction non atomique / interruption en cours de route | Réinitialiser avec `paper.reset_account` puis relancer (exige une seconde confirmation) |
| **Un élément manque dans la chaîne d'audit** | ① Lire `audit.get_health` ② Identifier le type de champ manquant ③ Chercher `EV_AUDIT_WRITE_FAIL` | Instantané expiré / raisonnement non archivé / échec d'écriture d'audit | Les échecs d'écriture d'audit annulent la décision (F-3) ; le cas « décision prise mais rien de tracé » ne doit jamais survenir |
| **exe de plus de 25 Mo** | ① Exécuter `cargo build --release` et inspecter le livrable ② Contrôler les dépendances du frontend ③ Contrôler les ressources image | Dépendances non élaguées / ressources non compressées | Supprimer les dépendances frontend inutilisées, convertir les images en SVG |
| **Le texte chinois s'affiche en caractères illisibles** | ① Vérifier l'encodage du fichier ② Vérifier le CSV exporté | Encodage incompatible | Le CSV utilise UTF-8 avec BOM |

**Règle d'or du diagnostic** : classer d'abord, agir ensuite. L'ordre de diagnostic de chaque ligne ci-dessus *est* l'ordre de limitation des dégâts — ne sautez aucune étape pour commencer à régler les paramètres.

---

## Carte de la documentation

| Document | Contenu | Quand le lire |
|---|---|---|
| `docs/PRD.md` | Exigences produit + conception technique (chapitres 1 à 16 : produit, 17 à 26 : technique) | Pour comprendre ce qui est construit et comment |
| `docs/技术方案.md` | Miroir figé de la conception technique | Traçabilité des revues historiques (le PRD fait foi) |
| `docs/实施计划.md` | Jalons, tableau des tâches, tableau de contrôle des dépendances, garde-fous | Planification et exécution |
| `docs/API.md` | Contrats des commandes IPC, dictionnaire des codes d'erreur, points de permission, flux d'événements | Intégration frontend/backend |
| `docs/CONTRACT.md` | Règles d'or des dépendances, machines à états, règles fail-closed, invariants, contrats de test | **À lire avant d'écrire du code** |
| `docs/research/竞品分析与合规调研底稿.md` | Recherche brute sur la concurrence et la conformité (avec URLs sources) | Vérifier les fondements de `PRD.md` §1.3 et §16.5 |
| `docs/research/性能实测报告_20261125.md` | **Rapport complet des performances du noyau** (couche de calcul / FFI / bout en bout) | Vérifier les chiffres réels de « combien plus rapide » |
| `docs/design/视觉设计规范.md` | **Spécification visuelle du terminal financier** (palette / typographie / graphiques / composants / accessibilité) | Pendant l'implémentation du frontend |
| `docs/research/WindowsSDK缺失诊断报告.md` | **Rapport de diagnostic du SDK Windows** (conclusion : installé, non manquant) | Lors du dépannage de la chaîne d'outils |
| `docs/research/实施交付报告_20261201.md` | **Rapport de livraison** (M0~M2 + risque M4, 91 tests au vert) | Comprendre le périmètre livré et les défauts connus |
| `docs/research/实施交付报告_M3-M6_20261201.md` | **Rapport de livraison M3~M6** (reprise après sinistre des clés + six vues + audit, 167 tests au vert) | Comprendre le périmètre de cette itération et les limites connues |
| `docs/research/测试报告.md` | **Rapport de test — référence actuelle** (167 tests au vert / exécution bout-en-bout des six stratégies / mesures de latence amont / limites connues) | Vérifier les décomptes de tests et les derniers résultats de validation |
| `prompts/` | Jeu de prompts Cursor (par étapes, copiables indépendamment) | Lors de l'implémentation avec Cursor |
| `.cursor/rules/` | Règles Cursor toujours actives (contraintes communes) | Les règles s'appliquent automatiquement avec le code |
| `bench/` | Benchmarks de performance du noyau (Rust / C++ / assembleur, reproductibles) | Vérifier les chiffres de `PRD.md` §18.2 et §19.5A |
| `bench/suite/` | **Suite de benchmarks complète** (suite / e2e / ffi_precise) | Reproduire `docs/research/性能实测报告_20261125.md` |
| `.cursor/rules/25-financial-visual.mdc` | Règles visuelles financières obligatoires | Appliquées automatiquement dès qu'on touche au frontend |
| `bench/mixed/` | **Prototype trilingue** (frontière C ABI + calcul C++ + chemin chaud C + orchestration Rust) | Vérifier la conception en couches et le surcoût FFI de `PRD.md` §18.2 |
| `scripts/check_docs_consistency.py` | Vérificateur de cohérence documentaire (cinq couches : références / sémantique / chiffres / numérotation unique / traçabilité) | À exécuter une fois après la modification des documents |
| `scripts/audit_docs.py` | **Audit complet de la documentation** (parité des effectifs / références aux prompts / couverture des AC / cohérence des règles / mots interdits / complétude structurelle) | À exécuter une fois avant la livraison |
| `scripts/check_i18n_readme.py` | **Vérificateur de cohérence i18n des README** (liens / structure / nombres / symboles sur les dix versions linguistiques) | À exécuter après toute modification d'un `README.*.md` |

> **Référence actuelle : 167 tests au vert.** Les deux rapports de livraison ci-dessus sont des instantanés historiques de jalons antérieurs (91 tests pour M0~M2+M4, 167 pour M3~M6) — `docs/research/测试报告.md` fait foi.

---

## État actuel

**La v1.0 est implémentée et exécutable** : jeu de documents, code, tests et coque de bureau sont terminés de bout en bout.

| Domaine | Statut |
|---|---|
| Définition des exigences | ✅ Terminé (y compris analyse concurrentielle et recherche de conformité) |
| Conception technique | ✅ Terminé |
| Plan d'implémentation | ✅ Terminé (133 homme-jours / 8 jalons / 61 tâches + 3 paquets incrémentaux) |
| API et contrats d'ingénierie | ✅ Terminé |
| Jeu de prompts Cursor | ✅ Terminé (20 prompts par étapes + 5 règles toujours actives) |
| Contrôle de cohérence documentaire | ✅ Les cinq couches passent (L1 références / L2 sémantique / L3 chiffres / L4 numérotation unique / L5 traçabilité) |
| Audit complet de la documentation | ✅ Réussi (`scripts/audit_docs.py`, six catégories d'audit) |
| Chaîne d'outils Rust | ✅ rustc 1.100.0 installé (fonctionnement vérifié en local) |
| Benchmarks de performance | ✅ Mesurés (`bench/`, comparaison Rust/C++/assembleur, 2026-11-25) |
| Prototype trilingue | ✅ Opérationnel (`bench/mixed/`, validation de bout en bout + surcoût FFI 52 ns) |
| Implémentation du code | ✅ M0 ~ M6 livrés + paquet incrémental M7 « quatre écoles » |
| Tests | ✅ 167 tests au vert (unitaires 139 / déterminisme 8 / FFI 3 / données réelles 3 / risque M7 6 / stratégies M7 8) |
| Bureau | ✅ Tauri 2 + React compilé, exe ≈ 15 MB, lancement vérifié |
| Bibliothèque de stratégies | ✅ Six stratégies (croisement de moyennes mobiles / Tortue / Granville / Darvas / approximation du double filtre d'Elder / sous-ensemble technique CANSLIM) |
| Contrôle des risques | ✅ Huit portes (dont risque de 2 % par trade d'Elder et coupe-circuit mensuel de 6 %), fail-closed |
| Récupération des données | ✅ Plages de dates prises en charge (`--start/--end`), stratégies long terme utilisables |

### Limites connues

1. **Le trading réel n'est pas implémenté** : P0 s'arrête au trading simulé ; le trait `Broker` ne définit que l'interface (`PRD.md` §7.7).
2. **Aucune planification intraday** : les déclencheurs de décision sont manuels et post-clôture ; la planification intraday relève de P1.
3. **Source de données unique** : si `westock` seul ne suffit pas à la couverture, activez le paquet incrémental M3.5 (adaptateur de deuxième source de données).
4. **Le trading simulé utilise un registre local** : lorsqu'il coexiste avec l'interface de trading simulé intégrée à `westock`, le registre local fait foi.
5. **Le coût du LLM n'est pas quantifié** : le coût par tour des trois agents parallèles devra être ajouté au tableau de décision après la mesure du M3.
6. **La chaîne de licence des sources de données reste à vérifier** : avant P1, confirmer si les données `westock` proviennent d'un prestataire agréé de licences d'informations de marché (`PRD.md` §16.5 CP-5).
7. **Documents de conformité en attente** : l'auto-description du logiciel et l'export du rapport de conformité exigés pour la diligence du courtier sont construits en P0 (condition d'entrée P1, voir FR-8.5).
8. **Plancher de latence des données de 4 à 5 s** : l'interface de cotation amont présente une latence médiane mesurée d'environ 5 s et aucun canal push ; la latence de bout en bout dans les scénarios temps réel est donc bornée par l'intervalle d'interrogation (30 s par défaut). Une latence sous la seconde exigerait un service de données de marché de niveau 2, hors périmètre d'une architecture de bureau mono-machine.
9. **Aucune donnée au niveau du tick** : la granularité la plus fine en amont est la barre intraday d'une minute ; les décisions de signal au niveau du tick sont impossibles.

---

## Avertissement

Ce logiciel est un outil personnel de recherche quantitative et de trading simulé. **Il ne constitue pas un conseil en investissement et ne promet aucun rendement.** Tous les résultats de backtest sont des simulations fondées sur des données historiques et ne représentent pas les performances futures. Le trading réel comporte des risques, et le trading programmatique doit respecter les exigences réglementaires applicables. Les utilisateurs doivent exercer leur propre jugement et en assumer toutes les conséquences. Investir comporte des risques ; décidez avec prudence.
