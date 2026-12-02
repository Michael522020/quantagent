//! QuantAgent 命令行工具。
//!
//! 用途：批量回测、数据同步、自检。桌面端（Tauri）之外的另一入口。
//!
//! 所有用户可见文案为简体中文。

use anyhow::{Context, Result};
use chrono::{Local, NaiveDate};
use quantagent_core::agent::llm::{LlmClient, LlmConfig};
use quantagent_core::agent::orchestrator::{
    AgentOrchestrator, DecisionContext, MarketBrief, PromptRegistry,
};
use quantagent_core::backtest::{
    export_csv, export_html, BacktestConfig, BacktestEngine, CanslimTechStrategy,
    DarvasStrategy, ElderDualStrategy, FactorTableByDate, GranvilleStrategy, MaCrossStrategy,
    QuoteSnapshot, QuoteTableByDate, Strategy, TurtleStrategy,
};
use quantagent_core::data::{Cache, DailyBar, SentimentCollector, WestockClient};
use quantagent_core::paths::{
    data_dir, save_equity_curve, save_risk_decisions, EquityCurveSnapshot, EquityPoint,
    RiskDecision, RiskDecisionSnapshot,
};
use quantagent_core::secret::SecretStore;
use quantagent_core::store::Store;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

/// 单段拉取的超时。实测上游调用有 20~55s 的固定开销（与数据量关系不大），
/// 90s 留足余量；分段（180 天/段）+ 缓存跳段让多次运行可续传。
/// 分段客户端的重试上限为 1（见下），避免「超时 × 重试 × 分段」叠成十几分钟。
const RANGE_TIMEOUT_SECS: u64 = 90;
/// 分段长度（自然日）。180 天约对应 120 个交易日。
const RANGE_CHUNK_DAYS: i64 = 180;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("help");

    match cmd {
        "version" => cmd_version(),
        "selftest" => cmd_selftest(),
        "factors" => cmd_factors(),
        "sync" => cmd_sync(&args),
        "backtest" => cmd_backtest(&args),
        "sentiment" => cmd_sentiment(&args),
        "agent" => cmd_agent(&args),
        _ => {
            print_help();
            Ok(())
        }
    }
}

fn print_help() {
    println!("QuantAgent 命令行工具");
    println!();
    println!("用法：quantagent <命令> [参数]");
    println!();
    println!("命令：");
    println!("  version                     显示版本与数值内核 ABI 版本");
    println!("  selftest                    执行数值层端到端自检");
    println!("  factors                     用内置行情演示因子计算");
    println!("  sync <代码...> [--start <起>] [--end <止>]  拉取日线并缓存（默认近 3 年）");
    println!("  backtest <代码> <起始> <结束> [单笔上限] [--strategy <id>]  回测并导出报告");
    println!("             --strategy 可选：ma-cross / turtle / granville / darvas / elder-dual / canslim-tech / all");
    println!("  sentiment <代码>            拉取研报与公告");
    println!("  agent <代码>                运行三 Agent 研判并输出聚合决策");
    println!();
    println!("示例：");
    println!("  quantagent sync sh600519 sz000651");
    println!("  quantagent sync sh600519 --start 2024-01-01 --end 2026-12-02");
    println!("  quantagent backtest sh600519 2024-01-01 2026-11-01");
    println!("  quantagent backtest sh600519 2026-07-01 2026-12-01 200000");
}

fn cmd_version() -> Result<()> {
    println!("QuantAgent 命令行工具 v{}", quantagent_core::version());
    println!("数值内核 ABI 版本：{}", quantagent_core::ffi::Kernel::abi_version());
    Ok(())
}

fn cmd_selftest() -> Result<()> {
    println!("正在执行数值层自检……");
    quantagent_core::ffi::Kernel::selftest()?;
    println!("数值层自检通过。");
    Ok(())
}

fn cmd_factors() -> Result<()> {
    let n = 240usize;
    let mut seed = 42u64;
    let mut rnd = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f64) / ((1u64 << 31) as f64)
    };
    let mut closes = Vec::with_capacity(n);
    let mut volumes = Vec::with_capacity(n);
    let mut highs = Vec::with_capacity(n);
    let mut lows = Vec::with_capacity(n);
    let mut price = 100.0;
    for _ in 0..n {
        let o = price;
        let c = (price * (1.0 + (rnd() - 0.5) * 0.02)).max(0.01);
        highs.push(o.max(c) * (1.0 + rnd() * 0.005));
        lows.push(o.min(c) * (1.0 - rnd() * 0.005));
        closes.push(c);
        volumes.push(1000.0 + rnd() * 10000.0);
        price = c;
    }

    let fv = quantagent_core::factor::compute(&closes, &volumes, &highs, &lows)
        .ok_or_else(|| anyhow::anyhow!("因子计算失败"))?;

    println!("因子计算结果（{} 根 1 分钟 K 线）：", n);
    for (name, value) in quantagent_core::FACTOR_LAYOUT.iter().zip(fv.values.iter()) {
        println!("  {name:<14} {value:>12.6}");
    }
    Ok(())
}

/// 数据目录。
/// 从上游 K 线 JSON 解析出日线。
fn parse_klines(value: &serde_json::Value) -> Vec<DailyBar> {
    let items: Vec<serde_json::Value> = match value {
        serde_json::Value::Array(a) => a.clone(),
        serde_json::Value::Object(o) => o
            .get("data")
            .or_else(|| o.get("items"))
            .or_else(|| o.get("klines"))
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default(),
        _ => Vec::new(),
    };

    let mut bars: Vec<DailyBar> = items
        .iter()
        .filter_map(|it| {
            let date = it
                .get("date")
                .or_else(|| it.get("time"))
                .and_then(|v| v.as_str())?;

            // **上游字段名兼容**：收盘价在不同版本/接口下可能是
            // `close` 或 `last`（实测 westock kline 用的是 `last`）。
            // 读错字段名会让所有价格为 0，回测全盘失败却不易察觉。
            let num = |keys: &[&str]| -> Option<f64> {
                for k in keys {
                    if let Some(v) = it.get(*k).and_then(|v| v.as_f64()) {
                        return Some(v);
                    }
                }
                None
            };

            let dt = NaiveDate::parse_from_str(
                date.split_whitespace().next().unwrap_or(date),
                "%Y-%m-%d",
            )
            .ok()?;

            let close = num(&["close", "last", "price", "close_price"])?;
            if close <= 0.0 {
                return None; // 无效价格，直接丢弃
            }

            Some(DailyBar {
                trade_date: dt,
                open: num(&["open"]).unwrap_or(close),
                high: num(&["high"]).unwrap_or(close),
                low: num(&["low"]).unwrap_or(close),
                close,
                volume: num(&["volume", "vol"]).unwrap_or(0.0),
                amount: num(&["amount", "turnover"]),
            })
        })
        .collect();

    // **上游返回的日线是倒序（最新在前）**，必须排序为升序。
    // 否则回测的「昨日收盘价」「因子窗口」「T+1 推进」全部错乱。
    bars.sort_by_key(|b| b.trade_date);
    bars
}

/// 按时间段分段拉取日线并入库。
///
/// 设计动机：
/// - 大区间单次请求慢（实测 1.5 年约 49s），分段后每段几十秒内返回；
/// - 已被本地缓存覆盖的段直接跳过——多次运行只补缺口；
/// - 中途某段失败不影响已入库的段（逐段 upsert）。
fn fetch_daily_range(
    client: &WestockClient,
    cache: &mut Cache,
    symbol: &str,
    start: NaiveDate,
    end: NaiveDate,
) -> Result<usize> {
    let mut total = 0usize;
    let mut seg_start = start;
    while seg_start <= end {
        let seg_end = (seg_start + chrono::Duration::days(RANGE_CHUNK_DAYS - 1)).min(end);
        if cache.covers(symbol, seg_start, seg_end).unwrap_or(false) {
            println!(
                "  {} ~ {}：缓存已覆盖，跳过",
                seg_start, seg_end
            );
        } else {
            let s = seg_start.format("%Y-%m-%d").to_string();
            let e = seg_end.format("%Y-%m-%d").to_string();
            let value = client
                .kline_range(symbol, "day", Some(&s), Some(&e), Some(5000))
                .with_context(|| format!("拉取 {symbol} 日线失败（{s} ~ {e}）"))?;
            let fetched = parse_klines(&value);
            if fetched.is_empty() {
                println!("  {s} ~ {e}：上游未返回数据");
            } else {
                let n = cache.upsert_daily(symbol, &fetched)?;
                total += n;
                println!("  {s} ~ {e}：取得 {} 条，入库 {n} 条", fetched.len());
            }
        }
        seg_start = seg_end + chrono::Duration::days(1);
    }
    Ok(total)
}

/// 取 `--flag value` 形式的参数值。
fn flag_value(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn cmd_sync(args: &[String]) -> Result<()> {
    // 剔除标志位与其取值，剩余即为标的列表
    let known_flags = ["--start", "--end"];
    let mut symbols: Vec<String> = Vec::new();
    let mut i = 2;
    while i < args.len() {
        let a = &args[i];
        if known_flags.contains(&a.as_str()) {
            i += 2; // 跳过标志位与取值
            continue;
        }
        if a.starts_with("--") {
            i += 1;
            continue;
        }
        symbols.push(a.clone());
        i += 1;
    }
    if symbols.is_empty() {
        print_help();
        return Ok(());
    }

    // 默认同步近 3 年（约 730 个交易日），支撑 MA200 / 52 周新高类策略
    let end = flag_value(args, "--end")
        .unwrap_or_else(|| Local::now().format("%Y-%m-%d").to_string());
    let start = flag_value(args, "--start").unwrap_or_else(|| {
        (Local::now().date_naive() - chrono::Duration::days(365 * 3))
            .format("%Y-%m-%d")
            .to_string()
    });
    println!("同步区间：{start} ~ {end}");

    let client = WestockClient::new()
        .with_timeout(std::time::Duration::from_secs(RANGE_TIMEOUT_SECS))
        .with_max_retries(1);
    let db_path = data_dir().join("quantagent.db");
    let store = Store::open(&db_path)?;
    let mut cache = Cache::new(store);

    let start_date = NaiveDate::parse_from_str(&start, "%Y-%m-%d")
        .with_context(|| format!("起始日期格式错误：{start}"))?;
    let end_date = NaiveDate::parse_from_str(&end, "%Y-%m-%d")
        .with_context(|| format!("结束日期格式错误：{end}"))?;

    for sym in &symbols {
        println!("正在同步 {sym} …");
        if let Err(e) = fetch_daily_range(&client, &mut cache, sym, start_date, end_date) {
            println!("  同步失败：{e}（已入库的段保留，可直接重跑续传）");
        }
    }

    let (total, syms) = cache.stats()?;
    println!();
    println!("缓存统计：{total} 条日线 / {syms} 只标的");
    println!("数据库位置：{}", db_path.display());
    Ok(())
}

fn cmd_backtest(args: &[String]) -> Result<()> {
    if args.len() < 5 {
        print_help();
        return Ok(());
    }
    let symbol = &args[2];
    let start = NaiveDate::parse_from_str(&args[3], "%Y-%m-%d")
        .with_context(|| format!("起始日期格式错误：{}", args[3]))?;
    let end = NaiveDate::parse_from_str(&args[4], "%Y-%m-%d")
        .with_context(|| format!("结束日期格式错误：{}", args[4]))?;

    // 可选：第 6 个参数为单笔最大金额（元）；以 -- 开头的是标志位（如 --strategy），跳过
    let mut config = BacktestConfig::default();
    if let Some(amount) = args.get(5).filter(|a| !a.starts_with("--")) {
        let v: f64 = amount
            .parse()
            .with_context(|| format!("单笔最大金额格式错误：{amount}"))?;
        if v <= 0.0 {
            anyhow::bail!("单笔最大金额必须为正数");
        }
        config.risk_limits.max_amount_per_order = v;
    }

    // 数据获取：优先读本地缓存（多次运行累积后可支持长周期回测），
    // 缓存未覆盖区间时拉取上游并入库累积。
    let db_path = data_dir().join("quantagent.db");
    let store = Store::open(&db_path)?;
    let mut cache = Cache::new(store);

    let cached = cache.covers(symbol, start, end).unwrap_or(false);
    let bars: Vec<DailyBar> = if cached {
        println!(
            "本地缓存已覆盖 {start} ~ {end}，直接读取（{}）",
            db_path.display()
        );
        cache.read_daily(symbol, Some(start), Some(end))?
    } else {
        let client = WestockClient::new()
            .with_timeout(std::time::Duration::from_secs(RANGE_TIMEOUT_SECS))
            .with_max_retries(1);
        println!("正在拉取 {symbol} 的历史行情（{start} ~ {end}，按 180 天分段）……");
        // 上游失败（超时/限流）不应直接判死：已入库的段保留，
        // 用已有缓存降级继续，缓存不足 30 条时再由下方统一报错并给出可操作建议。
        if let Err(e) = fetch_daily_range(&client, &mut cache, symbol, start, end) {
            println!("  上游拉取失败：{e}");
            println!("  尝试使用本地缓存继续（样本可能更短）……");
        }
        cache.read_daily(symbol, Some(start), Some(end))?
    };
    if bars.len() < 30 {
        anyhow::bail!(
            "区间内数据不足 30 条（实际 {} 条），无法计算因子。\n提示：① 若刚才提示「上游拉取失败/超时」，多为上游按区间回补较慢，可稍后重试或先跑 `sync <代码> --start <起> --end <止>` 入库；\n      ② 确认该标的在区间内正常交易（停牌/次新股样本稀少）；\n      ③ 适当放宽起止日期。",
            bars.len()
        );
    }

    // 构造行情与因子表
    let mut quotes = QuoteTableByDate::new();
    let mut factors = FactorTableByDate::new();

    for (i, b) in bars.iter().enumerate() {
        let prev_close = if i == 0 {
            b.open
        } else {
            bars[i - 1].close
        };
        quotes.insert(
            b.trade_date,
            BTreeMap::from([(
                symbol.clone(),
                QuoteSnapshot {
                    symbol: symbol.clone(),
                    trade_date: b.trade_date,
                    open: b.open,
                    high: b.high,
                    low: b.low,
                    close: b.close,
                    prev_close,
                    volume: b.volume,
                    price_ceiling: None,
                    price_floor: None,
                    is_suspended: false,
                    is_st: false,
                },
            )]),
        );

        // 计算截至当日的因子（MA5 / MA20）
        // 窗口不足时因子为 None（缺失即 None，不填 0）
        let mut f = BTreeMap::new();
        if i >= 20 {
            let closes: Vec<f64> = bars[..=i].iter().map(|x| x.close).collect();
            let n = closes.len();
            let ma5: f64 = closes[n - 5..].iter().sum::<f64>() / 5.0;
            let ma20: f64 = closes[n - 20..].iter().sum::<f64>() / 20.0;
            f.insert("ma_5".to_string(), Some(ma5));
            f.insert("ma_20".to_string(), Some(ma20));
        }
        factors.insert(b.trade_date, BTreeMap::from([(symbol.clone(), f)]));
    }

    let dates: Vec<NaiveDate> = bars.iter().map(|b| b.trade_date).collect();
    println!(
        "  风控：单票 {:.0}% / 单笔上限 {:.0} 元 / 单日上限 {:.0}%",
        config.risk_limits.single_position_max * 100.0,
        config.risk_limits.max_amount_per_order,
        config.risk_limits.total_position_max * 100.0
    );

    // 先保存初始资金与单笔上限（config 随后会被 move 进引擎），
    // 供基准计算、快照落库与对比模式诊断提示用。
    let initial_cash = config.initial_cash;
    let max_amount_per_order = config.risk_limits.max_amount_per_order;
    let engine = BacktestEngine::new(config);

    // --strategy <id>：默认 ma-cross；all = 多策略同区间对比（M7 T-55.8）
    let strategy_id = parse_strategy_arg(args).unwrap_or("ma-cross").to_string();
    if strategy_id == "all" {
        return run_all_strategies(
            &engine,
            "cli",
            &dates,
            &quotes,
            &factors,
            symbol,
            initial_cash,
            max_amount_per_order,
            end,
        );
    }
    let strategy = make_strategy(&strategy_id)?;
    let result = engine.run("cli", strategy.as_ref(), &dates, &quotes, &factors);

    println!();
    println!("=== 回测结果 ===");
    println!("  策略：{}", result.strategy_name);
    println!("  区间：{} ~ {}", dates[0], dates[dates.len() - 1]);
    println!("  成交笔数：{}", result.fill_count);
    println!("  已平仓交易：{}", result.performance.trade_count);
    println!("  未成交：{}", result.performance.unfilled_count);
    println!("  期末现金：{:.2}", result.final_cash);
    println!("  年化收益率：{}", result.performance.annualized_return.display());
    println!("  夏普比率：{}", result.performance.sharpe.display());
    println!("  最大回撤：{}", result.performance.max_drawdown.display());
    println!("  胜率：{}", result.performance.win_rate.display());

    // 导出报告
    let out_dir = data_dir().join("reports");
    std::fs::create_dir_all(&out_dir)?;
    let stamp = end.format("%Y%m%d");
    let csv_path = out_dir.join(format!("{symbol}_{stamp}_fills.csv"));
    let html_path = out_dir.join(format!("{symbol}_{stamp}_report.html"));
    export_csv(&result, &csv_path)?;
    export_html(&result, &html_path)?;
    println!();
    println!("  报告已导出：");
    println!("    {}", csv_path.display());
    println!("    {}", html_path.display());

    // ---- 落库运行结果快照（供桌面端读取真实数据） ----
    // 基准：首日买入并持有。benchmark = 初始资金 × (当日收盘 / 首日收盘)。
    let first_close = bars[0].close;
    let close_by_date: BTreeMap<NaiveDate, f64> = bars
        .iter()
        .map(|b| (b.trade_date, b.close))
        .collect();
    let points: Vec<EquityPoint> = result
        .equity_curve
        .iter()
        .map(|(date, equity)| {
            let benchmark = if first_close > 0.0 {
                initial_cash * close_by_date.get(date).copied().unwrap_or(first_close) / first_close
            } else {
                initial_cash
            };
            EquityPoint {
                date: date.to_string(),
                equity: *equity,
                benchmark,
            }
        })
        .collect();
    if let Err(e) = save_equity_curve(&EquityCurveSnapshot {
        strategy: result.strategy_name.clone(),
        points,
    }) {
        eprintln!("警告：净值曲线快照保存失败：{e}");
    }

    // 风控判定：从带「风控」原因的订单派生真实留痕。
    let mut risk_records = Vec::new();
    for order in result.orders.iter().filter(|o| {
        o.reason
            .as_deref()
            .map(|r| r.contains("风控"))
            .unwrap_or(false)
    }) {
        let (rule, action, detail) = parse_risk_reason(order.reason.as_deref().unwrap_or(""));
        risk_records.push(RiskDecision {
            time: order.created_date.to_string(),
            rule,
            action,
            detail,
        });
    }
    if let Err(e) = save_risk_decisions(&RiskDecisionSnapshot {
        records: risk_records,
    }) {
        eprintln!("警告：风控判定快照保存失败：{e}");
    }
    println!("  运行结果快照已落库，桌面端可读取真实净值/风控数据");

    Ok(())
}

/// 从订单原因文本解析风控三要素（规则 / 动作 / 详情）。
fn parse_risk_reason(reason: &str) -> (String, String, String) {
    let action = if reason.contains("拒绝") {
        "拒绝"
    } else if reason.contains("裁剪") {
        "裁剪"
    } else {
        "其他"
    };
    // 形如「风控[单笔金额上限]拒绝：委托 13.2 万 > 上限 5 万」
    let rule = reason
        .split('[')
        .nth(1)
        .and_then(|s| s.split(']').next())
        .unwrap_or("风控闸门")
        .to_string();
    let detail = reason.to_string();
    (rule, action.to_string(), detail)
}

fn cmd_sentiment(args: &[String]) -> Result<()> {
    if args.len() < 3 {
        print_help();
        return Ok(());
    }
    let symbol = &args[2];
    let client = WestockClient::new();
    let mut store = Store::open(data_dir().join("quantagent.db"))?;
    let collector = SentimentCollector::new(client);

    println!("正在拉取 {symbol} 的研报……");
    match collector.collect_reports(&mut store, symbol, 5, 50) {
        Ok(n) => println!("  研报入库 {n} 条"),
        Err(e) => println!("  研报拉取失败：{e}"),
    }
    println!("正在拉取 {symbol} 的公告……");
    match collector.collect_notices(&mut store, symbol, 5, 50) {
        Ok(n) => println!("  公告入库 {n} 条"),
        Err(e) => println!("  公告拉取失败：{e}"),
    }
    Ok(())
}

/// 三 Agent 研判：读取密钥（环境变量或 DPAPI 恢复的密钥环），
/// 基于本地缓存的行情与因子运行多头/空头/风控三方研判并输出聚合决策。
///
/// 密钥配置（二选一）：
///   1. 桌面端「设置」视图保存（DPAPI 加密落盘，本命令自动恢复）；
///   2. 环境变量 QUANTAGENT_LLM_KEY（仅本次运行内存态，不落盘）。
/// 可选覆盖：QUANTAGENT_LLM_BASE_URL、QUANTAGENT_LLM_MODEL、QUANTAGENT_PROMPTS。
fn cmd_agent(args: &[String]) -> Result<()> {
    if args.len() < 3 {
        print_help();
        return Ok(());
    }
    let symbol = args[2].clone();

    // ---- 1. 密钥 ----
    let secret_path = data_dir().join("secrets.json");
    let secrets = SecretStore::with_persistence(secret_path);
    let _ = secrets.restore(); // DPAPI 恢复；首次运行无文件，忽略
    if let Ok(key) = std::env::var("QUANTAGENT_LLM_KEY") {
        if !key.trim().is_empty() {
            secrets.set_primary("deepseek", key.trim());
        }
    }
    if secrets.next_credential("deepseek").is_none() {
        anyhow::bail!(
            "未找到可用的 LLM 密钥。两种配置方式：\n  1. 桌面端「设置」视图保存密钥（DPAPI 加密落盘）；\n  2. 运行前设置环境变量 QUANTAGENT_LLM_KEY（仅内存态，不落盘）。"
        );
    }

    // ---- 2. LLM 配置（环境变量可覆盖默认值）----
    let mut config = LlmConfig::default();
    if let Ok(u) = std::env::var("QUANTAGENT_LLM_BASE_URL") {
        if !u.trim().is_empty() {
            config.base_url = u.trim().to_string();
        }
    }
    if let Ok(m) = std::env::var("QUANTAGENT_LLM_MODEL") {
        if !m.trim().is_empty() {
            config.model = m.trim().to_string();
        }
    }

    // ---- 3. 提示词注册表 ----
    let prompts_dir = std::env::var("QUANTAGENT_PROMPTS")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("prompts/agent"));
    let registry = PromptRegistry::new(&prompts_dir);
    for name in ["agent_bull", "agent_bear", "agent_risk"] {
        let v = registry.latest_version(name);
        registry.load(name, v).map_err(|e| {
            anyhow::anyhow!(
                "加载提示词 {name}@{v} 失败：{e}\n请在项目根目录运行，或用 QUANTAGENT_PROMPTS 指定提示词目录。"
            )
        })?;
    }

    // ---- 4. 行情与因子（读本地缓存，不依赖网络）----
    let store = Store::open(data_dir().join("quantagent.db"))?;
    let cache = Cache::new(store);
    let all = cache.read_daily(&symbol, None, None)?;
    let bars: Vec<DailyBar> = if all.len() > 60 {
        all[all.len() - 60..].to_vec()
    } else {
        all
    };
    if bars.len() < 30 {
        anyhow::bail!(
            "本地缓存中 {symbol} 仅 {} 条日线（不足 30），请先运行 sync 或 backtest 累积数据",
            bars.len()
        );
    }
    let n = bars.len();
    let closes: Vec<f64> = bars.iter().map(|b| b.close).collect();
    let ma5: f64 = closes[n - 5..].iter().sum::<f64>() / 5.0;
    let ma20: f64 = closes[n - 20..].iter().sum::<f64>() / 20.0;
    let last = bars.last().expect("bars 非空已校验");
    let prev_close = bars[n - 2].close;
    let change_pct = if prev_close > 0.0 {
        (last.close / prev_close - 1.0) * 100.0
    } else {
        0.0
    };

    let mut market = BTreeMap::new();
    market.insert(
        symbol.clone(),
        MarketBrief {
            close: last.close,
            change_pct,
            volume: last.volume,
            turnover: last.amount.unwrap_or(0.0),
        },
    );
    let mut factors = BTreeMap::new();
    factors.insert(
        symbol.clone(),
        BTreeMap::from([
            ("ma_5".to_string(), Some(ma5)),
            ("ma_20".to_string(), Some(ma20)),
        ]),
    );

    let ctx = DecisionContext {
        snapshot_id: format!("cli-{}", Local::now().format("%Y%m%d%H%M%S")),
        trade_date: last.trade_date.to_string(),
        symbols: vec![symbol.clone()],
        market,
        factors,
        cash: 1_000_000.0,
        total_equity: 1_000_000.0,
        backtest_summary: None,
        market_overview: None,
    };

    // ---- 5. 运行三 Agent 并聚合 ----
    let llm = Arc::new(LlmClient::new(config, secrets));
    // 因子白名单必须与因子注册表（FACTOR_LAYOUT）一致。
    // 曾写死 ["ma_5","ma_20"]，导致 Agent 合法引用 rsi_14 / volatility_20 时
    // 被判「引用未登记因子」→ 意图整单丢弃 → 聚合永远输出「未能产出有效意图」。
    let known_metrics: Vec<String> = quantagent_core::FACTOR_LAYOUT
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let orch = AgentOrchestrator::new(llm, Arc::new(registry), known_metrics);
    println!(
        "正在运行三 Agent 研判（{symbol}，最新交易日 {}）……",
        ctx.trade_date
    );
    let traces = orch.run_all(&ctx);
    let decision = orch.aggregate(&symbol, &traces);

    println!();
    for t in &traces {
        if t.failed {
            println!(
                "· {}：失败（{}）",
                t.role.label(),
                t.error.as_deref().unwrap_or("未知错误")
            );
        } else {
            let brief: String = t.reasoning.chars().take(120).collect();
            println!(
                "· {}：置信度 {:.2}，耗时 {} ms",
                t.role.label(),
                t.confidence,
                t.elapsed_ms
            );
            println!("  推理摘要：{brief}…");
        }
    }

    println!();
    println!("=== 聚合决策 ===");
    println!("  标的：{}", decision.symbol);
    println!("  方向：{}", decision.side.label());
    println!("  目标权重：{:.1}%", decision.target_weight * 100.0);
    println!("  置信度：{:.2}", decision.confidence);
    if decision.turned_hold {
        println!("  注：多空分歧超过阈值，已自动转观望");
    }
    println!("  理由：{}", decision.reasoning);
    if !decision.cited_metrics.is_empty() {
        println!("  引用指标：{}", decision.cited_metrics.join("、"));
    }
    Ok(())
}

/// 解析 --strategy 参数值。
fn parse_strategy_arg(args: &[String]) -> Option<&str> {
    args.iter()
        .position(|a| a == "--strategy")
        .and_then(|i| args.get(i + 1).map(|s| s.as_str()))
}

/// 按策略 ID 构造策略实例（M7 T-55.8）。
fn make_strategy(id: &str) -> Result<Box<dyn Strategy>> {
    Ok(match id {
        "ma-cross" => Box::new(MaCrossStrategy { fast: 5, slow: 20, target_weight: 0.2 }),
        "turtle" => Box::new(TurtleStrategy::default()),
        "granville" => Box::new(GranvilleStrategy::default()),
        "darvas" => Box::new(DarvasStrategy::default()),
        "elder-dual" => Box::new(ElderDualStrategy::default()),
        "canslim-tech" => Box::new(CanslimTechStrategy::default()),
        other => anyhow::bail!(
            "未知策略 {other}；可选：ma-cross / turtle / granville / darvas / elder-dual / canslim-tech / all"
        ),
    })
}

/// 指标格式化：样本不足时如实标注。
fn fmt_metric(
    m: &quantagent_core::backtest::metrics::Metric,
    f: impl Fn(f64) -> String,
) -> String {
    use quantagent_core::backtest::metrics::Metric;
    match m {
        Metric::Value(v) => f(*v),
        Metric::Insufficient { needed, actual } => format!("样本不足({actual}/{needed})"),
    }
}

/// 多策略同区间对比（M7 T-55.8）+ 未实现依赖登记。
fn run_all_strategies(
    engine: &BacktestEngine,
    run_prefix: &str,
    dates: &[NaiveDate],
    quotes: &QuoteTableByDate,
    factors: &FactorTableByDate,
    symbol: &str,
    _initial_cash: f64,
    max_amount_per_order: f64,
    end: NaiveDate,
) -> Result<()> {
    let ids = ["ma-cross", "turtle", "granville", "darvas", "elder-dual", "canslim-tech"];
    println!();
    println!("=== 多策略同区间对比（M7 T-55.8） ===");
    let mut rows: Vec<Vec<String>> = Vec::new();
    for id in ids {
        let strategy = make_strategy(id)?;
        let result = engine.run(
            &format!("{run_prefix}_{id}"),
            strategy.as_ref(),
            dates,
            quotes,
            factors,
        );
        let trims = result
            .orders
            .iter()
            .filter(|o| {
                o.reason
                    .as_deref()
                    .map(|r| r.contains("风控"))
                    .unwrap_or(false)
            })
            .count();
        rows.push(vec![
            result.strategy_name.clone(),
            result.fill_count.to_string(),
            result.performance.unfilled_count.to_string(),
            fmt_metric(&result.performance.annualized_return, |v| {
                format!("{:.2}%", v * 100.0)
            }),
            fmt_metric(&result.performance.max_drawdown, |v| {
                format!("{:.2}%", v * 100.0)
            }),
            fmt_metric(&result.performance.sharpe, |v| format!("{v:.2}")),
            fmt_metric(&result.performance.win_rate, |v| format!("{:.1}%", v * 100.0)),
            trims.to_string(),
        ]);
    }

    println!(
        "  {:<24} {:>4} {:>4} {:>12} {:>12} {:>8} {:>8} {:>6}",
        "策略", "成交", "未成", "年化", "最大回撤", "夏普", "胜率", "风控拦截"
    );
    for r in &rows {
        println!(
            "  {:<24} {:>4} {:>4} {:>12} {:>12} {:>8} {:>8} {:>6}",
            r[0], r[1], r[2], r[3], r[4], r[5], r[6], r[7]
        );
    }

    // 0 成交诊断：最常见是「单笔金额上限」低于一手成本（高价股一手金额大）
    let total_fills: usize = rows
        .iter()
        .filter_map(|r| r[1].parse::<usize>().ok())
        .sum();
    if total_fills == 0 {
        println!();
        println!(
            "  提示：六策略全部 0 成交。最常见原因是「单笔金额上限」过低（当前 {:.0} 元）——",
            max_amount_per_order
        );
        println!("        一手 = 100 股，高价股一手金额可能远超上限，风控裁剪后不足一手即被拒绝。");
        println!("        可提高上限重跑，例如：");
        println!("        quantagent backtest {symbol} <起> <止> 500000 --strategy all");
        println!("        其次是区间数据不足（上游单次仅 100 条日线，多次运行可累积本地缓存）。");
    }

    // 静默策略说明：区分「数据不足」与「条件未触发」，避免把静默误读为故障
    // (策略 id, 最少所需交易日, 依赖说明)
    let needs: [(&str, usize, &str); 6] = [
        ("ma-cross", 20, "MA5/MA20"),
        ("turtle", 20, "20 日唐奇安通道"),
        ("granville", 205, "MA200 + 斜率窗口"),
        ("darvas", 20, "20 日箱体"),
        ("elder-dual", 60, "12 个完整周 + 日线 RSI"),
        ("canslim-tech", 251, "N/L 各需 250 日窗口"),
    ];
    let bars_len = dates.len();
    let mut short_of_data: Vec<String> = Vec::new();
    let mut condition_only: Vec<String> = Vec::new();
    for (i, id) in ids.iter().enumerate() {
        if rows[i][1].parse::<usize>().unwrap_or(0) != 0 {
            continue;
        }
        let (_, need, dep) = needs
            .iter()
            .find(|(k, _, _)| k == id)
            .copied()
            .unwrap_or((*id, 0, ""));
        let short_name = rows[i][0].split('（').next().unwrap_or(id).to_string();
        if bars_len < need {
            short_of_data.push(format!(
                "{}（需 {} 根 / 依赖 {}，当前 {} 根）",
                short_name, need, dep, bars_len
            ));
        } else {
            condition_only.push(short_name);
        }
    }
    if !short_of_data.is_empty() {
        println!();
        println!("  数据不足静默（按「不伪造信号」纪律不下单）：");
        for s in &short_of_data {
            println!("    - {s}");
        }
    }
    if !condition_only.is_empty() {
        println!();
        println!(
            "  条件未触发（数据已够，只是本区间无买点）：{}",
            condition_only.join("、")
        );
        println!("    埃尔德需周线向上且日线 RSI 回落至 40 以下；CANSLIM 需标的接近 52 周新高。");
        println!("    单边上涨行情里这类「等回调」的策略本就少开仓，属正常行为。");
    }

    let out_dir = data_dir().join("reports");
    std::fs::create_dir_all(&out_dir)?;
    let csv_path = out_dir.join(format!("comparison_{}_{}.csv", symbol, end.format("%Y%m%d")));
    let mut csv = String::from("策略,成交笔数,未成交,年化收益率,最大回撤,夏普比率,胜率,风控拦截次数\n");
    for r in &rows {
        csv.push_str(&r.join(","));
        csv.push('\n');
    }
    std::fs::write(&csv_path, csv)?;
    println!("\n  对比报告已导出：{}", csv_path.display());

    println!("\n  未实现依赖（诚实登记，M7 范围边界）：");
    println!("    - CANSLIM C/A/I：依赖财务数据源（EPS 增速、机构持仓），当前数据层未接入");
    println!("    - 基本面价值派（格雷厄姆 / 林奇 PEG）：依赖 PE/PB/PEG/ROE 财务数据源");
    println!("    - 葛兰碧八法则中依赖量价形态判读的四类信号");
    println!("    - 埃尔德完整三重滤网：无小时线数据，当前实现为双滤网近似");
    Ok(())
}
