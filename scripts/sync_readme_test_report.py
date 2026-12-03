#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""
把「测试报告」条目插入各语种 README 的文档地图。

锚点：`docs/research/实施交付报告_M3-M6_20261201.md` 那一行之后。
条目内容按语种本地化。

用法：python scripts/sync_readme_test_report.py
"""
import io
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

ANCHOR = "| `docs/research/实施交付报告_M3-M6_20261201.md` |"

# 文件名 → 该语种的条目文本（不含换行）
ENTRIES = {
    "README.md": "| `docs/research/测试报告.md` | **Test report — current baseline** (167 tests green / six-strategy end-to-end run / upstream latency measurements / known limits) | Verifying the current test counts and the latest verification results |",
    "README.zh-CN.md": "| `docs/research/测试报告.md` | **测试报告 —— 当前基线**（167 测试全绿 / 六策略端到端实跑 / 上游耗时实测 / 已知限制） | 核对当前测试口径与最新验证结果 |",
    "README.zh-TW.md": "| `docs/research/测试报告.md` | **測試報告 —— 目前基準**（167 項測試全數通過 / 六策略端到端實跑 / 上游耗時實測 / 已知限制） | 核對目前測試口徑與最新驗證結果 |",
    "README.ja.md": "| `docs/research/测试报告.md` | **テストレポート — 現在の基準**（167 テスト green / 6 戦略のエンドツーエンド実走 / アップストリーム所要時間の実測 / 既知の制限） | 現在のテスト数と最新の検証結果を確認 |",
    "README.ko.md": "| `docs/research/测试报告.md` | **테스트 리포트 — 현재 기준** (테스트 167개 통과 / 6개 전략 엔드투엔드 실측 / 업스트림 소요 시간 실측 / 알려진 제한) | 현재 테스트 수치와 최신 검증 결과 확인 |",
    "README.fr.md": "| `docs/research/测试报告.md` | **Rapport de test — référence actuelle** (167 tests au vert / exécution bout-en-bout des six stratégies / mesures de latence amont / limites connues) | Vérifier les décomptes de tests et les derniers résultats de validation |",
    "README.de.md": "| `docs/research/测试报告.md` | **Testbericht — aktuelle Referenz** (167 Tests grün / End-to-End-Lauf der sechs Strategien / Upstream-Latenzmessungen / bekannte Grenzen) | Aktuelle Testzahlen und die neuesten Validierungsergebnisse prüfen |",
    "README.es.md": "| `docs/research/测试报告.md` | **Informe de pruebas — referencia actual** (167 pruebas en verde / ejecución de extremo a extremo de las seis estrategias / mediciones de latencia del upstream / límites conocidos) | Verificar los recuentos de pruebas y los últimos resultados de validación |",
    "README.pt.md": "| `docs/research/测试报告.md` | **Relatório de testes — referência atual** (167 testes a passar / execução ponta-a-ponta das seis estratégias / medições de latência do upstream / limites conhecidos) | Verificar as contagens de testes e os resultados de validação mais recentes |",
    "README.ar.md": "| `docs/research/测试报告.md` | **تقرير الاختبارات — المرجع الحالي** (167 اختبارًا ناجحًا / تشغيل شامل للاستراتيجيات الست / قياسات زمن الاستجابة للمصدر الخارجي / الحدود المعروفة) | التحقق من أعداد الاختبارات ونتائج التحقق الأحدث |",
}


def main():
    ok, miss = 0, []
    for fname, entry in ENTRIES.items():
        p = os.path.join(ROOT, fname)
        if not os.path.exists(p):
            miss.append(fname + " (文件不存在)")
            continue
        s = io.open(p, encoding="utf-8").read()

        # 幂等：若已存在该条目则先移除
        lines = [l for l in s.split("\n") if "docs/research/测试报告.md`" not in l]

        out_lines = []
        inserted = False
        for line in lines:
            out_lines.append(line)
            if line.startswith(ANCHOR):
                out_lines.append(entry)
                inserted = True

        if not inserted:
            miss.append(fname + " (未找到锚点)")
            continue

        out = "\n".join(out_lines)
        io.open(p, "w", encoding="utf-8", newline="\n").write(out)
        ok += 1
        print("  ✓ %s" % fname)

    print("测试报告条目插入：%d/%d" % (ok, len(ENTRIES)))
    if miss:
        for m in miss:
            print("  ! %s" % m)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
