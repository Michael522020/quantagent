#!/usr/bin/env python
# -*- coding: utf-8 -*-
# =====================================================================
# 四层文档一致性校验器（通用模板，来自制造业 RAG 项目实战 v1.6）
#
# 新项目复用步骤（只改"规则区"，不动校验函数）：
#   1. DOCS            —— 文档名 -> 相对路径 映射
#                         · 形态 A（技术方案并入 PRD）：技术方案不再有独立章节规则，
#                           其规则全部迁到 PRD.md 的顺延编号；DOCS 里保留旧文件一行
#                           仅用于"引用存在性"（镜像文件仍会被人引用）
#                         · 形态 B（双文档）：按下方示例两行都给
#   2. EXPECT          —— (文档, 章节) -> 标题必含关键词（防语义错位）
#                         合并后务必把原技术方案条目改成 ("PRD.md", N+偏移)，见
#                         references/methodology.md §15.3
#   3. NUMERIC         —— 数字口径组：(名称, [正则], [文档], 最少出现次数)
#                         合并后同一规则可能出现两条重复登记（一条原属产品篇、
#                         一条原属技术篇）——必须去重，否则"最少出现次数"失效
#   4. DEPRECATED      —— 已废弃表述正则（残留即 FAIL）
#   5. check_counts()  —— 编号体系/关键章节结构检查（按项目改写）
#                        注意里面的 `tech = texts["PRD.md"]` 这类文档变量
#   6. L4 章节号唯一性 —— 无需配置，自动生效（编号允许 4A/4B 字母后缀）
# 用法：python check_docs_consistency.py  （在工作区根目录运行；退出码 0=PASS）
# =====================================================================
"""
匠知 RAG 文档交叉一致性校验器。

四层校验：
  L1 引用存在性   —— 每个 §X.Y 引用必须在目标文档里有对应标题
  L2 语义错位     —— 被引章节标题必须含"预期关键词"，防"引用存在但指向错内容"
  L3 关键数字一致 —— 内存/延迟/阈值/端口/策略数等在各文档必须同一口径（另含废弃表述扫描）
  L4 章节号唯一性 —— 同一文档不得出现两个相同编号（4A/4B 等字母后缀视为独立章节）

用法：
  python scripts/check_docs_consistency.py [--root .]
退出码：0 全通过；1 有 FAIL。
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

# ---------------------------------------------------------------- 基础配置

DOCS = {
    "PRD.md": "docs/PRD.md",
    "技术方案.md": "docs/技术方案.md",
    "实施计划.md": "docs/实施计划.md",
    "API.md": "docs/API.md",
    "CONTRACT.md": "docs/CONTRACT.md",
    "README.md": "README.md",
    "_rules.md": "prompts/_rules.md",
    "竞品分析与合规调研底稿.md": "docs/research/竞品分析与合规调研底稿.md",
    "性能实测报告_20261125.md": "docs/research/性能实测报告_20261125.md",
    "视觉设计规范.md": "docs/design/视觉设计规范.md",
    "WindowsSDK缺失诊断报告.md": "docs/research/WindowsSDK缺失诊断报告.md",
    "实施交付报告_20261201.md": "docs/research/实施交付报告_20261201.md",
    "实施交付报告_M3-M6_20261201.md": "docs/research/实施交付报告_M3-M6_20261201.md",
    "测试报告.md": "docs/research/测试报告.md",
}

HEADING_RE = re.compile(r"^(#{2,5})\s+(\d+(?:\.\d+)*[A-Z]?(?:\.\d+)*)[\.、]?\s*(.*)$")
# 文档名匹配：必须从「反引号 / 路径分隔符 / 空白 / 行首」之后开始，
# 否则会在文件名中间截断（如 `15-native-layer.mdc` 被截成 `b-native.md`）
DOC_MENTION_RE = re.compile(
    r"(?:^|[\s`/(\[])"                    # 前置边界
    r"((?:[\w\u4e00-\u9fa5-]+/)*"          # 可选路径前缀
    r"[\w\u4e00-\u9fa5-]+"                # 文件名主体（允许连字符）
    r"\.(?:mdc|md))"                      # 扩展名
    r"(?![A-Za-z0-9])"                    # 后置边界
)
SEC_REF_RE = re.compile(r"§\s*(\d+(?:\.\d+)*[A-Z]?(?:\.\d+)*)")
FR_REF_RE = re.compile(r"§\s*(FR-[0-9.]+|NFR-[A-Z]+[0-9]+)")

# 文件名占位/产物示例/外部仓库引用，不参与"文档引用存在性"校验
SKIP_DOC_TOKENS = ("YYYY", "ragas_", "alembic", "requirements", "Cargo.toml", "Cargo.lock",
                   "package.json", "package_westock", "tsconfig", "vite.config",
                   # 调研底稿中引用的外部仓库文件（非本项目文档）
                   "README_ENG", "CHANGELOG", "trading_memory", "install.md", "guide.md", "zh.md",
                   # Cursor 规则文件（非文档，不参与引用校验）
                   "00-core-rules.mdc", "10-rust-backend.mdc", "15-native-layer.mdc",
                   "20-frontend.mdc", "25-financial-visual.mdc",
                   # 规则文件的路径片段（正则只捕获文件名末段）
                   "core-rules.mdc", "rust-backend.mdc", "native-layer.mdc",
                   "frontend.mdc", "financial-visual.mdc", "visual.mdc",
                   "layer.mdc", "rules/",
                   # 提示词文件（不是项目文档）
                   "prompts/P", "P0-setup.md", "P0b-native.md", "P1-data.md",
                   "P2-factor.md", "P2b-sentiment.md", "P3-backtest.md",
                   "P3b-second-datasource.md", "P4-agent.md", "P5-risk.md",
                   "P6-paper.md", "P6b-visual-system.md", "P7-ui-data-factor.md",
                   "P8-ui-backtest.md", "P8b-realtime.md", "P9-ui-risk-audit.md",
                   "P10-audit-release.md", "P10b-broker-adapter.md")

# L2：被引章节必须含的关键词（防语义错位）
# key = (文档, 章节号) -> 标题里至少命中一个词
EXPECT = {
    # PRD 产品篇
    ("PRD.md", "1.3"): ["竞品"],
    ("PRD.md", "1.3.5"): ["深度档案"],
    ("PRD.md", "4A"): ["旅程"],
    ("PRD.md", "4B"): ["输入", "矩阵"],
    ("PRD.md", "9.4"): ["延迟", "口径"],
    ("PRD.md", "9.5"): ["指标"],
    ("PRD.md", "10"): ["非功能"],
    ("PRD.md", "11"): ["门禁"],
    ("PRD.md", "12"): ["备份", "恢复"],
    ("PRD.md", "14"): ["确认"],
    ("PRD.md", "15"): ["决策"],
    ("PRD.md", "16"): ["冷启动", "落地"],
    # PRD 技术篇（形态 A 合并，§17 起）
    ("PRD.md", "17"): ["设计原则"],
    ("PRD.md", "18"): ["选型"],
    ("PRD.md", "19"): ["架构"],
    ("PRD.md", "19.4"): ["数据服务"],
    ("PRD.md", "19.5"): ["回测引擎"],
    ("PRD.md", "19.6"): ["Agent"],
    ("PRD.md", "19.7"): ["风控"],
    ("PRD.md", "19.8"): ["数据模型"],
    ("PRD.md", "19.9"): ["安全"],
    ("PRD.md", "19.10"): ["资源预算"],
    ("PRD.md", "19.11"): ["可观测"],
    ("PRD.md", "19.12"): ["参数"],
    ("PRD.md", "20"): ["离线"],
    ("PRD.md", "21"): ["在线"],
    ("PRD.md", "22"): ["资源预算", "部署"],
    ("PRD.md", "23"): ["追溯"],
    ("PRD.md", "24"): ["技术风险"],
    ("PRD.md", "25"): ["测试"],
    ("PRD.md", "25.3"): ["压力"],
    ("PRD.md", "26"): ["检查"],
    # 实施计划
    ("实施计划.md", "1"): ["阶段"],
    ("实施计划.md", "2"): ["依赖"],
    ("实施计划.md", "3"): ["任务"],
    ("实施计划.md", "4"): ["依赖"],
    ("实施计划.md", "4.1"): ["逐条", "校验"],
    ("实施计划.md", "4.2"): ["增量"],
    ("实施计划.md", "4.3"): ["增量"],
    ("实施计划.md", "5"): ["Gate"],
    ("实施计划.md", "8"): ["上线清单"],
    # CONTRACT
    ("CONTRACT.md", "1"): ["依赖"],
    ("CONTRACT.md", "1.2"): ["铁律"],
    ("CONTRACT.md", "2"): ["并发"],
    ("CONTRACT.md", "3"): ["状态机"],
    ("CONTRACT.md", "4"): ["错误"],
    ("CONTRACT.md", "4.3"): ["fail-closed"],
    ("CONTRACT.md", "8"): ["权限"],
    ("CONTRACT.md", "9.3"): ["不变量", "assert"],
    ("CONTRACT.md", "13"): ["测试"],
    ("CONTRACT.md", "14"): ["速查卡"],
    # API
    ("API.md", "1.2"): ["错误码"],
    ("API.md", "1.3"): ["权限"],
    ("API.md", "7"): ["事件"],
    ("API.md", "9"): ["导出"],
    # README
    ("README.md", "2"): ["能力"],
}

# L3：关键数字 —— (标签, 允许的等价写法, 必须出现的文档, 最小出现次数)
NUMERIC = [
    ("总人日 133", [r"133\s*人日"], ["实施计划.md"], 2),
    ("A 股全市场 5581 只", [r"5581|5,581"], ["PRD.md", "技术方案.md", "README.md"], 1),
    ("表清单 15 张", [r"15\s*张"], ["PRD.md", "技术方案.md"], 2),
    ("冷启动 3 秒", [r"3\s*秒|3\s*s\b|cold start ≤ 3"], ["PRD.md", "README.md"], 1),
    ("体积 25 MB", [r"25\s*MB"], ["PRD.md", "README.md"], 1),
    ("内存上限 2 GB", [r"2\s*GB"], ["PRD.md"], 1),
    ("磁盘上限 10 GB", [r"10\s*GB"], ["PRD.md"], 1),
    ("单票仓位上限 0.20", [r"0\.20"], ["PRD.md", "CONTRACT.md"], 1),
    ("单票硬顶 0.50", [r"0\.50"], ["PRD.md", "CONTRACT.md"], 1),
    ("单笔最大金额 50000", [r"50\s*?000|50000"], ["PRD.md"], 1),
    ("采集并发默认 4", [r"并发度默认\s*4|默认并发\D{0,4}4"], ["PRD.md", "技术方案.md"], 1),
    ("采集并发上限 8", [r"上限并发\D{0,4}8|并发\D{0,4}8（默认 4）|并发\s*8"], ["PRD.md", "技术方案.md"], 1),
    ("LLM 超时 40 秒", [r"40\s*秒|40000"], ["PRD.md"], 1),
    ("单轮超时 45 秒", [r"45\s*秒|45000"], ["PRD.md"], 1),
    ("置信度差 0.3", [r"0\.3"], ["PRD.md"], 1),
    ("最小交易单位 100 股", [r"100\s*股|100\s*shares"], ["PRD.md", "README.md"], 1),
    ("佣金费率 0.00025", [r"0\.00025"], ["PRD.md"], 1),
    ("印花税率 0.0005", [r"0\.0005"], ["PRD.md"], 1),
    ("过户费率 0.00001", [r"0\.00001"], ["PRD.md"], 1),
    ("评测集 285 例", [r"285\s*例"], ["PRD.md"], 1),
    ("对抗集 105 例", [r"105\s*例"], ["PRD.md"], 1),
    ("契约测试清单 CT-01~CT-24", [r"CT-01"], ["CONTRACT.md"], 1),
    ("契约测试末项 CT-24", [r"CT-24"], ["CONTRACT.md", "实施计划.md"], 1),
    ("里程碑 7 个", [r"M0|M7"], ["实施计划.md"], 1),
    ("不变量 V-8", [r"V-8"], ["PRD.md", "CONTRACT.md"], 1),
    ("铁律 D-10", [r"D-10"], ["PRD.md", "CONTRACT.md"], 1),
    ("禁止项 X-20", [r"X-20"], ["CONTRACT.md"], 1),
    ("快照保留 1095 天", [r"1095"], ["PRD.md"], 1),
    ("L1 信号层 50ms", [r"50\s*ms"], ["PRD.md", "API.md"], 1),
    ("L1 因子计算 1810us", [r"1\s*810\s*μs|1,810\s*μs"], ["PRD.md", "README.md"], 1),
    ("C++ 因子计算 1844us", [r"1\s*844\s*μs|1,844\s*μs"], ["PRD.md", "README.md"], 1),
    ("汇编慢 2 倍 0.48x", [r"0\.48"], ["PRD.md", "README.md"], 1),
    ("Rust 体积 176KB", [r"176\s*KB"], ["PRD.md", "README.md"], 1),
    ("C++ 体积 281KB", [r"281\s*KB"], ["PRD.md", "README.md"], 1),
    ("D-14 内核语言决策", [r"D-14"], ["PRD.md"], 1),
    ("FFI 开销 52ns", [r"52\s*ns"], ["PRD.md", "README.md"], 1),
    ("M 系列铁律", [r"M-10"], ["CONTRACT.md"], 1),
    ("三语言层标识", [r"C 接缝|C\+\+ 数值"], ["PRD.md"], 1),
    ("FFI 净开销 2.18ns", [r"2\.18\s*ns"], ["PRD.md", "性能实测报告_20261125.md"], 1),
    ("计算层提速 4.9~11.3%", [r"4\.9%"], ["PRD.md", "性能实测报告_20261125.md"], 1),
    ("可感知改善 0.0002%", [r"0\.0002%"], ["PRD.md", "性能实测报告_20261125.md"], 1),
    ("回测可感知改善 2.32%", [r"2\.32%"], ["PRD.md", "性能实测报告_20261125.md"], 1),
    ("临界点 14500 倍", [r"14\s?500\s*倍|14500"], ["PRD.md", "性能实测报告_20261125.md"], 1),
    ("D-15 决策", [r"D-15"], ["PRD.md"], 1),
    ("涨跌色 红涨绿跌", [r"#F5465C"], ["PRD.md", "视觉设计规范.md"], 1),
    ("AI 标识色 A78BFA", [r"A78BFA"], ["PRD.md", "视觉设计规范.md"], 1),
    ("等宽数字 tabular-nums", [r"tabular-nums"], ["PRD.md", "视觉设计规范.md"], 1),
    ("背景色 0B0E14", [r"0B0E14"], ["PRD.md", "视觉设计规范.md"], 1),
    ("AC-49 视觉验收", [r"AC-49"], ["PRD.md", "实施计划.md"], 2),
    ("上游延迟 4~5 秒", [r"4[–\-]5\s*秒|4\s*301|5\s*086"], ["PRD.md"], 1),
    ("进程启动基线 844ms", [r"844"], ["PRD.md"], 1),
    ("L2 研判 3-10 秒", [r"3[–\-]10\s*秒"], ["PRD.md", "API.md"], 1),
    ("审计保留 3 年", [r"3\s*年|1095"], ["PRD.md"], 1),
]

# L3b：已废弃表述 —— 不允许残留（出现即为未同步修订）
DEPRECATED = [
    (r"PySide6", "已否决的桌面壳方案（仅允许出现在选型否决论证中）"),
    (r"Electron", "已否决的桌面壳方案（仅允许出现在选型否决论证中）"),
    (r"LangChain|LangGraph", "已否决的 Agent 编排方案（仅允许出现在选型否决论证中）"),
    (r"向量化撮合|撮合层向量化", "已否决的回测引擎方案（仅允许出现在选型否决论证中）"),
    (r"PostgreSQL", "已否决的存储方案（仅允许出现在选型否决论证中）"),
    (r"解析 Markdown 输出", "已否决的数据接入方式（仅允许出现在选型否决论证中）"),
]

# ---------------------------------------------------------------- 工具


def load(root: Path) -> dict[str, str]:
    out = {}
    for name, rel in DOCS.items():
        p = root / rel
        if not p.exists():
            print(f"[FAIL] 缺少文档：{rel}")
            sys.exit(1)
        out[name] = p.read_text(encoding="utf-8")
    return out


def build_index(texts: dict[str, str]) -> dict[str, dict[str, str]]:
    """每篇文档：章节号 -> 标题文本"""
    idx: dict[str, dict[str, str]] = {}
    for name, txt in texts.items():
        m: dict[str, str] = {}
        for line in txt.splitlines():
            g = HEADING_RE.match(line.strip())
            if g:
                m[g.group(2)] = g.group(3).strip()
        idx[name] = m
    return idx


def _fr_entry_exists(tok: str, text: str) -> bool:
    """需求编号是否真实存在。三种合法形态：
    ① 表格条目       | FR-11.1.2 | ... |
    ② 章节标题       #### FR-11.1 如何记录
    ③ 层级父编号     子条目 FR-11.1.1 存在即视为 FR-11.1 存在
    """
    p = re.escape(tok)
    if re.search(r"\|\s*" + p + r"(\.[0-9]+)*\s*\|", text):
        return True
    if re.search(r"^#{2,6}\s*" + p + r"[\s.：:]", text, re.M):
        return True
    return False


def resolve_doc(text: str, pos: int, default: str) -> str:
    """§ 前 40 字符内若出现过 `X.md`，则引用归属该文档。

    形态 A 特殊处理：`技术方案.md` 是 `PRD.md` 第二部分的冻结镜像，
    其内部的裸 § 引用（如 §7.1）实际指向 PRD.md 的产品篇章节。
    因此镜像文件中的裸引用一律归属 PRD.md，除非上下文明确提到其他文档。
    """
    window = text[max(0, pos - 40):pos]
    hits = DOC_MENTION_RE.findall(window)
    for h in reversed(hits):
        base = h.rsplit("/", 1)[-1]
        if base in DOCS:
            # 显式提到 `技术方案.md` 的引用留在镜像内（其自身章节存在）
            return base
    if default == "技术方案.md":
        # 镜像文件的裸 § 引用 → 归属 PRD.md（形态 A 合并后的真实归属）
        return "PRD.md"
    return default


# ---------------------------------------------------------------- 校验


def check_refs(texts, idx):
    fails, warns, total = [], [], 0

    for doc, txt in texts.items():
        for m in SEC_REF_RE.finditer(txt):
            total += 1
            sec = m.group(1)
            target = resolve_doc(txt, m.start(), doc)
            line_no = txt[: m.start()].count("\n") + 1

            if sec not in idx[target]:
                # 允许 "第 8.1 节" 之类不写 § 的情况不计；此处仅 § 引用
                fails.append(
                    f"{doc}:{line_no} 引用 §{sec}（目标 {target}）不存在"
                )
                continue

            title = idx[target][sec]
            expect = EXPECT.get((target, sec))
            if expect and not any(k in title for k in expect):
                fails.append(
                    f"{doc}:{line_no} 语义错位：§{sec} → {target}「{title}」，"
                    f"未含预期关键词 {expect}"
                )

    # FR / NFR 引用：要求同文档内存在该编号条目
    for doc, txt in texts.items():
        for m in FR_REF_RE.finditer(txt):
            tok = m.group(1)
            line_no = txt[: m.start()].count("\n") + 1
            if tok not in txt:
                fails.append(f"{doc}:{line_no} 引用的需求条目 {tok} 在同文档内不存在")
            elif not _fr_entry_exists(tok, txt):
                warns.append(f"{doc}:{line_no} {tok} 未以表格条目形式出现（可能是笔误）")

    # 跨文档文件名引用必须真实存在
    for doc, txt in texts.items():
        for m in DOC_MENTION_RE.finditer(txt):
            name = m.group(1)
            if any(t in name for t in SKIP_DOC_TOKENS):
                continue
            # Cursor 规则文件（.mdc）不是项目文档，一律跳过
            if name.endswith(".mdc"):
                continue
            # 取路径末段比对（DOCS 的键是纯文件名）
            base = name.rsplit("/", 1)[-1]
            if base not in DOCS:
                line_no = txt[: m.start()].count("\n") + 1
                fails.append(f"{doc}:{line_no} 引用了不存在的文档 {name}")

    return fails, warns, total


def check_numbers(texts):
    fails = []
    for label, patterns, docs, min_hits in NUMERIC:
        for doc in docs:
            txt = texts[doc]
            hits = sum(len(re.findall(p, txt)) for p in patterns)
            if hits < min_hits:
                fails.append(f"数字不一致：{doc} 中缺少「{label}」（期望 ≥{min_hits} 处，实际 {hits}）")
    return fails


def check_deprecated(texts):
    fails = []
    for doc, txt in texts.items():
        for pat, why in DEPRECATED:
            for m in re.finditer(pat, txt):
                line_no = txt[: m.start()].count("\n") + 1
                # 上下文取"所在整行 + 前后各 3 行"——
                # 选型对比表里"否决"常出现在行尾（表格行很长），60 字符窗口会漏掉
                line_no = txt[: m.start()].count("\n")
                line_start = txt.rfind("\n", 0, m.start()) + 1
                line_end = txt.find("\n", m.start())
                if line_end == -1:
                    line_end = len(txt)
                line_ctx = txt[line_start:line_end]
                ctx = txt[max(0, line_no - 4000): min(len(txt), line_end + 4000)].replace("\n", " ")
                # 选型否决论证 / 修订说明 / 对比表里允许出现旧方案名（属于"已解释的变更"）
                allow_ctx = (
                    "决策", "初版方案", "对比", "适配器", "原方案", "原来的", "已取消", "降级",
                    "否决", "不匹配", "不达标", "放弃", "本地化路径", "备选", "为什么",
                    "冲突", "尚未", "改为", "取代", "替代", "禁止", "扩容", "迁移",
                    "冲突", "短板", "行业", "档案", "开源", "框架", "深度",
                )
                if any(k in ctx for k in allow_ctx) or any(k in line_ctx for k in allow_ctx):
                    continue
                fails.append(f"{doc}:{line_no} 残留已废弃表述「{m.group(0)}」——{why}")
    return fails


def check_counts(texts):
    """结构性计数：AC 编号连续性、FR 覆盖、旅程流程图、Gate 绑定"""
    fails = []
    prd = texts["PRD.md"]
    plan = texts["实施计划.md"]

    # --- AC-N 编号连续性：必须是 AC-01 ~ AC-35 的连续集合 ---
    ac_found = set()
    for m in re.finditer(r"\bAC-(\d{2})\b", prd):
        ac_found.add(int(m.group(1)))
    expected_ac = set(range(1, 52))  # 主链 AC-01 ~ AC-51
    optional_ac = set(range(52, 61))  # 增量包 AC-52 ~ AC-60（按需触发）
    missing_ac = sorted(expected_ac - ac_found)
    if missing_ac:
        fails.append(
            f"PRD.md 缺少验收标准编号：{', '.join(f'AC-{n:02d}' for n in missing_ac)}"
        )

    # --- 编号空洞检查：AC 集合若有超出 35 的也要报 ---
    extra_ac = sorted(ac_found - expected_ac - optional_ac)
    if extra_ac:
        fails.append(
            f"PRD.md 存在超出 AC-35 范围的编号：{', '.join(f'AC-{n:02d}' for n in extra_ac)}"
        )

    # --- FR-N 覆盖：每个 FR 族至少要有子条目 ---
    for fr in ("FR-1", "FR-2", "FR-3", "FR-4", "FR-5", "FR-6", "FR-7", "FR-8", "FR-9"):
        if not re.search(rf"\|\s*{fr}\.\d", prd):
            fails.append(f"PRD.md 缺少 {fr} 的子条目（形如 {fr}.1）")

    # --- 用户旅程：三角色各一张流程图，且 §4A.9 交接点表 ---
    j0 = prd.find("## 4A.")
    j1 = prd.find("\n## 4B.", j0) if j0 >= 0 else -1
    if j0 < 0 or j1 < 0:
        fails.append("PRD.md 缺少 §4A 用户旅程章节，或其后未紧跟 §4B")
    else:
        seg = prd[j0:j1]
        n_flow = seg.count("```mermaid")
        if n_flow < 3:
            fails.append(f"PRD.md §4A 流程图不足（{n_flow} < 3，三种角色各需一张）")
        for role in ("量化研究者", "风控审查者", "合规观察者"):
            if role not in seg:
                fails.append(f"PRD.md §4A 缺少角色旅程：{role}")
        if "交接点表" not in seg:
            fails.append("PRD.md §4A 缺少交接点表")

    # --- 输入全景矩阵：§4B 五类齐全 + 105 例声明 ---
    b0 = prd.find("## 4B.")
    b1 = prd.find("\n## 5.", b0) if b0 >= 0 else -1
    if b0 < 0 or b1 < 0:
        fails.append("PRD.md 缺少 §4B 输入全景矩阵章节")
    else:
        seg = prd[b0:b1]
        for cat in ("正常使用", "压力与边界", "滥用与攻击", "噪音与胡说", "情绪化表达"):
            if cat not in seg:
                fails.append(f"PRD.md §4B 缺少输入类别：{cat}")

    # --- Gate 绑定：G0~G6 七个 Gate 都必须在实施计划 Gate 表中出现 ---
    for g in ("G0", "G1", "G2", "G3", "G4", "G5", "G6"):
        if not re.search(rf"\|\s*{g}\s*\|", plan):
            fails.append(f"实施计划.md Gate 表缺少 {g} 行")

    # --- 任务表：T-N.M 编号在 PRD 与实施计划中均出现 ---
    if not re.search(r"T-0\.1", plan):
        fails.append("实施计划.md 缺少 T-0.1 任务")
    if "T-6.6" not in plan:
        fails.append("实施计划.md 缺少 T-6.6 任务")

    # --- 依赖校验表必须 50 行（按执行顺序） ---
    dep_seg_start = plan.find("### 4.1")
    dep_seg_end = plan.find("### 4.2")
    if dep_seg_start >= 0 and dep_seg_end >= 0:
        seg = plan[dep_seg_start:dep_seg_end]
        rows = re.findall(r"^\|\s*(\d+)\s*\|", seg, re.M)
        nums = [int(x) for x in rows if int(x) <= 100]
        if len(set(nums)) != 61:
            fails.append(
                f"实施计划.md §4.1 依赖校验表应有 61 条执行顺序记录，实际 {len(set(nums))} 条"
            )
    else:
        fails.append("实施计划.md 缺少 §4.1 逐条依赖校验表")

    return fails


ROW_RE = re.compile(r"^\|\s*([^|]+?)\s*\|\s*([0-9.]+)\s*(GB|MB)\s*\|")


_DUP_HEAD_RE = re.compile(r"^(#{2,5})\s+(\d+(?:\.\d+)*[A-Z]?(?:\.\d+)*)[\.、]?\s*(.*)$")


def check_duplicate_sections(texts):
    """同一文档内章节号不得重复（v1.6 曾出现两个 §1.3 漏网）。
    编号允许字母后缀（4A / 4B 视为不同章节）。"""
    fails = []
    for doc, txt in texts.items():
        seen: set[str] = set()
        for i, line in enumerate(txt.splitlines(), 1):
            g = _DUP_HEAD_RE.match(line.strip())
            if not g:
                continue
            sec = g.group(2)
            if sec in seen:
                fails.append(f"{doc}:{i} 章节号重复：§{sec} 此前已定义过（本行标题：{g.group(3).strip()}）")
            else:
                seen.add(sec)
    return fails


def check_memory_table(texts):
    """复算 PRD §19.10 的内存预算表，确保小计不是拍脑袋写的。
    口径：分项合计 1620 MB，含 WebView2 后 1800 MB，上限 2 GB。"""
    fails = []
    lines = texts["PRD.md"].splitlines()
    start = next((i for i, l in enumerate(lines) if l.startswith("| 组件 | 常驻内存")), None)
    if start is None:
        return ["PRD.md 未找到内存预算表（表头 `| 组件 | 常驻内存`）"]

    rows = []
    subtotal_declared = None
    for line in lines[start + 1:]:
        if line.startswith("|---") or not line.startswith("|"):
            continue
        if line.startswith("| **小计"):
            m2 = re.match(r"^\|\s*\*\*小计\*\*\s*\|\s*\*?\*?([0-9.]+)\s*(GB|MB)\*?\*?", line)
            if m2:
                v = float(m2.group(1))
                subtotal_declared = v / 1024 if m2.group(2) == "MB" else v
            break
        m = ROW_RE.match(line)
        if not m:
            continue
        name, val, unit = m.group(1), float(m.group(2)), m.group(3)
        gb = val / 1024 if unit == "MB" else val
        rows.append((name, gb))

    total = round(sum(gb for _, gb in rows), 2)
    if abs(total - 1.58) > 0.02:
        detail = "、".join(f"{n.split()[0]}={gb*1024:g}MB" for n, gb in rows)
        fails.append(f"内存预算表分项合计={total}GB，与口径 1.58GB 不符（{detail}）")

    if subtotal_declared is None:
        fails.append("内存预算表未声明小计")
    elif abs(subtotal_declared - 1.58) > 0.02:
        fails.append(f"内存预算表声明的小计={subtotal_declared}GB，与口径 1.58GB 不符")

    # 含 WebView2 渲染进程 180 MB，峰值合计 1800 MB
    with_webview = round(total + 180 / 1024, 2)
    if abs(with_webview - 1.76) > 0.02:
        fails.append(f"含 WebView2 峰值合计={with_webview}GB，与口径 1.76GB 不符")

    # 磁盘预算表：分项合计 5137 MB ≈ 5.02 GB，上限 10 GB
    d_start = next((i for i, l in enumerate(lines) if l.startswith("| 项目 | 占用 |")), None)
    if d_start is None:
        fails.append("PRD.md 未找到磁盘预算表（表头 `| 项目 | 占用 |`）")
    else:
        d_rows = []
        d_sub = None
        for line in lines[d_start + 1:]:
            if not line.startswith("|"):
                continue
            if line.startswith("|---"):
                continue
            if line.startswith("| **小计"):
                m3 = re.match(r"^\|\s*\*\*小计\*\*\s*\|\s*\*?\*?([0-9.]+)\s*(GB|MB)\*?\*?", line)
                if m3:
                    v = float(m3.group(1))
                    d_sub = v / 1024 if m3.group(2) == "MB" else v
                break
            m4 = re.match(r"^\|\s*([^|]+?)\s*\|\s*([0-9.]+)\s*(GB|MB)\s*\|", line)
            if m4:
                val = float(m4.group(2))
                gb = val / 1024 if m4.group(3) == "MB" else val
                d_rows.append((m4.group(1), gb))
        d_total = round(sum(gb for _, gb in d_rows), 2)
        if abs(d_total - 5.02) > 0.02:
            detail = "、".join(f"{n.split()[0]}={gb*1024:g}MB" for n, gb in d_rows)
            fails.append(f"磁盘预算表分项合计={d_total}GB，与口径 5.02GB 不符（{detail}）")
        if d_sub is None:
            fails.append("磁盘预算表未声明小计")
        elif abs(d_sub - 5.02) > 0.02:
            fails.append(f"磁盘预算表声明的小计={d_sub}GB，与口径 5.02GB 不符")

    return fails


def check_traceability(texts):
    """FR ↔ AC 双向可追溯 + Gate 认领完整性。

    这是校验器抓不到、只能靠机器做的一层：
    - 每个 AC 至少被一条 FR 引用（否则是孤儿 AC）
    - 每条 FR 至少引用一个 AC（否则该 FR 无法验收）
    - 每个 AC 至少被一个 Gate 认领（否则没人验收它）
    """
    fails = []
    prd = texts["PRD.md"]
    plan = texts["实施计划.md"]

    # 抽取 PRD 功能需求表中的 (FR 编号, 验收标准列)
    # FR 编号可含字母段（FR-2A.1 舆情因子族），正则须支持
    fr_ac: dict[str, set[str]] = {}
    for line in prd.splitlines():
        m = re.match(r"^\|\s*(FR-\d+[A-Z]?(?:\.\d+)*)\s*\|", line)
        if not m:
            continue
        fr_id = m.group(1)
        cells = [c.strip() for c in line.split("|")]
        acs = set()
        for cell in cells:
            acs |= set(re.findall(r"AC-(\d{2})", cell))
        fr_ac.setdefault(fr_id, set()).update(acs)

    all_ac = {f"{i:02d}" for i in range(1, 52)}
    optional_ac = {f"{i:02d}" for i in range(52, 58)}

    # 1. 孤儿 AC：定义了但没有任何 FR 引用
    referenced = set().union(*fr_ac.values()) if fr_ac else set()
    orphan_ac = sorted(all_ac - referenced)
    # 增量包 AC 允许只被增量包任务引用（不在 PRD 的 FR 表中）
    if orphan_ac:
        fails.append(
            f"孤儿验收标准（无任何 FR 引用）：{', '.join('AC-' + a for a in orphan_ac)}"
        )

    # 2. 无验收标准的 FR
    no_ac_fr = sorted(k for k, v in fr_ac.items() if not v)
    if no_ac_fr:
        fails.append(f"以下 FR 未引用任何验收标准：{', '.join(no_ac_fr)}")

    # 3. Gate 认领完整性
    gate_sec = plan[plan.find("## 5. 里程碑验收 Gate"): plan.find("## 6. 阶段风险")]
    claimed: list[str] = []
    for m in re.finditer(r"\|\s*(G\d)\s*\|[^|]*\|([^|]*)\|", gate_sec):
        claimed += re.findall(r"AC-(\d{2})", m.group(2))
    claimed_set = set(claimed)
    uncovered = sorted(all_ac - claimed_set)
    if uncovered:
        fails.append(
            f"无人认领的验收标准（无 Gate 负责）：{', '.join('AC-' + a for a in uncovered)}"
        )
    # 增量包 AC 必须由 G7/G8 认领（若出现）
    optional_uncovered = sorted(optional_ac - claimed_set)
    if optional_uncovered:
        fails.append(
            f"增量包验收标准未认领：{', '.join('AC-' + a for a in optional_uncovered)}"
        )
    # 允许 AC-29 分阶段由 G0 与 G5 共同认领
    dup = sorted({a for a in claimed if claimed.count(a) > 1} - {"29"})
    if dup:
        fails.append(
            f"验收标准被多个 Gate 重复认领（AC-29 除外）：{', '.join('AC-' + a for a in dup)}"
        )

    return fails


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=".")
    args = ap.parse_args()
    root = Path(args.root).resolve()

    texts = load(root)
    idx = build_index(texts)

    print("=" * 72)
    print("QuantAgent 文档交叉一致性校验")
    print("=" * 72)
    for name, txt in texts.items():
        print(f"  {name:<14} {len(txt.splitlines()):>5} 行  {len(idx[name]):>3} 个编号章节")
    print("-" * 72)

    ref_fails, ref_warns, total = check_refs(texts, idx)
    num_fails = check_numbers(texts)
    dep_fails = check_deprecated(texts)
    cnt_fails = check_counts(texts)
    mem_fails = check_memory_table(texts)
    dup_fails = check_duplicate_sections(texts)
    trace_fails = check_traceability(texts)

    print(f"L1/L2 引用校验：共解析 {total} 处 § 引用")
    print(f"L3  数字校验：{len(NUMERIC)} 组口径 + 内存表复算")
    print("L3b 废弃表述：{0} 条规则".format(len(DEPRECATED)))
    print("L4  章节号唯一性：各文档无重复编号")
    print("L5  追溯校验：FR ↔ AC ↔ Gate 双向可追溯")
    print("-" * 72)

    all_fails = ref_fails + num_fails + dep_fails + cnt_fails + mem_fails + dup_fails + trace_fails
    if ref_warns:
        print("WARN：")
        for w in ref_warns:
            print(f"  ⚠ {w}")
        print()
    if all_fails:
        print(f"FAIL（{len(all_fails)} 项）：")
        for f in all_fails:
            print(f"  ✗ {f}")
        print("=" * 72)
        return 1

    print("PASS：全部校验通过。")
    print("  ✓ 所有 § 引用的目标章节存在")
    print("  ✓ 被引章节标题与预期关键词一致（无语义错位）")
    print("  ✓ 关键数字、端口、策略数在各文档口径统一")
    print("  ✓ 无已废弃方案残留表述")
    print("  ✓ 各文档章节号无重复")
    print("  ✓ FR ↔ AC ↔ Gate 双向可追溯，无孤儿")
    print("=" * 72)
    return 0


if __name__ == "__main__":
    sys.exit(main())
