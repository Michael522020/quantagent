//! SQLite 仓储层。
//!
//! 纪律：
//!   - WAL 模式 + 连接池，避免 `database is locked`
//!   - 迁移脚本幂等，可重复执行
//!   - 点时三元组：采集时间 / 事件时间 / 可见时间

use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

/// 仓储层句柄。
pub struct Store {
    conn: Connection,
}

/// 全部表的 DDL —— 15 张表。
///
/// 迁移幂等：`CREATE TABLE IF NOT EXISTS`。
const SCHEMA: &str = r#"
-- ========== 行情组（4 张） ==========

CREATE TABLE IF NOT EXISTS bars_daily (
    symbol      TEXT    NOT NULL,
    trade_date  TEXT    NOT NULL,
    open        REAL    NOT NULL,
    high        REAL    NOT NULL,
    low         REAL    NOT NULL,
    close       REAL    NOT NULL,
    volume      REAL    NOT NULL,
    amount      REAL,
    adjust      INTEGER NOT NULL DEFAULT 1,   -- 1=前复权
    PRIMARY KEY (symbol, trade_date, adjust)
);
CREATE INDEX IF NOT EXISTS idx_bars_daily_date ON bars_daily(trade_date);

CREATE TABLE IF NOT EXISTS bars_minute (
    symbol      TEXT    NOT NULL,
    bar_time    TEXT    NOT NULL,             -- HHMM 或 YYYY-MM-DD HH:MM
    open        REAL    NOT NULL,
    high        REAL    NOT NULL,
    low         REAL    NOT NULL,
    close       REAL    NOT NULL,
    volume      REAL    NOT NULL,
    amount      REAL,
    PRIMARY KEY (symbol, bar_time)
);
CREATE INDEX IF NOT EXISTS idx_bars_minute_time ON bars_minute(bar_time);

CREATE TABLE IF NOT EXISTS symbols (
    symbol      TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    market      TEXT NOT NULL,                -- A/H/US
    board      TEXT,                           -- 主板/创业板/科创板/北交所
    is_st       INTEGER NOT NULL DEFAULT 0,
    listed_on   TEXT,
    delisted_on TEXT,
    status      TEXT NOT NULL DEFAULT 'active',
    updated_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS trade_calendar (
    trade_date  TEXT PRIMARY KEY,
    is_open     INTEGER NOT NULL DEFAULT 1,
    prev_date   TEXT,
    next_date   TEXT
);

-- ========== 因子组（2 张） ==========

CREATE TABLE IF NOT EXISTS factors (
    symbol      TEXT    NOT NULL,
    factor_id   TEXT    NOT NULL,
    trade_date  TEXT    NOT NULL,
    value       REAL,
    raw_value   REAL,                          -- 标准化前的原始值
    is_missing  INTEGER NOT NULL DEFAULT 0,    -- 1=数据不足（值为 NULL）
    params_hash TEXT,                          -- 参数指纹，保证可复现
    PRIMARY KEY (symbol, factor_id, trade_date, params_hash)
);
CREATE INDEX IF NOT EXISTS idx_factors_date ON factors(trade_date, factor_id);

CREATE TABLE IF NOT EXISTS factor_defs (
    factor_id   TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    category    TEXT NOT NULL,                -- technical/fundamental/sentiment
    params      TEXT,                         -- JSON
    backtestable INTEGER NOT NULL DEFAULT 1,  -- 0=不可回测（如新闻热度）
    formula     TEXT,
    version     INTEGER NOT NULL DEFAULT 1,
    created_at  TEXT NOT NULL
);

-- ========== 舆情组（3 张） ==========

CREATE TABLE IF NOT EXISTS sentiment_reports (
    report_id   TEXT PRIMARY KEY,
    symbol      TEXT    NOT NULL,
    published_at TEXT   NOT NULL,              -- 发布时间（精度到日）
    fetched_at  TEXT    NOT NULL,              -- 采集时间
    visible_at  TEXT    NOT NULL,              -- 可见时间 = published_at
    broker      TEXT,
    rating      TEXT,                          -- 原始评级文本
    rating_score REAL,                        -- 映射后的数值分
    report_type TEXT,
    title       TEXT
);
CREATE INDEX IF NOT EXISTS idx_reports_symbol_time ON sentiment_reports(symbol, published_at);

CREATE TABLE IF NOT EXISTS sentiment_notices (
    notice_id   TEXT PRIMARY KEY,
    symbol      TEXT    NOT NULL,
    published_at TEXT   NOT NULL,              -- 精度到秒
    updated_at  TEXT,                         -- 仅用于变更检测，不作可见时间
    fetched_at  TEXT    NOT NULL,
    visible_at  TEXT    NOT NULL,              -- 可见时间 = published_at
    type_codes  TEXT,                         -- newstype 原始码串
    categories  TEXT,                         -- 映射后的事件类别
    is_negative INTEGER NOT NULL DEFAULT 0,
    is_positive INTEGER NOT NULL DEFAULT 0,
    title       TEXT
);
CREATE INDEX IF NOT EXISTS idx_notices_symbol_time ON sentiment_notices(symbol, published_at);

CREATE TABLE IF NOT EXISTS sentiment_news (
    news_id     TEXT PRIMARY KEY,
    symbol      TEXT    NOT NULL,
    published_at TEXT   NOT NULL,
    fetched_at  TEXT    NOT NULL,
    visible_at  TEXT    NOT NULL,
    source      TEXT,
    title       TEXT,
    is_realtime_only INTEGER NOT NULL DEFAULT 1  -- 恒为 1：新闻源不可回测
);
CREATE INDEX IF NOT EXISTS idx_news_symbol_time ON sentiment_news(symbol, published_at);

-- ========== 交易组（3 张） ==========

CREATE TABLE IF NOT EXISTS orders (
    order_id    TEXT PRIMARY KEY,
    run_id      TEXT,                          -- 关联回测/模拟盘运行
    symbol      TEXT NOT NULL,
    side        TEXT NOT NULL,                -- Buy/Sell
    order_type  TEXT NOT NULL DEFAULT 'Limit',
    price       REAL NOT NULL,
    quantity    INTEGER NOT NULL,
    filled_qty  INTEGER NOT NULL DEFAULT 0,
    avg_price   REAL,
    status      TEXT NOT NULL,                -- PendingRisk/PendingMatch/Filled/...
    source      TEXT NOT NULL,                -- backtest/paper/agent
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL,
    reason      TEXT
);
CREATE INDEX IF NOT EXISTS idx_orders_run ON orders(run_id, created_at);

CREATE TABLE IF NOT EXISTS fills (
    fill_id     TEXT PRIMARY KEY,
    order_id    TEXT NOT NULL,
    run_id      TEXT,
    symbol      TEXT NOT NULL,
    side        TEXT NOT NULL,
    price       REAL NOT NULL,
    quantity    INTEGER NOT NULL,
    amount      REAL NOT NULL,
    fee         REAL NOT NULL DEFAULT 0,
    tax         REAL NOT NULL DEFAULT 0,
    transfer_fee REAL NOT NULL DEFAULT 0,
    filled_at   TEXT NOT NULL,
    trade_date  TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_fills_run ON fills(run_id, trade_date);

CREATE TABLE IF NOT EXISTS positions (
    run_id      TEXT NOT NULL,
    symbol      TEXT NOT NULL,
    total_qty   INTEGER NOT NULL DEFAULT 0,
    available_qty INTEGER NOT NULL DEFAULT 0,  -- T+1 可用部分
    frozen_qty  INTEGER NOT NULL DEFAULT 0,    -- T+1 冻结部分
    cost_basis  REAL NOT NULL DEFAULT 0,
    realized_pnl REAL NOT NULL DEFAULT 0,
    updated_at  TEXT NOT NULL,
    PRIMARY KEY (run_id, symbol)
);

-- ========== 决策组（2 张） ==========

CREATE TABLE IF NOT EXISTS agent_sessions (
    session_id  TEXT PRIMARY KEY,
    run_id      TEXT,
    strategy    TEXT NOT NULL,
    prompt_version TEXT NOT NULL,
    snapshot_id TEXT NOT NULL,
    created_at  TEXT NOT NULL,
    finished_at TEXT
);

CREATE TABLE IF NOT EXISTS agent_traces (
    trace_id    TEXT PRIMARY KEY,
    session_id  TEXT NOT NULL,
    role        TEXT NOT NULL,                -- bull/bear/risk
    reasoning   TEXT NOT NULL,
    confidence  REAL,
    created_at  TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_traces_session ON agent_traces(session_id);

-- ========== 审计组（1 张） ==========

CREATE TABLE IF NOT EXISTS audit_log (
    audit_id    TEXT PRIMARY KEY,
    event_type  TEXT NOT NULL,
    occurred_at TEXT NOT NULL,
    payload     TEXT,                         -- JSON
    related_order_id TEXT,
    related_session_id TEXT
);
CREATE INDEX IF NOT EXISTS idx_audit_time ON audit_log(occurred_at);
CREATE INDEX IF NOT EXISTS idx_audit_order ON audit_log(related_order_id);
"#;

impl Store {
    /// 打开或创建数据库。
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if let Some(dir) = path.parent() {
            if !dir.as_os_str().is_empty() {
                std::fs::create_dir_all(dir)
                    .with_context(|| format!("创建数据库目录失败：{}", dir.display()))?;
            }
        }

        let conn = Connection::open(path)
            .with_context(|| format!("打开数据库失败：{}", path.display()))?;

        // WAL 模式 + 合理的忙等超时，避免并发写时报 locked
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "busy_timeout", 5000)?;
        conn.pragma_update(None, "foreign_keys", "ON")?;

        let store = Store { conn };
        store.migrate()?;
        Ok(store)
    }

    /// 打开内存数据库（测试用）。
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "journal_mode", "MEMORY")?;
        let store = Store { conn };
        store.migrate()?;
        Ok(store)
    }

    /// 执行迁移（幂等）。
    pub fn migrate(&self) -> Result<()> {
        self.conn
            .execute_batch(SCHEMA)
            .context("执行数据库迁移失败")?;
        Ok(())
    }

    /// 底层连接（只读访问）。
    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }

    /// 底层连接（可变访问）——事务需要。
    pub(crate) fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    /// 执行一条查询并返回首个整数结果（公开只读接口）。
    pub fn query_count(&self, sql: &str, params: &[&dyn rusqlite::ToSql]) -> Result<i64> {
        let conn = self.conn();
        let mut stmt = conn.prepare(sql)?;
        let mut rows = stmt.query(params)?;
        match rows.next()? {
            Some(row) => Ok(row.get(0)?),
            None => Ok(0),
        }
    }

    /// 列出标的池（含名称与市场）——数据视图用。
    pub fn list_symbols(&self) -> Result<Vec<(String, String, String)>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT symbol, name, market FROM symbols ORDER BY symbol")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect::<std::result::Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// 最新行情日期——数据视图「最近同步」用。
    pub fn latest_bar_date(&self) -> Result<Option<String>> {
        let conn = self.conn();
        Ok(conn
            .query_row("SELECT MAX(trade_date) FROM bars_daily", [], |r| r.get(0))?)
    }

    /// 最新收盘价——标的池列表用。
    pub fn latest_close(&self, symbol: &str) -> Result<Option<f64>> {
        let conn = self.conn();
        Ok(conn.query_row(
            "SELECT close FROM bars_daily WHERE symbol = ?1 ORDER BY trade_date DESC LIMIT 1",
            [symbol],
            |r| r.get(0),
        )?)
    }

    /// 已有决策会话数——合规视图用。
    pub fn decision_session_count(&self) -> Result<usize> {
        Ok(self.query_count("SELECT COUNT(*) FROM agent_sessions", &[])? as usize)
    }

    /// 统计各表行数（诊断用）。
    pub fn table_counts(&self) -> Result<Vec<(String, i64)>> {
        let tables = [
            "bars_daily",
            "bars_minute",
            "symbols",
            "trade_calendar",
            "factors",
            "factor_defs",
            "sentiment_reports",
            "sentiment_notices",
            "sentiment_news",
            "orders",
            "fills",
            "positions",
            "agent_sessions",
            "agent_traces",
            "audit_log",
        ];
        let mut out = Vec::with_capacity(tables.len());
        for t in tables {
            let n: i64 = self
                .conn
                .query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0))
                .with_context(|| format!("统计表 {t} 行数失败"))?;
            out.push((t.to_string(), n));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_is_idempotent() {
        let store = Store::open_in_memory().unwrap();
        // 重复执行迁移不应报错
        store.migrate().unwrap();
        store.migrate().unwrap();

        let counts = store.table_counts().unwrap();
        assert_eq!(counts.len(), 15, "表数量应为 15");
        assert!(counts.iter().all(|(_, n)| *n == 0), "新库各表应为空");
    }

    #[test]
    fn all_tables_exist() {
        let store = Store::open_in_memory().unwrap();
        for (name, _) in store.table_counts().unwrap() {
            let n: i64 = store
                .conn()
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    [&name],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1, "表 {name} 未创建");
        }
    }

    #[test]
    fn symbol_queries_read_real_data() {
        let mut store = Store::open_in_memory().unwrap();
        let conn = store.conn_mut();
        conn.execute(
            "INSERT INTO symbols (symbol, name, market, status, updated_at) VALUES (?1, ?2, ?3, 'active', '2026-12-01')",
            rusqlite::params!["sh600519", "贵州茅台", "A"],
        ).unwrap();
        conn.execute(
            "INSERT INTO bars_daily (symbol, trade_date, open, high, low, close, volume, adjust)
             VALUES ('sh600519', '2026-12-01', 1400.0, 1430.0, 1395.0, 1423.5, 100000, 1)",
            [],
        ).unwrap();

        let symbols = store.list_symbols().unwrap();
        assert_eq!(symbols.len(), 1);
        assert_eq!(symbols[0].0, "sh600519");
        assert_eq!(symbols[0].1, "贵州茅台");
        assert_eq!(store.latest_close("sh600519").unwrap(), Some(1423.5));
        assert_eq!(store.latest_bar_date().unwrap().as_deref(), Some("2026-12-01"));
        assert_eq!(store.decision_session_count().unwrap(), 0);
    }

    #[test]
    fn can_open_file_database() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        let store = Store::open(&path).unwrap();
        assert!(path.exists());
        drop(store);
    }
}
