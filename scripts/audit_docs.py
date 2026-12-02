#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""
QuantAgent 文档集全量核查脚本
=================================
与 check_docs_consistency.py（校验器）互补——校验器查「引用与数字」，
本脚本查「跨文档语义与执行一致性」，两者一起跑才算完整。

覆盖：
  A. 数量口径自洽（人日 / 任务 / AC / 提示词 / 规则）
  B. 提示词任务号引用无悬空
  C. 验收标准被 Gate 全覆盖（主链 + 增量包分开）
  D. Cursor 规则与文档关键约束一致
  E. 禁用词扫描（收益承诺表述）
  F. 提示词结构完整性（前置检查 / 分任务 / 四段输出 / 验收 / 停止指令）

用法：python scripts/audit_docs.py
退出码：0 全通过；1 有 FAIL
"""

from __future__ import annotations

import glob
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# 数量口径（唯一真源，改文档时同步改这里）
EXPECT = {
    "person_days": 133,
    "main_tasks": 61,
    "main_acs": 51,        # 主链 AC 数量（AC-01 ~ AC-51）
    "optional_acs_max": 60,  # 增量包 AC 最大编号（AC-52 ~ AC-60）
    "prompts": 20,
    "rules": 5,
}

# 禁用词（收益承诺表述，合规红线）
FORBIDDEN = ["保本", "稳赚", "必涨", "必赚", "无风险", "躺赚", "包赚", "稳赢"]
# 出现这些上下文说明是在「声明禁用」而非「实际使用」
ALLOW_CTX = ["禁用", "不得", "禁止", "扫描", "零收益", "规避", "出现即", "构建失败",
              "命中", "红线", "不得出现", "全篇禁用", "构建期", "视为构建失败"]


def read(rel: str) -> str:
    with open(os.path.join(ROOT, rel), encoding="utf-8") as f:
        return f.read()


def main() -> int:
    plan = read("docs/实施计划.md")
    prd = read("docs/PRD.md")
    readme = read("README.md")
    prompts_readme = read("prompts/README.md")
    base_rules = read("prompts/_rules.md")
    contract = read("docs/CONTRACT.md")

    prompt_files = sorted(glob.glob(os.path.join(ROOT, "prompts/P*.md")))
    rule_files = sorted(glob.glob(os.path.join(ROOT, ".cursor/rules/*.mdc")))

    fails: list[str] = []
    warns: list[str] = []

    print("=" * 72)
    print("QuantAgent 文档集全量核查")
    print("=" * 72)

    # ---------- A. 数量口径 ----------
    print("\n[A] 数量口径自洽")
    md = re.findall(r"M(\d) = (\d+)", plan)
    sum_md = sum(int(b) for _, b in md)
    s = plan.find("### 3.1 M0")
    e = plan.find("## 4. 依赖校验")
    tasks = re.findall(r"^\|\s*(T-[0-6]\.\d+)\s*\|", plan[s:e], re.M)
    s2 = plan.find("### 4.1")
    e2 = plan.find("### 4.2")
    dep_rows = [l for l in plan[s2:e2].split("\n") if re.match(r"^\|\s*\d+\s*\|", l)]
    pkg_ids = set(re.findall(r"^\|\s*(T-\d+\.\d+)\s*\|",
                             plan[plan.find("### 4.2"):plan.find("## 5. 里程碑验收 Gate")], re.M))

    actual = {
        "person_days": sum_md,
        "main_tasks": len(tasks),
        "main_acs": 0,  # 下面算
        "optional_acs_count": 0,
        "prompts": len(prompt_files),
        "rules": len(rule_files),
    }
    gate_sec = plan[plan.find("## 5. 里程碑验收 Gate"):plan.find("## 6. 阶段风险")]
    gate_acs = set(re.findall(r"AC-(\d{2})", gate_sec))
    main_ac = {f"{i:02d}" for i in range(1, EXPECT["main_acs"] + 1)}
    opt_ac = {f"{i:02d}" for i in range(EXPECT["main_acs"] + 1, EXPECT["optional_acs_max"] + 1)}
    actual["main_acs"] = len(main_ac & gate_acs)
    actual["optional_acs_count"] = len(opt_ac & gate_acs)

    for k, v in actual.items():
        exp = EXPECT.get(k)
        if exp is None:
            exp = len(opt_ac)   # 增量包 AC 数量 = 最大编号 - 主链数量
        ok = v == exp
        print(f"  {'OK  ' if ok else 'FAIL'} {k:<16} 实际 {v:<4} 期望 {exp}")
        if not ok:
            fails.append(f"{k}: 实际 {v}，期望 {exp}")

    if len(dep_rows) != len(tasks):
        fails.append(f"依赖校验表行数 {len(dep_rows)} ≠ 任务表行数 {len(tasks)}")
    else:
        print(f"  OK   依赖校验表行数与任务表一致（{len(dep_rows)}）")

    # README 与 prompts/README 的声明
    rm = re.search(r"完成（(\d+) 人日 / (\d+) 里程碑 / (\d+) 任务", readme)
    if rm and (int(rm.group(1)) != actual["person_days"] or int(rm.group(3)) != actual["main_tasks"]):
        fails.append(f"README 声明的人日/任务与实际不符：{rm.groups()}")
    else:
        print("  OK   README 声明与实际一致")
    pm = re.search(r"完整 (\d+) 条提示词是 (\d+) 人日", prompts_readme)
    if pm and (int(pm.group(1)) != actual["prompts"] or int(pm.group(2)) != actual["person_days"]):
        fails.append(f"prompts/README 声明与实际不符：{pm.groups()}")
    else:
        print("  OK   prompts/README 声明与实际一致")

    # ---------- B. 提示词任务号引用 ----------
    print("\n[B] 提示词任务号引用无悬空")
    task_re = re.compile(r"(?<![A-Z])T-(\d+\.\d+)(?!\d)")
    defined = set(tasks)
    dangling = []
    for f in prompt_files:
        text = open(f, encoding="utf-8").read()
        refs = {"T-" + m.group(1) for m in task_re.finditer(text)}
        unknown = refs - defined - pkg_ids
        if unknown:
            dangling.append((os.path.basename(f), sorted(unknown)))
    if dangling:
        for n, u in dangling:
            fails.append(f"{n} 引用了不存在的任务 {u}")
        print("  FAIL", dangling)
    else:
        print(f"  OK   {len(prompt_files)} 条提示词的任务号引用全部有效")

    # ---------- C. AC 覆盖 ----------
    print("\n[C] 验收标准被 Gate 全覆盖")
    uncovered_main = sorted(main_ac - gate_acs)
    uncovered_opt = sorted(opt_ac - gate_acs)
    if uncovered_main:
        fails.append(f"主链 AC 未被 Gate 认领：{uncovered_main}")
    if uncovered_opt:
        fails.append(f"增量包 AC 未被 Gate 认领：{uncovered_opt}")
    if not uncovered_main and not uncovered_opt:
        print(f"  OK   主链 {len(main_ac)} 条 + 增量包 {len(opt_ac)} 条 AC 全被认领")

    # ---------- D. 规则与文档一致 ----------
    print("\n[D] Cursor 规则与文档关键约束一致")
    rules = {os.path.basename(f): open(f, encoding="utf-8").read() for f in rule_files}
    vis = rules.get("25-financial-visual.mdc", "")
    nat = rules.get("15-native-layer.mdc", "")
    core = rules.get("00-core-rules.mdc", "")
    front = rules.get("20-frontend.mdc", "")
    p0b = open(os.path.join(ROOT, "prompts/P0b-native.md"), encoding="utf-8").read()

    checks = [
        ("涨跌色值 F5465C 一致", "F5465C" in vis and "F5465C" in prd),
        ("等宽数字 tabular-nums 一致", "tabular-nums" in vis and "tabular-nums" in prd),
        ("M 系列被 native 规则引用", "M-1" in nat and "M-10" in nat),
        ("涨跌色写入 frontend 规则", "涨跌" in front),
        ("CMake MinGW 参数在 P0B 提示词", "MinGW Makefiles" in p0b),
        ("CMake MinGW 参数在 native 规则", "MinGW Makefiles" in nat),
        ("X 编号 base 与 core 一致",
         set(re.findall(r"\|\s*(X-\d+)\s*\|", base_rules)) == set(re.findall(r"\|\s*(X-\d+)\s*\|", core))),
        ("提示词全部引用 _rules.md",
         all("_rules.md" in open(f, encoding="utf-8").read() for f in prompt_files)),
        ("每条提示词含停止指令",
         all(("停止并报告" in open(f, encoding="utf-8").read()
              or "立即停止" in open(f, encoding="utf-8").read()) for f in prompt_files)),
        ("风控闸门术语统一（无「硬闸门」）",
         "硬闸门" not in prd and "硬闸门" not in readme),
    ]
    for name, ok in checks:
        print(f"  {'OK  ' if ok else 'FAIL'} {name}")
        if not ok:
            fails.append(f"规则与文档不一致：{name}")

    # ---------- E. 禁用词扫描 ----------
    print("\n[E] 禁用词扫描（收益承诺表述）")
    scan_files = (glob.glob(os.path.join(ROOT, "docs/*.md"))
                  + glob.glob(os.path.join(ROOT, "docs/**/*.md"), recursive=True)
                  + glob.glob(os.path.join(ROOT, "prompts/*.md"))
                  + glob.glob(os.path.join(ROOT, ".cursor/rules/*.mdc"))
                  + [os.path.join(ROOT, "README.md")])
    for w in FORBIDDEN:
        hits = []
        for f in set(scan_files):
            text = open(f, encoding="utf-8").read()
            lines = text.split("\n")
            for i, line in enumerate(lines, 1):
                if w not in line:
                    continue
                # 上下文窗口：前后各 2 行，命中声明语境即放行
                ctx = "\n".join(lines[max(0, i - 3):i + 2])
                if any(k in ctx for k in ALLOW_CTX):
                    continue
                hits.append((os.path.basename(f), i))
        if hits:
            fails.append(f"禁用词「{w}」出现在 {hits[:3]}")
            print(f"  FAIL {w}: {hits[:3]}")
        else:
            print(f"  OK   {w}")

    # ---------- F. 提示词结构完整性 ----------
    print("\n[F] 提示词结构完整性")
    need = {
        "前置检查": r"执行前强制前置检查",
        "分任务": r"分任务|### T-",
        "交付要求": r"交付要求",
        "验收标准": r"验收标准|AC-",
        "Gate": r"Gate",
    }
    struct_bad = []
    for f in prompt_files:
        text = open(f, encoding="utf-8").read()
        missing = [k for k, v in need.items() if not re.search(v, text)]
        if missing:
            struct_bad.append((os.path.basename(f), missing))
    if struct_bad:
        for n, m in struct_bad:
            fails.append(f"{n} 缺少章节：{m}")
        print("  FAIL", struct_bad)
    else:
        print(f"  OK   {len(prompt_files)} 条提示词结构完整（前置/分任务/交付/验收/Gate）")

    # ---------- 汇总 ----------
    print("\n" + "=" * 72)
    if warns:
        print("WARN：")
        for w in warns:
            print(f"  ⚠ {w}")
    if fails:
        print(f"FAIL（{len(fails)} 项）：")
        for f in fails:
            print(f"  ✗ {f}")
        print("=" * 72)
        return 1
    print("PASS：全量核查通过。")
    print(f"  ✓ 数量口径自洽（{actual['person_days']} 人日 / {actual['main_tasks']} 任务 / "
          f"{actual['main_acs'] + actual['optional_acs_count']} AC）")
    print(f"  ✓ {len(prompt_files)} 条提示词结构完整、引用无悬空")
    print("  ✓ Cursor 规则与文档关键约束一致")
    print("  ✓ 零禁用词（收益承诺表述）")
    print("=" * 72)
    return 0


if __name__ == "__main__":
    sys.exit(main())
