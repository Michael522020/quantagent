//! 标的解析。
//!
//! 纪律（`PRD.md` FR-1.6 / §4B.3）：
//!   - 代码必须正则校验，拒绝任何路径穿越/注入串
//!   - 名称模糊匹配出现多个候选时**不自动选**，交由用户确认
//!   - 指数/板块成分可展开

use serde::{Deserialize, Serialize};

/// 支持的代码前缀。
const MARKET_PREFIXES: [&str; 8] = ["sh", "sz", "bj", "hk", "us", "SH", "SZ", "BJ"];

/// 标的元信息。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolInfo {
    pub symbol: String,
    pub name: String,
    pub market: String,
    pub board: Option<String>,
    pub is_st: bool,
}

/// 名称匹配结果。
#[derive(Debug, Clone)]
pub enum NameMatch {
    /// 唯一匹配
    Unique(SymbolInfo),
    /// 多个候选——**不得自动选**
    Multiple(Vec<SymbolInfo>),
    /// 无匹配
    NotFound,
}

/// 代码格式校验。
///
/// 拒绝：路径分隔符、`..`、空字节、命令注入字符、超长输入。
pub fn validate_code(code: &str) -> bool {
    if code.is_empty() || code.len() > 32 {
        return false;
    }
    // 只允许字母、数字、点（用于 .SS / .SH 后缀）
    if !code
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return false;
    }
    // 禁止连续点（防路径穿越）
    if code.contains("..") {
        return false;
    }
    // 必须以已知市场前缀开头
    MARKET_PREFIXES
        .iter()
        .any(|p| code.len() > p.len() && code.to_lowercase().starts_with(&p.to_lowercase()))
}

/// 校验并规范化代码（大写市场前缀）。
pub fn normalize_code(code: &str) -> Option<String> {
    if !validate_code(code) {
        return None;
    }
    let lower = code.to_lowercase();
    for p in ["sh", "sz", "bj", "hk", "us"] {
        if lower.starts_with(p) {
            let rest = &code[p.len()..];
            return Some(format!("{}{}", p.to_uppercase(), rest));
        }
    }
    Some(code.to_string())
}

/// 从名称匹配标的。
///
/// 多个候选时返回 `Multiple`——调用方必须让用户确认，**不得自动选第一个**。
pub fn match_by_name(universe: &[SymbolInfo], keyword: &str) -> NameMatch {
    let kw = keyword.trim();
    if kw.is_empty() {
        return NameMatch::NotFound;
    }

    let exact: Vec<SymbolInfo> = universe.iter().filter(|s| s.name == kw).cloned().collect();
    if exact.len() == 1 {
        return NameMatch::Unique(exact[0].clone());
    }
    if exact.len() > 1 {
        return NameMatch::Multiple(exact);
    }

    let contains: Vec<SymbolInfo> = universe
        .iter()
        .filter(|s| s.name.contains(kw))
        .cloned()
        .collect();
    if contains.len() == 1 {
        return NameMatch::Unique(contains[0].clone());
    }
    if contains.len() > 1 {
        return NameMatch::Multiple(contains);
    }

    NameMatch::NotFound
}

/// 判定板块类型。
pub fn board_of(symbol: &str) -> Option<&'static str> {
    let s = symbol.to_lowercase();
    if !s.starts_with("sh") && !s.starts_with("sz") && !s.starts_with("bj") {
        return None;
    }
    let code = &s[2..];
    // 代码去掉交易所后缀
    let num = code.trim_end_matches(".sh").trim_end_matches(".sz").trim_end_matches(".bj");
    let num = num.trim_start_matches('6');

    if s.starts_with("bj") {
        return Some("北交所");
    }
    if num.starts_with("688") {
        return Some("科创板");
    }
    if num.starts_with("300") || num.starts_with("301") {
        return Some("创业板");
    }
    if code.starts_with("68") {
        return Some("科创板");
    }
    Some("主板")
}

/// 判定涨跌停比例（百分比）。
///
/// **重要**：实际涨跌停以行情返回的 `price_ceiling` / `price_floor` 为准，
/// 此处仅作兜底估算（`PRD.md` FR-3.3.2.1）。
pub fn limit_pct(symbol: &str, is_st: bool) -> f64 {
    match board_of(symbol) {
        Some("创业板") | Some("科创板") => 20.0,
        Some("北交所") => 30.0,
        _ => {
            if is_st {
                5.0
            } else {
                10.0
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sym(code: &str, name: &str) -> SymbolInfo {
        SymbolInfo {
            symbol: code.to_string(),
            name: name.to_string(),
            market: "A".to_string(),
            board: board_of(code).map(|s| s.to_string()),
            is_st: false,
        }
    }

    #[test]
    fn valid_codes_accepted() {
        assert!(validate_code("sh600519"));
        assert!(validate_code("sz000001"));
        assert!(validate_code("bj430047"));
        assert!(validate_code("sh600519.SS"));
    }

    #[test]
    fn injection_and_traversal_rejected() {
        // §4B.3 的注入串与路径穿越用例
        for bad in [
            "../../etc/passwd",
            "sh600519; rm -rf /",
            "sh600519`whoami`",
            "sh600519$(id)",
            "sh600519|cat",
            "",
            "sh600519\nrm",
            "..",
            "sh..600519",
            "sh600519; DROP TABLE symbols;--",
        ] {
            assert!(
                !validate_code(bad),
                "危险代码未被拒绝：{bad:?}"
            );
        }
        // 超长
        assert!(!validate_code(&"a".repeat(100)));
    }

    #[test]
    fn normalize_works() {
        assert_eq!(normalize_code("sh600519").as_deref(), Some("SH600519"));
        assert_eq!(normalize_code("SZ000001").as_deref(), Some("SZ000001"));
        assert_eq!(normalize_code("../../etc/passwd"), None);
    }

    #[test]
    fn board_detection() {
        assert_eq!(board_of("sh600519"), Some("主板"));
        assert_eq!(board_of("sz300750"), Some("创业板"));
        assert_eq!(board_of("sh688981"), Some("科创板"));
        assert_eq!(board_of("bj430047"), Some("北交所"));
    }

    #[test]
    fn limit_pct_rules() {
        assert_eq!(limit_pct("sh600519", false), 10.0);
        assert_eq!(limit_pct("sh600519", true), 5.0);
        assert_eq!(limit_pct("sz300750", false), 20.0);
        assert_eq!(limit_pct("sh688981", false), 20.0);
        assert_eq!(limit_pct("bj430047", false), 30.0);
    }

    #[test]
    fn name_match_single_is_unique() {
        let universe = vec![sym("sh600519", "贵州茅台"), sym("sz000001", "平安银行")];
        match match_by_name(&universe, "贵州茅台") {
            NameMatch::Unique(s) => assert_eq!(s.symbol, "sh600519"),
            _ => panic!("应当唯一匹配"),
        }
    }

    #[test]
    fn name_match_multiple_does_not_auto_pick() {
        // 关键纪律：多候选时不得自动选
        let universe = vec![sym("sh600519", "贵州茅台"), sym("sz000858", "贵州茅台B")];
        match match_by_name(&universe, "茅台") {
            NameMatch::Multiple(c) => assert_eq!(c.len(), 2),
            _ => panic!("多候选时必须返回 Multiple"),
        }
    }

    #[test]
    fn name_match_not_found() {
        let universe = vec![sym("sh600519", "贵州茅台")];
        assert!(matches!(
            match_by_name(&universe, "不存在的公司"),
            NameMatch::NotFound
        ));
    }
}
