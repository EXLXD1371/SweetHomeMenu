# 菜品资料

统一保存 32 道菜和 69 种食材，不按来源分组。

- [catalog.json](catalog.json)：食材库与菜品记录。单位只保存在食材库；菜品关联保存食材名称、数量、用量备注与可选标记。
- [images/](images/)：菜品 ID 对应的 PNG 图片，如菜品 `id: 1`（蛋炒饭）使用 `images/1.png`，`id: 32`（番茄肉片热汤）使用 `images/32.png`。

菜品 ID 是资料库内固定标识，新增菜品使用未占用的新 ID，不因排序或改名而重新编号。图片路径由 ID 推导，JSON 不再重复存储图片文件名。数量、耗时或分类未确定时保留 `null`；估算用量及食材规格保留在备注中。

## 导入

```powershell
cargo build -p sweethome-core --example import_catalog --locked
./target/debug/examples/import_catalog.exe DATA_DIR content/catalog.json REPORT_DIR
```

将 `DATA_DIR`、`REPORT_DIR` 替换为目标数据目录和报告目录。导入通过 Rust `MenuService` 追加数据，同名菜品跳过，已有食材按名称或别名匹配并检查单位。已有菜品不覆盖；蛋炒饭与其他菜品使用相同的完整记录结构。

导入前检查菜品 ID 为唯一正整数、图片文件存在和食材引用完整，并导出格式 2 完整备份。每道菜单独事务保存；批次中断时已完成的菜品保留，修正问题后可重试。结束后验证原记录保留、重开持久化、图片读取、食材汇总和备份恢复。报告包含资料库 ID 与目标数据库 ID 的对应关系。

资料库 ID 不用于覆盖其他设备上同 ID 的记录。应用内的数据库 ID 由本地业务层分配，持久图片仍按内容摘要保存，以保持图片共享、清理和备份校验规则。
