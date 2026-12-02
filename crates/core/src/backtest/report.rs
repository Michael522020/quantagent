//! 回测报告导出（FR-3.7）。
//!
//! 输出 CSV 与 HTML 两种格式。
//! **HTML 中的外部文本必须转义**（AC-17）——标的名称可能含 `<`、`&` 等字符。

use anyhow::Result;
use std::path::Path;

use crate::backtest::engine::BacktestResult;

/// 逐笔明细的一行。
#[derive(Debug, Clone)]
pub struct Row {
    pub fill_id: String,
    pub trade_date: String,
    pub symbol: String,
    pub side: String,
    pub price: f64,
    pub quantity: i64,
    pub amount: f64,
    pub commission: f64,
    pub stamp_tax: f64,
    pub transfer_fee: f64,
    pub source: String,
}

/// 从回测结果提取逐笔明细行。
pub fn to_rows(result: &BacktestResult) -> Vec<Row> {
    result
        .fills
        .iter()
        .map(|f| Row {
            fill_id: f.fill_id.clone(),
            trade_date: f.trade_date.format("%Y-%m-%d").to_string(),
            symbol: f.symbol.clone(),
            side: f.side.label().to_string(),
            price: f.price,
            quantity: f.quantity,
            amount: f.amount,
            commission: f.fee.commission,
            stamp_tax: f.fee.stamp_tax,
            transfer_fee: f.fee.transfer_fee,
            source: f.source.clone(),
        })
        .collect()
}

/// 导出 CSV。
pub fn export_csv(result: &BacktestResult, path: impl AsRef<Path>) -> Result<()> {
    let rows = to_rows(result);
    let mut csv = String::new();
    csv.push_str("成交编号,成交日期,标的,方向,价格,数量,金额,佣金,印花税,过户费,信号来源\n");

    for r in &rows {
        csv.push_str(&format!(
            "{},{},{},{},{:.4},{},{:.4},{:.4},{:.4},{:.4},{}\n",
            csv_escape(&r.fill_id),
            r.trade_date,
            csv_escape(&r.symbol),
            r.side,
            r.price,
            r.quantity,
            r.amount,
            r.commission,
            r.stamp_tax,
            r.transfer_fee,
            csv_escape(&r.source),
        ));
    }

    std::fs::write(path.as_ref(), csv)?;
    Ok(())
}

/// CSV 字段转义（防公式注入 + 逗号/引号处理）。
fn csv_escape(s: &str) -> String {
    let needs_quote = s.contains(',') || s.contains('"') || s.contains('\n');
    let escaped = s.replace('"', "\"\"");
    // 前缀单引号防 Excel 公式注入
    let guarded = if escaped.starts_with('=')
        || escaped.starts_with('+')
        || escaped.starts_with('-')
        || escaped.starts_with('@')
    {
        format!("'{escaped}")
    } else {
        escaped
    };
    if needs_quote {
        format!("\"{guarded}\"")
    } else {
        guarded
    }
}

/// HTML 转义（AC-17：外部文本必须转义）。
pub fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// 导出 HTML 报告。
pub fn export_html(result: &BacktestResult, path: impl AsRef<Path>) -> Result<()> {
    let rows = to_rows(result);
    let p = &result.performance;

    let mut html = String::new();
    html.push_str("<!DOCTYPE html>\n<html lang=\"zh-CN\">\n<head>\n<meta charset=\"utf-8\">\n");
    html.push_str("<title>回测报告</title>\n<style>\n");
    html.push_str(
        "body{font-family:'Microsoft YaHei',sans-serif;background:#0B0E14;color:#E8ECF4;margin:24px}\n\
         h1{font-size:20px}h2{font-size:16px;margin-top:24px}\n\
         table{border-collapse:collapse;width:100%;font-size:13px;margin-top:8px}\n\
         th,td{border:1px solid #232A38;padding:6px 10px;text-align:right}\n\
         th{background:#0E1219;color:#9AA5B8;font-weight:600}\n\
         td:first-child,th:first-child,td:nth-child(3),th:nth-child(3){text-align:left}\n\
         .up{color:#F5465C}.down{color:#2EBD85}.insufficient{color:#F79009}\n\
         .num{font-variant-numeric:tabular-nums}\n</style>\n</head>\n<body>\n",
    );

    html.push_str(&format!(
        "<h1>回测报告 · {}</h1>\n<p>运行编号：{}　成交笔数：{}　已平仓交易：{}　未成交：{}</p>\n",
        html_escape(&result.strategy_name),
        html_escape(&result.run_id),
        result.fill_count,
        p.trade_count,
        p.unfilled_count
    ));

    // 绩效指标
    html.push_str("<h2>绩效指标</h2>\n<table>\n<tr><th>指标</th><th>数值</th></tr>\n");
    let metrics: Vec<(&str, &crate::backtest::metrics::Metric)> = vec![
        ("年化收益率", &p.annualized_return),
        ("夏普比率", &p.sharpe),
        ("最大回撤", &p.max_drawdown),
        ("卡玛比率", &p.calmar),
        ("胜率", &p.win_rate),
        ("盈亏比", &p.profit_loss_ratio),
        ("换手率", &p.turnover),
    ];
    for (name, m) in metrics {
        let cls = if m.is_insufficient() {
            "insufficient"
        } else {
            ""
        };
        html.push_str(&format!(
            "<tr><td>{}</td><td class=\"num {cls}\">{}</td></tr>\n",
            name,
            html_escape(&m.display())
        ));
    }
    html.push_str("</table>\n");

    // 净值曲线
    html.push_str("<h2>净值曲线</h2>\n<table>\n<tr><th>日期</th><th>净值</th></tr>\n");
    for (d, v) in &result.equity_curve {
        html.push_str(&format!(
            "<tr><td>{}</td><td class=\"num\">{}</td></tr>\n",
            d.format("%Y-%m-%d"),
            format!("{v:.2}")
        ));
    }
    html.push_str("</table>\n");

    // 逐笔明细
    html.push_str("<h2>逐笔明细</h2>\n<table>\n<tr><th>成交编号</th><th>日期</th><th>标的</th><th>方向</th><th>价格</th><th>数量</th><th>金额</th><th>佣金</th><th>印花税</th><th>过户费</th><th>来源</th></tr>\n");
    for r in &rows {
        let cls = if r.side == "买入" { "up" } else { "down" };
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td class=\"{cls}\">{}</td>\
             <td class=\"num\">{:.4}</td><td class=\"num\">{}</td><td class=\"num\">{:.2}</td>\
             <td class=\"num\">{:.4}</td><td class=\"num\">{:.4}</td><td class=\"num\">{:.4}</td><td>{}</td></tr>\n",
            html_escape(&r.fill_id),
            r.trade_date,
            html_escape(&r.symbol),
            r.side,
            r.price,
            r.quantity,
            r.amount,
            r.commission,
            r.stamp_tax,
            r.transfer_fee,
            html_escape(&r.source),
        ));
    }
    html.push_str("</table>\n");

    html.push_str(
        "<p style=\"color:#5C6779;font-size:11px;margin-top:24px\">\
         本报告由 QuantAgent 生成，仅用于研究，不构成任何投资建议。历史回测结果不代表未来表现。</p>\n",
    );
    html.push_str("</body>\n</html>\n");

    std::fs::write(path.as_ref(), html)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_escape_handles_special_chars() {
        assert_eq!(html_escape("<script>"), "&lt;script&gt;");
        assert_eq!(html_escape("a & b"), "a &amp; b");
        assert_eq!(html_escape("\"quoted\""), "&quot;quoted&quot;");
        assert_eq!(html_escape("it's"), "it&#39;s");
    }

    #[test]
    fn csv_escape_quotes_and_guards_formula() {
        assert_eq!(csv_escape("a,b"), "\"a,b\"");
        assert_eq!(csv_escape("a\"b"), "\"a\"\"b\"");
        assert_eq!(csv_escape("=SUM(A1)"), "'=SUM(A1)");
    }

    #[test]
    fn exported_html_contains_escaped_content() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("report.html");

        // 构造一个含危险字符的结果
        let result = BacktestResult {
            run_id: "r1".into(),
            strategy_name: "<危险>".into(),
            orders: vec![],
            fill_count: 0,
            fills: vec![],
            equity_curve: vec![],
            performance: crate::backtest::metrics::compute(&crate::backtest::metrics::PerfInput {
                equity_curve: vec![],
                trade_pnls: vec![],
                total_turnover: 0.0,
                avg_equity: 0.0,
                unfilled_count: 0,
            }),
            final_cash: 0.0,
            final_positions: Default::default(),
        };

        export_html(&result, &path).unwrap();
        let content = std::fs::read_to_string(&path).unwrap();

        assert!(content.contains("&lt;危险&gt;"), "危险字符须转义");
        assert!(!content.contains("<危险>"), "原始危险字符不应出现");
    }
}
