#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""
README 徽章同步脚本

把统一的徽章块插入到各语种 README 的标题之后、摘要引用块之前。
徽章内容与语言无关（全是图标 + 链接），故所有语种共用同一份。

用法：python scripts/sync_readme_badges.py
"""
import io
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

BADGES = """[![CI](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml/badge.svg)](https://github.com/Michael522020/quantagent/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Michael522020/quantagent.svg)](https://github.com/Michael522020/quantagent/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/tauri-2-blue.svg)](https://tauri.app/)
[![Windows](https://img.shields.io/badge/platform-Windows%2010%2F11-lightgrey.svg)](https://github.com/Michael522020/quantagent/releases/latest)"""

FILES = [
    "README.md",
    "README.zh-CN.md",
    "README.zh-TW.md",
    "README.ja.md",
    "README.ko.md",
    "README.fr.md",
    "README.de.md",
    "README.es.md",
    "README.pt.md",
    "README.ar.md",
]


def strip_existing_badges(text: str) -> str:
    """移除已有的徽章行（按 URL 特征识别）。"""
    keep = []
    for line in text.split("\n"):
        if re.match(r"^\[!\[(CI|Release|License|Rust|Tauri|Windows)\]", line.strip()):
            continue
        keep.append(line)
    return "\n".join(keep)


def apply(path: str) -> bool:
    p = os.path.join(ROOT, path)
    if not os.path.exists(p):
        return False
    with io.open(p, encoding="utf-8") as f:
        text = f.read()

    text = strip_existing_badges(text)
    lines = text.split("\n")

    # 定位 H1 标题之后的摘要引用块
    h1 = -1
    for i, line in enumerate(lines):
        if line.startswith("# "):
            h1 = i
            break
    if h1 < 0:
        return False

    quote_start = -1
    for i in range(h1 + 1, len(lines)):
        if lines[i].startswith("> "):
            quote_start = i
            break
    if quote_start < 0:
        return False

    out = "\n".join(lines[: quote_start]) + "\n" + BADGES + "\n\n" + "\n".join(lines[quote_start:])
    while "\n\n\n\n" in out:
        out = out.replace("\n\n\n\n", "\n\n\n")
    with io.open(p, "w", encoding="utf-8", newline="\n") as f:
        f.write(out)
    return True


def main():
    ok = 0
    for f in FILES:
        if apply(f):
            ok += 1
            print("  ✓ %s" % f)
        else:
            print("  ✗ %s（跳过）" % f)
    print("徽章同步完成：%d/%d" % (ok, len(FILES)))
    return 0 if ok == len(FILES) else 1


if __name__ == "__main__":
    sys.exit(main())
