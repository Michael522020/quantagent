# Pull Request

## 变更内容 / What changed

<!-- 用一两句话说明改了什么。 -->

## 关联 Issue / Related issue

<!-- Closes #123 -->

## 变更类型 / Type

- [ ] 缺陷修复 / Bug fix
- [ ] 新功能 / Feature
- [ ] 文档 / Documentation
- [ ] 重构 / Refactor
- [ ] 构建与打包 / Build & packaging
- [ ] 多语言 README / i18n README

## 验证方式 / How was this verified?

<!-- 贴上实际运行的命令与真实输出，不要只写"已测试"。 -->

```
# 贴命令与真实输出
```

## 检查清单 / Checklist

- [ ] `cargo test` 全部通过（当前基线：167 个测试全绿）
- [ ] 新增/修改代码已补对应测试
- [ ] 涉及风控逻辑时，确认仍是 **fail-closed**（检测失败即拒绝 + 留痕 + 告警，不可放行或静默降级）
- [ ] 未引入新的 `unwrap()` / `panic!` 到生产路径
- [ ] 改动文档后已运行 `python scripts/check_docs_consistency.py`
- [ ] 改动多语言 README 后已运行 `python scripts/check_i18n_readme.py`
- [ ] 未提交任何敏感信息（API Key、账号、本机绝对路径）
