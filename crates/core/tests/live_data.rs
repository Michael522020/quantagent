//! 真实数据验证：对接本机 westock，拉取真实行情与舆情。
//!
//! 这些测试需要 westock 可用，且会访问网络。
//! 无网络时**跳过**（不视为失败）——但会在输出中明确说明跳过原因。

use quantagent_core::data::{Cache, SentimentCollector, WestockClient};
use quantagent_core::store::Store;

fn client() -> Option<WestockClient> {
    let c = WestockClient::new().with_max_retries(1);
    if c.executable().exists() {
        Some(c)
    } else {
        None
    }
}

#[test]
fn live_quote_is_callable() {
    let Some(c) = client() else {
        println!("跳过：未找到 westock 可执行文件");
        return;
    };

    match c.quote("sh600519") {
        Ok(v) => {
            println!("真实行情快照（sh600519）：");
            // 只打印顶层键，避免刷屏
            if let Some(obj) = v.as_object() {
                for k in obj.keys().take(12) {
                    println!("  {k}");
                }
            }
            assert!(!v.is_null(), "行情返回为空");
        }
        Err(e) => {
            println!("跳过：上游不可用（{e}）");
        }
    }
}

#[test]
fn live_daily_bars_roundtrip() {
    let Some(c) = client() else {
        println!("跳过：未找到 westock 可执行文件");
        return;
    };

    let value = match c.kline("sh600519", "day") {
        Ok(v) => v,
        Err(e) => {
            println!("跳过：上游不可用（{e}）");
            return;
        }
    };

    // 提取 K 线数组（不同上游版本的字段名可能不同，做兼容处理）
    let items: Vec<serde_json::Value> = match &value {
        serde_json::Value::Array(a) => a.clone(),
        serde_json::Value::Object(o) => o
            .get("data")
            .or_else(|| o.get("items"))
            .or_else(|| o.get("klines"))
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default(),
        _ => Vec::new(),
    };

    if items.is_empty() {
        println!("跳过：上游未返回 K 线数据");
        return;
    }
    println!("真实日线数据：{} 条", items.len());

    // 入库并读回
    let mut store = Store::open_in_memory().unwrap();
    let mut cache = Cache::new(store);

    let parsed: Vec<quantagent_core::data::DailyBar> = items
        .iter()
        .filter_map(|it| {
            let date = it
                .get("date")
                .or_else(|| it.get("time"))
                .and_then(|v| v.as_str())?;
            // 收盘价字段名兼容（实测 westock 用 `last`）
            let num = |keys: &[&str]| -> Option<f64> {
                for k in keys {
                    if let Some(v) = it.get(*k).and_then(|v| v.as_f64()) {
                        return Some(v);
                    }
                }
                None
            };
            let close = num(&["close", "last", "price"])?;
            let dt = chrono::NaiveDate::parse_from_str(
                date.split_whitespace().next().unwrap_or(date),
                "%Y-%m-%d",
            )
            .ok()?;
            Some(quantagent_core::data::DailyBar {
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

    if parsed.is_empty() {
        println!("跳过：K 线格式无法解析（上游字段名不同）");
        return;
    }

    let n = cache.upsert_daily("sh600519", &parsed).unwrap();
    assert_eq!(n, parsed.len());

    let back = cache.read_daily("sh600519", None, None).unwrap();
    assert_eq!(back.len(), parsed.len());
    assert!(back.windows(2).all(|w| w[0].trade_date <= w[1].trade_date), "日期应升序");

    let cov = cache.coverage("sh600519").unwrap().expect("应有覆盖区间");
    println!("缓存覆盖：{} ~ {}（{} 条）", cov.start, cov.end, cov.bar_count);

    let (total, syms) = cache.stats().unwrap();
    println!("缓存统计：{total} 条 / {syms} 只标的");
}

#[test]
fn live_sentiment_collects() {
    let Some(c) = client() else {
        println!("跳过：未找到 westock 可执行文件");
        return;
    };

    let mut store = Store::open_in_memory().unwrap();
    let collector = SentimentCollector::new(c);

    // 研报
    match collector.collect_reports(&mut store, "sh600519", 2, 20) {
        Ok(n) => println!("研报入库：{n} 条"),
        Err(e) => println!("跳过：研报上游不可用（{e}）"),
    }
    // 公告
    match collector.collect_notices(&mut store, "sh600519", 2, 20) {
        Ok(n) => println!("公告入库：{n} 条"),
        Err(e) => println!("跳过：公告上游不可用（{e}）"),
    }

    // 检查点时三元组
    let n = store
        .query_count("SELECT COUNT(*) FROM sentiment_reports", &[])
        .unwrap();
    let bad = store
        .query_count(
            "SELECT COUNT(*) FROM sentiment_reports WHERE visible_at != published_at",
            &[],
        )
        .unwrap();
    assert_eq!(bad, 0, "研报 visible_at 必须等于 published_at");

    let bad_notice = store
        .query_count(
            "SELECT COUNT(*) FROM sentiment_notices WHERE visible_at != published_at",
            &[],
        )
        .unwrap();
    assert_eq!(bad_notice, 0, "公告 visible_at 必须等于 published_at（不得用 update_time）");

    println!("舆情记录数：研报 {n} 条，点时三元组全部一致");
}
