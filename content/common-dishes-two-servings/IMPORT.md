# 本地导入说明

本目录是用户授权制作的两人份菜品资料包，不会在应用启动时自动写入数据库，也不是应用内 AI 功能。

- `catalog.json`：16 道菜、食材单位、估算用量、分类与难度。
- `images/`：每道菜独立 PNG 插画，使用内置 imagegen 生成。
- `README.md`：可直接阅读的用量清单。
- `SOURCES.md`：网络食材参考与本次调整。
- `IMAGE_PROMPTS.json`：逐张配图的生成提示词。

导入程序在 `backend/examples/import_catalog.rs`，仅通过现有 `MenuService` 保存，不直接写 SQL。构建命令：

```powershell
cargo build -p sweethome-core --example import_catalog --locked
```

运行方式（将 DATA_DIR 与 REPORT_DIR 替换为实际目录）：

```powershell
./target/debug/examples/import_catalog.exe DATA_DIR content/common-dishes-two-servings/catalog.json REPORT_DIR
```

Windows 正式数据目录为 `%LOCALAPPDATA%/com.sweethomemenu.client`。建议先关闭正在编辑的应用窗口，或确保没有未保存草稿；导入后重新打开应用以刷新快照。

程序先核对食材名称／别名与单位，然后导出完整备份。已有同名菜品跳过，已有食材保持原单位和属性；新增食材后逐道保存菜品及图片。再次运行不会重复添加同名菜品。每道菜的保存均由业务层事务完成；整批并非单个事务，中途失败时已完成的菜品会保留，可修正原因后再次执行。导入报告记录新增与跳过项。

完成后重新打开数据库，核对原有菜品、食材和关联未改变，读取图片引用，汇总新增菜品，并将导出备份恢复到临时目录，比较完整数据与图片可读性。前后备份和验证报告保存在 REPORT_DIR，不覆盖历史备份。

导入工具也支持视频资料包：`servings`、菜品 `minutes` 和食材行 `quantity` 可为 `null`，表示来源未给出，不进行自动估算或人数换算。可选 `imageUpdates` 数组用于明确指定已有菜品的图片更新，须唯一匹配菜名，且不能与本批新增菜名冲突；该操作保留菜品其余字段和食材关联。本两人份资料包未启用图片更新。
