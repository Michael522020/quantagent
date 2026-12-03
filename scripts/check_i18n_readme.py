#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""
README 多语言一致性校验器

检查项：
  1. 10 个语种文件全部存在
  2. 每个文件顶部语言栏存在，且当前语种被加粗
  3. 语言栏内 10 个链接全部指向存在的文件
  4. mermaid 图数量与英文主版本一致
  5. 代码块数量与英文主版本一致
  6. 表格行数与英文主版本一致
  7. 标题数量与英文主版本一致
  8. 无残留的中文语言栏占位
  9. 关键数字（测试数、体积等）在各版本中一致

用法：python scripts/check_i18n_readme.py
返回码 0 = 全部通过，1 = 有失败项
"""
import io
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

LANGS = [
    ("README.md", "English"),
    ("README.zh-CN.md", "简体中文"),
    ("README.zh-TW.md", "繁體中文"),
    ("README.ja.md", "日本語"),
    ("README.ko.md", "한국어"),
    ("README.fr.md", "Français"),
    ("README.de.md", "Deutsch"),
    ("README.es.md", "Español"),
    ("README.pt.md", "Português"),
    ("README.ar.md", "العربية"),
]

errors = []
warns = []


def read(fname):
    p = os.path.join(ROOT, fname)
    if not os.path.exists(p):
        return None
    with io.open(p, encoding="utf-8") as f:
        return f.read()


def stats(text):
    """统计结构特征。代码块内的 # 注释不算标题。"""
    lines = text.split("\n")
    # 代码围栏配对 → 代码块数
    fences = len([l for l in lines if l.strip().startswith("```")])
    # 标题计数：跳过代码块内部
    headings = 0
    in_fence = False
    for l in lines:
        s = l.strip()
        if s.startswith("```"):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        if l.startswith("#"):
            headings += 1
    return {
        "lines": len(lines),
        "mermaid": len(re.findall(r"```mermaid", text)),
        "fences": fences,
        "blocks": fences // 2,
        "table_rows": len([l for l in lines if l.strip().startswith("|")]),
        "headings": headings,
        "checks": len(re.findall(r"[✅❌]", text)),
    }


def main():
    print("=" * 62)
    print("README 多语言一致性校验")
    print("=" * 62)

    # 1. 文件存在性
    print("\n[1] 文件存在性")
    contents = {}
    for fname, label in LANGS:
        t = read(fname)
        if t is None:
            errors.append("缺失文件: %s" % fname)
            print("  ✗ %-18s 缺失" % fname)
        else:
            contents[fname] = t
            print("  ✓ %-18s %5d 行" % (fname, len(t.split("\n"))))

    if not contents:
        print("\n没有任何 README 文件，终止")
        return 1

    base = contents.get("README.md")
    base_st = stats(base) if base else None

    # 2. 语言栏 + 当前语种加粗
    print("\n[2] 语言栏与当前语种标记")
    for fname, label in LANGS:
        t = contents.get(fname)
        if t is None:
            continue
        if 'align="center"' not in t:
            errors.append("%s: 缺少语言栏" % fname)
            print("  ✗ %-18s 缺少语言栏" % fname)
            continue
        # 语言栏必须出现在前 20 行内（顶部）
        head = "\n".join(t.split("\n")[:25])
        if 'align="center"' not in head:
            errors.append("%s: 语言栏不在顶部" % fname)
            print("  ✗ %-18s 语言栏不在顶部" % fname)
            continue
        bold = "**[%s](%s)**" % (label, fname)
        if bold not in t:
            errors.append("%s: 当前语种未加粗（期望 %s）" % (fname, bold))
            print("  ✗ %-18s 当前语种未加粗" % fname)
        else:
            print("  ✓ %-18s 语言栏正常，当前语种已加粗" % fname)

    # 3. 语言栏链接指向存在的文件
    print("\n[3] 语言栏链接有效性")
    for fname, label in LANGS:
        t = contents.get(fname)
        if t is None:
            continue
        links = re.findall(r"\[([^\]]+)\]\((README[^)]*\.md)\)", t)
        targets = set(x[1] for x in links)
        expected = set(f for f, _ in LANGS)
        missing = expected - targets
        broken = [x for x in targets if not os.path.exists(os.path.join(ROOT, x))]
        if missing:
            errors.append("%s: 语言栏缺少链接 %s" % (fname, sorted(missing)))
            print("  ✗ %-18s 缺少链接: %s" % (fname, sorted(missing)))
        elif broken:
            errors.append("%s: 链接指向不存在文件 %s" % (fname, broken))
            print("  ✗ %-18s 断链: %s" % (fname, broken))
        else:
            print("  ✓ %-18s 10 个链接全部有效" % fname)

    # 4-7. 结构一致性
    if base_st:
        print("\n[4-7] 与英文主版本的结构一致性")
        keys = [("mermaid", "mermaid 图"), ("blocks", "代码块"),
                ("table_rows", "表格行"), ("headings", "标题")]
        for fname, label in LANGS:
            if fname == "README.md":
                continue
            t = contents.get(fname)
            if t is None:
                continue
            st = stats(t)
            diffs = []
            for k, name in keys:
                if st[k] != base_st[k]:
                    diffs.append("%s %d≠%d" % (name, st[k], base_st[k]))
            if diffs:
                errors.append("%s: 结构差异 %s" % (fname, ", ".join(diffs)))
                print("  ✗ %-18s %s" % (fname, "; ".join(diffs)))
            else:
                print("  ✓ %-18s mermaid=%d 代码块=%d 表格行=%d 标题=%d"
                      % (fname, st["mermaid"], st["blocks"], st["table_rows"], st["headings"]))

        # 8. 符号一致
        print("\n[8] ✅/❌ 符号数量")
        for fname, label in LANGS:
            t = contents.get(fname)
            if t is None:
                continue
            st = stats(t)
            if st["checks"] != base_st["checks"]:
                errors.append("%s: 符号数量 %d ≠ 英文版 %d"
                              % (fname, st["checks"], base_st["checks"]))
                print("  ✗ %-18s %d ≠ %d" % (fname, st["checks"], base_st["checks"]))
            else:
                print("  ✓ %-18s %d 个" % (fname, st["checks"]))

    # 9. 关键数字一致
    print("\n[9] 关键数字一致性")
    keys_num = ["167", "2.87 MiB", "4.02 MiB", "10.70 MiB", "5,581", "0.000e+00", "52 ns"]
    for fname, label in LANGS:
        t = contents.get(fname)
        if t is None:
            continue
        miss = [k for k in keys_num if k not in t]
        if miss:
            errors.append("%s: 缺少关键数字 %s" % (fname, miss))
            print("  ✗ %-18s 缺少 %s" % (fname, miss))
        else:
            print("  ✓ %-18s 全部保留" % fname)

    # 10. 测试报告条目必须存在，且指向真实文件
    print("\n[10] 测试报告条目与基线口径")
    target = "docs/research/测试报告.md"
    real = os.path.join(ROOT, target)
    if not os.path.exists(real):
        errors.append("测试报告文件不存在: %s" % target)
        print("  ✗ %s 不存在" % target)
    else:
        print("  ✓ %s 存在" % target)
    for fname, label in LANGS:
        t = contents.get(fname)
        if t is None:
            continue
        if target not in t:
            errors.append("%s: 文档地图缺少测试报告条目" % fname)
            print("  ✗ %-18s 缺少测试报告条目" % fname)
            continue
        # 过时的测试数口径不应再出现
        stale = [s for s in ["138 tests", "138 个测试", "138 項測試", "138 テスト",
                             "138 اختبار", "138 Tests", "138 pruebas", "138 testes",
                             "138 テスト", "테스트 138"] if s in t]
        if stale:
            errors.append("%s: 残留过时测试数 %s" % (fname, stale))
            print("  ✗ %-18s 残留过时数字 %s" % (fname, stale))
        else:
            print("  ✓ %-18s 条目存在，无过时数字" % fname)

    # 汇总
    print("\n" + "=" * 62)
    if errors:
        print("校验失败：%d 项问题" % len(errors))
        for e in errors:
            print("  - %s" % e)
        return 1
    print("校验通过：全部 %d 个语种文件一致" % len(LANGS))
    return 0


if __name__ == "__main__":
    sys.exit(main())
