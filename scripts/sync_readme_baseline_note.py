#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""
在 README 文档地图表格末尾追加「当前基线」说明行 + i18n 维护脚本条目。

各语种本地化。用法：python scripts/sync_readme_baseline_note.py
"""
import io
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# 锚点：文档地图表格最后一行（audit_docs.py 那行）
ANCHOR_PREFIX = "| `scripts/audit_docs.py` |"

# 文件名 → (基线说明行, i18n 脚本条目)
CONTENT = {
    "README.md": (
        "> **Current baseline: 167 tests green.** The two delivery reports above are historical snapshots of earlier milestones (91 tests at M0~M2+M4, 167 at M3~M6) — `docs/research/测试报告.md` is the authoritative current test report.",
        "| `scripts/check_i18n_readme.py` | **i18n README consistency checker** (links / structure / numbers / symbols across all ten language versions) | Run once after editing any `README.*.md` |",
    ),
    "README.zh-CN.md": (
        "> **当前基线：167 个测试全绿。** 上方两份实施交付报告是早期里程碑的历史快照（M0~M2+M4 为 91 个测试，M3~M6 为 167 个）—— 当前权威测试报告以 `docs/research/测试报告.md` 为准。",
        "| `scripts/check_i18n_readme.py` | **多语言 README 一致性校验器**（十个语种的链接 / 结构 / 数字 / 符号比对） | 改动任一 `README.*.md` 后跑一次 |",
    ),
    "README.zh-TW.md": (
        "> **目前基準：167 項測試全數通過。** 上方兩份交付報告是早期里程碑的歷史快照（M0~M2+M4 為 91 項，M3~M6 為 167 項）—— 目前權威測試報告以 `docs/research/测试报告.md` 為準。",
        "| `scripts/check_i18n_readme.py` | **多語言 README 一致性校驗器**（十個語種的連結 / 結構 / 數字 / 符號比對） | 改動任一 `README.*.md` 後跑一次 |",
    ),
    "README.ja.md": (
        "> **現在の基準：167 テスト green。** 上記 2 つの納品レポートは初期マイルストーンの履歴スナップショットです（M0~M2+M4 は 91 テスト、M3~M6 は 167 テスト）—— 現在の権威あるテスト報告は `docs/research/测试报告.md` を参照。",
        "| `scripts/check_i18n_readme.py` | **i18n README 一貫性チェッカー**（10 言語分のリンク / 構造 / 数値 / 記号を照合） | `README.*.md` を編集したら 1 回実行 |",
    ),
    "README.ko.md": (
        "> **현재 기준: 테스트 167개 통과.** 위의 두 납품 보고서는 초기 마일스톤의 역사적 스냅샷입니다(M0~M2+M4는 91개, M3~M6는 167개) — 현재 권위 있는 테스트 리포트는 `docs/research/测试报告.md` 를 참조하세요.",
        "| `scripts/check_i18n_readme.py` | **i18n README 일관성 검사기** (10개 언어의 링크 / 구조 / 숫자 / 기호 대조) | `README.*.md` 수정 후 1회 실행 |",
    ),
    "README.fr.md": (
        "> **Référence actuelle : 167 tests au vert.** Les deux rapports de livraison ci-dessus sont des instantanés historiques de jalons antérieurs (91 tests pour M0~M2+M4, 167 pour M3~M6) — `docs/research/测试报告.md` fait foi.",
        "| `scripts/check_i18n_readme.py` | **Vérificateur de cohérence i18n des README** (liens / structure / nombres / symboles sur les dix versions linguistiques) | À exécuter après toute modification d'un `README.*.md` |",
    ),
    "README.de.md": (
        "> **Aktuelle Referenz: 167 Tests grün.** Die beiden Lieferberichte oben sind historische Momentaufnahmen früherer Meilensteine (91 Tests für M0~M2+M4, 167 für M3~M6) — `docs/research/测试报告.md` ist der maßgebliche Testbericht.",
        "| `scripts/check_i18n_readme.py` | **i18n-README-Konsistenzprüfer** (Links / Struktur / Zahlen / Symbole über alle zehn Sprachversionen) | Nach jeder Änderung an einer `README.*.md` ausführen |",
    ),
    "README.es.md": (
        "> **Referencia actual: 167 pruebas en verde.** Los dos informes de entrega anteriores son instantáneas históricas de hitos anteriores (91 pruebas para M0~M2+M4, 167 para M3~M6) — `docs/research/测试报告.md` es el informe de pruebas vigente.",
        "| `scripts/check_i18n_readme.py` | **Verificador de coherencia i18n de los README** (enlaces / estructura / números / símbolos en las diez versiones lingüísticas) | Ejecutar tras modificar cualquier `README.*.md` |",
    ),
    "README.pt.md": (
        "> **Referência atual: 167 testes a passar.** Os dois relatórios de entrega acima são instantâneos históricos de marcos anteriores (91 testes para M0~M2+M4, 167 para M3~M6) — `docs/research/测试报告.md` é o relatório de testes vigente.",
        "| `scripts/check_i18n_readme.py` | **Verificador de coerência i18n dos README** (links / estrutura / números / símbolos nas dez versões linguísticas) | Executar após alterar qualquer `README.*.md` |",
    ),
    "README.ar.md": (
        "> **المرجع الحالي: 167 اختبارًا ناجحًا.** تقريرا التسليم أعلاه هما لقطتان تاريخيتان لمراحل مبكرة (91 اختبارًا لـ M0~M2+M4، و167 لـ M3~M6) — `docs/research/测试报告.md` هو تقرير الاختبارات المعتمد حاليًا.",
        "| `scripts/check_i18n_readme.py` | **مدقّق اتساق ملفات README متعددة اللغات** (الروابط / البنية / الأرقام / الرموز عبر النسخ العشر اللغوية) | يُنفَّذ بعد تعديل أي ملف `README.*.md` |",
    ),
}


def main():
    ok, miss = 0, []
    for fname, (note, script_row) in CONTENT.items():
        p = os.path.join(ROOT, fname)
        if not os.path.exists(p):
            miss.append(fname + " (文件不存在)")
            continue
        s = io.open(p, encoding="utf-8").read()
        lines = s.split("\n")

        # 幂等：移除旧版本
        lines = [l for l in lines if not l.startswith("> **Current baseline: 167 tests green")
                 and not l.startswith("> **当前基线：167 个测试全绿")
                 and not l.startswith("> **目前基準：167 項測試全數通過")
                 and not l.startswith("> **現在の基準：167 テスト green")
                 and not l.startswith("> **현재 기준: 테스트 167개 통과")
                 and not l.startswith("> **Référence actuelle : 167 tests au vert")
                 and not l.startswith("> **Aktuelle Referenz: 167 Tests grün")
                 and not l.startswith("> **Referencia actual: 167 pruebas en verde")
                 and not l.startswith("> **Referência atual: 167 testes a passar")
                 and not l.startswith("> **المرجع الحالي: 167 اختبارًا ناجحًا")
                 and "scripts/check_i18n_readme.py` |" not in l]

        out_lines, inserted = [], False
        for line in lines:
            if line.startswith(ANCHOR_PREFIX):
                out_lines.append(line)
                out_lines.append(script_row)
                out_lines.append("")
                out_lines.append(note)
                inserted = True
            else:
                out_lines.append(line)

        if not inserted:
            miss.append(fname + " (未找到锚点)")
            continue

        out = "\n".join(out_lines)
        io.open(p, "w", encoding="utf-8", newline="\n").write(out)
        ok += 1
        print("  ✓ %s" % fname)

    print("基线说明 + 脚本条目插入：%d/%d" % (ok, len(CONTENT)))
    if miss:
        for m in miss:
            print("  ! %s" % m)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
