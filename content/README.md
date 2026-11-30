# 菜品资料

统一保存 663 道菜和 343 种食材，其中 ID 632、634–664 为 32 种水果（原“梨”的 ID 633 已停用），配图沿用暖米色纸纹水粉风格。其余为审核菜单中的 631 道菜，不按来源分组。新增 599 道菜的食材、调味料、耗时和难度按两人份家常版本估算，并非用户逐项审核的标准配方。原有 32 道菜保留食材和图片，ID 29 按审核结果改名为“干煸豆角”。

631 张高清水粉插画已全部齐全并检查，新增 599 张延续原有风格、保留原尺寸；逐菜状态见 [menu-production.json](menu-production.json)，绘图提示词见 [image-prompts.json](image-prompts.json)。`image_ready` 仅表示源图已保存，不能代替正式数据库导入报告。配图使用内置绘图工具；本机 API 鉴权未通过，未启动 API 付费绘图。

- [catalog.json](catalog.json)：食材库与菜品记录。单位只保存在食材库；菜品关联保存食材名称、数量、用量备注与可选标记。
- [images/](images/)：菜品 ID 对应的 PNG 图片，如菜品 `id: 1`（蛋炒饭）使用 `images/1.png`，`id: 32`（番茄肉片热汤）使用 `images/32.png`。

菜品 ID 是资料库内固定标识，新增菜品使用未占用的新 ID，不因排序或改名而重新编号。图片路径由 ID 推导，JSON 不再重复存储图片文件名。数量、耗时或分类未确定时保留 `null`；估算用量及食材规格保留在备注中。

新增 ID 33–631 按审核汇总顺序固定。干货按干重、带骨／带壳食材按对应生重、成品按净重；原有食材单位保持不变。普通“萝卜”和未限定鱼种的名称不擅自改成具体品种。整鸡、整鸭、肘子按小整件估算，可能有剩余；炸油与盐焗介质为操作用量，不代表实际吃入量。预计耗时包含从所记录干货状态开始的泡发等待。泛称菜的配料是本批选用的家常组合，见用量备注。

图片保留原尺寸，不缩图。完整备份上限已调整为 4 GiB，单图仍为 20 MB、数据清单仍为 16 MB；应用按可见区域读取图片。

## 导入

水果卡片按原图摘要读取随应用打包的 640 × 426 渐进式 JPEG，详情和编辑使用高清 PNG。其他菜品目录也使用缩略图。`images-s/<ID>~1.jpg` 使用质量参数 82、优化编码和 4:2:0 色度采样，可用 `python scripts/install-thumbnails.py DATA_DIR` 安装到应用缓存（需要 Pillow）；脚本按原图 SHA-256 匹配实际引用，保留数据库和原图。未预装缓存的图片由应用首次读取时自动生成。缓存不进入备份，恢复后可以重建。

```powershell
cargo build -p sweethome-core --example import_catalog --locked
./target/debug/examples/import_catalog.exe DATA_DIR content/catalog.json REPORT_DIR
```

将 `DATA_DIR`、`REPORT_DIR` 替换为目标数据目录和报告目录。导入通过 Rust `MenuService` 追加数据，同名菜品跳过，已有食材按名称或别名匹配并检查单位。已有菜品不覆盖；蛋炒饭与其他菜品使用相同的完整记录结构。

导入前检查菜品 ID 为唯一正整数、图片文件存在和食材引用完整，并导出格式 2 完整备份。每道菜单独事务保存；批次中断时已完成的菜品保留，修正问题后可重试。结束后验证原记录保留、重开持久化、图片读取、食材汇总和备份恢复。报告包含资料库 ID 与目标数据库 ID 的对应关系。

资料库 ID 不用于覆盖其他设备上同 ID 的记录。应用内的数据库 ID 由本地业务层分配，持久图片仍按内容摘要保存，以保持图片共享、清理和备份校验规则。

图片制作期间可明确启用分批导入：

```powershell
./target/debug/examples/import_catalog.exe DATA_DIR content/catalog.json REPORT_DIR --allow-missing-images --fill-missing-images --rename-dish 干煸长豆 干煸豆角
```

缺图菜品先以无图记录保存，报告列出 `pendingImages`；之后重复运行只补同名唯一且当前没有图片的菜品，不替换已有图片或修改既有用量。指定改名仅在原名唯一且新名不存在时执行，保留本地 ID、食材及图片；歧义时拒绝。默认不带选项仍要求全部图片存在。

用 `python scripts/check-catalog.py --refresh-status` 核对审核菜名、固定 ID、食材引用、数量和已有 PNG；交付完整图集前再加 `--require-images`。导入后的持久化、食材汇总、图片解码和备份恢复由 Rust 导入工具验证。
