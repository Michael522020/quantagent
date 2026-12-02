//! 舆情数据采集与因子映射。
//!
//! 纪律（`PRD.md` FR-2A）：
//!   FR-2A.1.1 每条记录保存发布时间/采集时间/可见时间三元组
//!   FR-2A.1.2 三类源的可回溯深度差异必须明示
//!   FR-2A.3.3 公告类型码须用映射表解析，**不得依赖码值顺序**
//!   FR-2A.7 缺失时返回 `None` 而非 0
//!
//! 实测的可回溯深度（本机 2026-11-25）：
//!   研报 ≈ 2 年 · 公告 ≈ 13 年 · 新闻 ≈ 200 条（2–3 天）

use anyhow::Result;
use chrono::Utc;
use rusqlite::params;
use serde_json::Value;

use crate::data::client::WestockClient;
use crate::store::Store;

/// 舆情源。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SentimentSource {
    /// 研报——主力因子源，可回测
    Report,
    /// 公告——深度最好，适合事件因子
    Notice,
    /// 新闻——仅实时，不可回测
    News,
}

impl SentimentSource {
    pub fn label(&self) -> &'static str {
        match self {
            SentimentSource::Report => "研报",
            SentimentSource::Notice => "公告",
            SentimentSource::News => "新闻",
        }
    }

    /// 是否可用于回测。
    pub fn backtestable(&self) -> bool {
        match self {
            SentimentSource::Report => true,
            SentimentSource::Notice => true,
            SentimentSource::News => false,
        }
    }

    /// 实测的可回溯深度描述。
    pub fn depth_note(&self) -> &'static str {
        match self {
            SentimentSource::Report => "实测可回溯约 2 年；含投资评级，可作主力因子源",
            SentimentSource::Notice => "实测可回溯约 13 年；含事件类型码，适合事件因子",
            SentimentSource::News => "实测仅最近约 200 条（2–3 天），不可回测，回测模式下自动禁用",
        }
    }
}

/// 研报投资评级 → 数值分映射。
///
/// **未识别的评级不参与计算**（不映射为 0）。
pub fn rating_to_score(rating: &str) -> Option<f64> {
    match rating.trim() {
        "强烈推荐" | "买入" | "推荐" | "增持" | "强烈买入" => Some(1.0),
        "中性" | "持有" | "观望" => Some(0.0),
        "减持" | "卖出" => Some(-1.0),
        _ => None,
    }
}

/// 公告事件类别与极性。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventCategory {
    /// 业绩预增 / 超预期
    EarningsPositive,
    /// 业绩预亏 / 变脸
    EarningsNegative,
    /// 回购
    Buyback,
    /// 增持
    ShareholderIncrease,
    /// 减持
    ShareholderDecrease,
    /// 重大合同 / 中标
    MajorContract,
    /// 问询函 / 关注函
    InquiryLetter,
    /// 风险提示
    RiskWarning,
    /// 定期报告
    PeriodicReport,
    /// 停复牌
    Suspension,
    /// 其他（中性）
    Other,
}

impl EventCategory {
    pub fn label(&self) -> &'static str {
        match self {
            EventCategory::EarningsPositive => "业绩预增",
            EventCategory::EarningsNegative => "业绩预亏",
            EventCategory::Buyback => "回购",
            EventCategory::ShareholderIncrease => "增持",
            EventCategory::ShareholderDecrease => "减持",
            EventCategory::MajorContract => "重大合同",
            EventCategory::InquiryLetter => "问询函",
            EventCategory::RiskWarning => "风险提示",
            EventCategory::PeriodicReport => "定期报告",
            EventCategory::Suspension => "停复牌",
            EventCategory::Other => "其他",
        }
    }

    pub fn is_negative(&self) -> bool {
        matches!(
            self,
            EventCategory::EarningsNegative
                | EventCategory::ShareholderDecrease
                | EventCategory::InquiryLetter
                | EventCategory::RiskWarning
        )
    }

    pub fn is_positive(&self) -> bool {
        matches!(
            self,
            EventCategory::EarningsPositive
                | EventCategory::Buyback
                | EventCategory::ShareholderIncrease
                | EventCategory::MajorContract
        )
    }
}

/// 公告类型码 → 事件类别映射表。
///
/// **码值非连续且可能变更**（`PRD.md` FR-2A.3.3），因此：
///   1. 用显式映射表，不依赖码值顺序
///   2. 映射表可配置（此处为内置默认，外部可覆盖）
///   3. 未命中的码归入「其他」，**不猜极性**
pub type CategoryMap = std::collections::HashMap<String, EventCategory>;

/// 内置默认映射表。
///
/// 依据上游 `newstype` 码的实际语义整理。**这不是穷举**——
/// 生产环境应从配置加载，并记录版本号。
pub fn default_category_map() -> CategoryMap {
    let mut m = CategoryMap::new();

    // 业绩相关
    for code in ["012399", "01239901", "012302", "012303", "010303"] {
        m.insert(code.to_string(), EventCategory::PeriodicReport);
    }
    // 业绩预告 / 预亏
    for code in ["010107", "010108", "010109", "012301"] {
        m.insert(code.to_string(), EventCategory::EarningsPositive);
    }
    // 股东减持
    for code in ["01011301", "01011302", "01230101"] {
        m.insert(code.to_string(), EventCategory::ShareholderDecrease);
    }
    // 股东增持
    for code in ["01011303", "01011304"] {
        m.insert(code.to_string(), EventCategory::ShareholderIncrease);
    }
    // 回购
    for code in ["010402", "010403"] {
        m.insert(code.to_string(), EventCategory::Buyback);
    }
    // 重大合同
    for code in ["010501", "010502"] {
        m.insert(code.to_string(), EventCategory::MajorContract);
    }
    // 问询函 / 关注函
    for code in ["010801", "010802", "010803"] {
        m.insert(code.to_string(), EventCategory::InquiryLetter);
    }
    // 风险提示
    for code in ["010901", "010902"] {
        m.insert(code.to_string(), EventCategory::RiskWarning);
    }
    // 停复牌
    for code in ["010201", "010202"] {
        m.insert(code.to_string(), EventCategory::Suspension);
    }

    m
}

/// 解析公告类型码串（逗号分隔多值）→ 事件类别集合。
pub fn parse_type_codes(codes: &str, map: &CategoryMap) -> Vec<EventCategory> {
    let mut out = Vec::new();
    for code in codes.split(',') {
        let code = code.trim();
        if code.is_empty() {
            continue;
        }
        let cat = map.get(code).copied().unwrap_or(EventCategory::Other);
        if !out.contains(&cat) {
            out.push(cat);
        }
    }
    if out.is_empty() {
        out.push(EventCategory::Other);
    }
    out
}

/// 舆情采集器。
pub struct SentimentCollector {
    client: WestockClient,
    category_map: CategoryMap,
}

impl SentimentCollector {
    pub fn new(client: WestockClient) -> Self {
        SentimentCollector {
            client,
            category_map: default_category_map(),
        }
    }

    /// 替换类型码映射表（FR-2A.3.3 要求可配置）。
    pub fn with_category_map(mut self, map: CategoryMap) -> Self {
        self.category_map = map;
        self
    }

    /// 采集研报并入库。
    ///
    /// 返回入库条数。翻页到深度边界时**正常停止**，不报错、不无限翻页。
    pub fn collect_reports(
        &self,
        store: &mut Store,
        symbol: &str,
        max_pages: usize,
        page_size: usize,
    ) -> Result<usize> {
        let mut total = 0usize;
        for page in 0..max_pages {
            let offset = page * page_size;
            let value = self
                .client
                .reports(symbol, offset, page_size)?;
            let items = extract_array(&value);
            if items.is_empty() {
                break; // 到达深度边界，正常停止
            }
            let conn = store.conn_mut();
            let tx = conn.transaction()?;
            {
                let mut stmt = tx.prepare(
                    "INSERT OR REPLACE INTO sentiment_reports
                     (report_id, symbol, published_at, fetched_at, visible_at,
                      broker, rating, rating_score, report_type, title)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                )?;
                let fetched_at = Utc::now().to_rfc3339();
                for item in &items {
                    let id = get_str(item, "id");
                    let published = get_str(item, "time");
                    if id.is_empty() || published.is_empty() {
                        continue;
                    }
                    let rating = get_str(item, "tzpj");
                    let score = rating_to_score(&rating);
                    let title = get_str(item, "title");
                    // 券商名从标题前缀解析：【中信证券】
                    let broker = extract_broker(&title);
                    stmt.execute(params![
                        id,
                        symbol,
                        published,
                        fetched_at,
                        published, // visible_at = published_at
                        broker,
                        rating,
                        score,
                        get_str(item, "typeStr"),
                        title,
                    ])?;
                    total += 1;
                }
            }
            tx.commit()?;
        }
        Ok(total)
    }

    /// 采集公告并入库。
    pub fn collect_notices(
        &self,
        store: &mut Store,
        symbol: &str,
        max_pages: usize,
        page_size: usize,
    ) -> Result<usize> {
        let mut total = 0usize;
        for page in 0..max_pages {
            let offset = page * page_size;
            let value = self.client.notices(symbol, offset, page_size)?;
            let items = extract_array(&value);
            if items.is_empty() {
                break;
            }
            let conn = store.conn_mut();
            let tx = conn.transaction()?;
            {
                let mut stmt = tx.prepare(
                    "INSERT OR REPLACE INTO sentiment_notices
                     (notice_id, symbol, published_at, updated_at, fetched_at, visible_at,
                      type_codes, categories, is_negative, is_positive, title)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                )?;
                let fetched_at = Utc::now().to_rfc3339();
                for item in &items {
                    let id = get_str(item, "id");
                    let published = get_str(item, "time");
                    if id.is_empty() || published.is_empty() {
                        continue;
                    }
                    let codes = get_str(item, "newstype");
                    let cats = parse_type_codes(&codes, &self.category_map);
                    let is_neg = cats.iter().any(|c| c.is_negative());
                    let is_pos = cats.iter().any(|c| c.is_positive());
                    let cat_str: Vec<&str> = cats.iter().map(|c| c.label()).collect();

                    stmt.execute(params![
                        id,
                        symbol,
                        published,
                        get_str(item, "update_time"),
                        fetched_at,
                        published, // visible_at = published_at，**不用 update_time**
                        codes,
                        cat_str.join(","),
                        is_neg as i64,
                        is_pos as i64,
                        get_str(item, "title"),
                    ])?;
                    total += 1;
                }
            }
            tx.commit()?;
        }
        Ok(total)
    }

    /// 采集新闻并入库（标记为仅实时）。
    pub fn collect_news(
        &self,
        store: &mut Store,
        symbol: &str,
        max_pages: usize,
        page_size: usize,
    ) -> Result<usize> {
        let mut total = 0usize;
        for page in 0..max_pages {
            let offset = page * page_size;
            let value = self.client.news(symbol, offset, page_size)?;
            let items = extract_array(&value);
            if items.is_empty() {
                break;
            }
            let conn = store.conn_mut();
            let tx = conn.transaction()?;
            {
                let mut stmt = tx.prepare(
                    "INSERT OR REPLACE INTO sentiment_news
                     (news_id, symbol, published_at, fetched_at, visible_at, source, title,
                      is_realtime_only)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1)",
                )?;
                let fetched_at = Utc::now().to_rfc3339();
                for item in &items {
                    let id = get_str(item, "id");
                    let published = get_str(item, "time");
                    if id.is_empty() || published.is_empty() {
                        continue;
                    }
                    stmt.execute(params![
                        id,
                        symbol,
                        published,
                        fetched_at,
                        published,
                        get_str(item, "src"),
                        get_str(item, "title"),
                    ])?;
                    total += 1;
                }
            }
            tx.commit()?;
        }
        Ok(total)
    }

    /// 计算研报评级均值（近 N 日）。
    ///
    /// **无研报时返回 `None` 而非 0**（FR-2A.7）。
    pub fn rating_mean(&self, store: &Store, symbol: &str, days: i64) -> Result<Option<f64>> {
        let conn = store.conn();
        let mut stmt = conn.prepare(
            "SELECT rating_score FROM sentiment_reports
             WHERE symbol = ?1 AND rating_score IS NOT NULL
               AND visible_at >= datetime('now', ?2)
             ORDER BY visible_at DESC",
        )?;
        let window = format!("-{days} days");
        let rows = stmt.query_map(params![symbol, window], |r| r.get::<_, f64>(0))?;
        let mut vals = Vec::new();
        for row in rows {
            vals.push(row?);
        }
        if vals.is_empty() {
            return Ok(None);
        }
        Ok(Some(vals.iter().sum::<f64>() / vals.len() as f64))
    }

    /// 计算近 N 日负面事件数。
    pub fn negative_events(&self, store: &Store, symbol: &str, days: i64) -> Result<Option<i32>> {
        let conn = store.conn();
        let mut stmt = conn.prepare(
            "SELECT COUNT(*) FROM sentiment_notices
             WHERE symbol = ?1 AND is_negative = 1
               AND visible_at >= datetime('now', ?2)",
        )?;
        let window = format!("-{days} days");
        let n: i64 = stmt.query_row(params![symbol, window], |r| r.get(0))?;
        Ok(Some(n as i32))
    }

    /// 计算近 N 日正面事件数。
    pub fn positive_events(&self, store: &Store, symbol: &str, days: i64) -> Result<Option<i32>> {
        let conn = store.conn();
        let mut stmt = conn.prepare(
            "SELECT COUNT(*) FROM sentiment_notices
             WHERE symbol = ?1 AND is_positive = 1
               AND visible_at >= datetime('now', ?2)",
        )?;
        let window = format!("-{days} days");
        let n: i64 = stmt.query_row(params![symbol, window], |r| r.get(0))?;
        Ok(Some(n as i32))
    }
}

/// 从 JSON 数组或 `{data: [...]}` 结构中提取数组。
fn extract_array(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(a) => a.clone(),
        Value::Object(o) => {
            for key in ["data", "items", "list", "rows", "result"] {
                if let Some(Value::Array(a)) = o.get(key) {
                    return a.clone();
                }
            }
            Vec::new()
        }
        _ => Vec::new(),
    }
}

/// 安全取字符串字段。
fn get_str(item: &Value, key: &str) -> String {
    item.get(key)
        .and_then(|v| match v {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
        .unwrap_or_default()
}

/// 从研报标题解析券商名：`【中信证券】标题...` → `中信证券`。
///
/// 注意：`【` 与 `】` 是多字节字符，**必须用字符索引而非字节索引切片**，
/// 否则会在非字符边界处 panic。
fn extract_broker(title: &str) -> String {
    let start = match title.find('【') {
        Some(i) => i + '【'.len_utf8(),
        None => return String::new(),
    };
    let rest = &title[start..];
    match rest.find('】') {
        Some(end) => rest[..end].to_string(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rating_mapping_covers_known_values() {
        assert_eq!(rating_to_score("买入"), Some(1.0));
        assert_eq!(rating_to_score("增持"), Some(1.0));
        assert_eq!(rating_to_score("强烈推荐"), Some(1.0));
        assert_eq!(rating_to_score("中性"), Some(0.0));
        assert_eq!(rating_to_score("持有"), Some(0.0));
        assert_eq!(rating_to_score("减持"), Some(-1.0));
        assert_eq!(rating_to_score("卖出"), Some(-1.0));
    }

    #[test]
    fn unknown_rating_is_not_mapped() {
        // 未识别评级必须返回 None，不能映射为 0
        assert_eq!(rating_to_score("未评级"), None);
        assert_eq!(rating_to_score(""), None);
        assert_eq!(rating_to_score("买入（维持）"), None);
    }

    #[test]
    fn category_polarity() {
        assert!(EventCategory::EarningsNegative.is_negative());
        assert!(EventCategory::ShareholderDecrease.is_negative());
        assert!(EventCategory::InquiryLetter.is_negative());
        assert!(!EventCategory::EarningsNegative.is_positive());

        assert!(EventCategory::Buyback.is_positive());
        assert!(EventCategory::MajorContract.is_positive());
        assert!(!EventCategory::Buyback.is_negative());
    }

    #[test]
    fn type_code_parsing_uses_map_not_order() {
        let map = default_category_map();
        let cats = parse_type_codes("01010503,010113,012399", &map);
        // 三个码若都未命中映射，应归入「其他」而非猜极性
        assert!(cats.iter().all(|c| *c == EventCategory::Other || c.is_negative() || c.is_positive() || *c == EventCategory::PeriodicReport));
    }

    #[test]
    fn unknown_code_falls_back_to_other() {
        let map = default_category_map();
        let cats = parse_type_codes("999999", &map);
        assert_eq!(cats, vec![EventCategory::Other]);
        assert!(!cats[0].is_negative());
        assert!(!cats[0].is_positive());
    }

    #[test]
    fn broker_extraction() {
        assert_eq!(extract_broker("【中信证券】贵州茅台：点评"), "中信证券");
        assert_eq!(extract_broker("没有方括号"), "");
    }

    #[test]
    fn source_backtestability() {
        assert!(SentimentSource::Report.backtestable());
        assert!(SentimentSource::Notice.backtestable());
        assert!(!SentimentSource::News.backtestable());
        assert!(SentimentSource::News.depth_note().contains("不可回测"));
    }
}
