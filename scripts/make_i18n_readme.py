#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""
README 多语言生成器
把语言切换栏插入到各语种 README 的标题与摘要之后。

用法：python scripts/make_i18n_readme.py
"""
import io
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# (文件名, 显示名) —— 顺序即切换栏顺序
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

MARK_START = "<div align=\"center\">"
MARK_END = "</div>"


def build_bar(current: str) -> str:
    """生成语言切换栏，当前语言加粗。"""
    parts = []
    for fname, label in LANGS:
        link = "[%s](%s)" % (label, fname)
        if fname == current:
            link = "**%s**" % link
        parts.append(link)
    return (
        '<div align="center">\n\n'
        + " · ".join(parts)
        + "\n\n</div>"
    )


def inject(path: str, current: str) -> bool:
    """在摘要引用块之后插入语言栏。若该位置已有则替换。"""
    if not os.path.exists(path):
        return False
    with io.open(path, encoding="utf-8") as f:
        src = f.read()

    bar = build_bar(current)
    lines = src.split("\n")

    # 定位摘要引用块末尾：只认 H1 标题之后的第一段 '> ' 引用块
    lines = src.split("\n")
    end = -1
    h1 = -1
    for i, line in enumerate(lines):
        if h1 < 0 and line.startswith("# "):
            h1 = i
            continue
        if h1 >= 0 and line.startswith("> "):
            # 摘要块：从第一行 '> ' 起，到下一个非 '> ' 非空行为止
            end = i
            k = i + 1
            while k < len(lines) and (lines[k].startswith("> ") or lines[k].strip() == ""):
                if lines[k].strip() == "":
                    # 空行后再遇到 '> ' 仍属同一块
                    m = k + 1
                    while m < len(lines) and lines[m].strip() == "":
                        m += 1
                    if m < len(lines) and lines[m].startswith("> "):
                        k = m
                        continue
                    break
                end = k
                k += 1
            break
    if end < 0:
        end = h1 if h1 >= 0 else -1
    if end < 0:
        return False

    # 跳过摘要后的空行，定位是否已有语言栏
    j = end + 1
    while j < len(lines) and lines[j].strip() == "":
        j += 1
    if j < len(lines) and lines[j].startswith(MARK_START):
        # 已有语言栏：整块替换
        k = j
        while k < len(lines) and not lines[k].startswith(MARK_END):
            k += 1
        if k < len(lines):
            k += 1  # 跳过 </div>
        # 跳过语言栏后紧跟的空行
        while k < len(lines) and lines[k].strip() == "":
            k += 1
        new_lines = lines[: j] if j != end + 1 else lines[: end + 1]
        out = "\n".join(new_lines) + "\n\n" + bar + "\n\n" + "\n".join(lines[k:])
    else:
        out = "\n".join(lines[: end + 1]) + "\n\n" + bar + "\n\n" + "\n".join(lines[end + 1 :])

    while "\n\n\n\n" in out:
        out = out.replace("\n\n\n\n", "\n\n\n")
    with io.open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(out)
    return True


def main():
    ok, missing = [], []
    for fname, _ in LANGS:
        p = os.path.join(ROOT, fname)
        if inject(p, fname):
            ok.append(fname)
        else:
            missing.append(fname)
    print("已插入语言栏: %d 个" % len(ok))
    for m in ok:
        print("  +", m)
    if missing:
        print("缺失(需先生成): %d 个" % len(missing))
        for m in missing:
            print("  -", m)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
