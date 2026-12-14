# 业务层与前后端连接

## 分层

- `backend/src/service.rs`：不依赖 Tauri 的业务服务与 DTO。管理菜品、食材、分类、合并预览和执行、精确清单汇总。
- `backend/src/management.rs`：大组、子分类、食材组，成员批量移动／删除、容器合并及排序，带快照校验的事务影响预览。
- `backend/src/images.rs`：图片格式／解码／大小检查、SHA-256 命名、持久保存与受控读取。
- `backend/src/backup.rs`：新版归档导出、临时区域完整校验和覆盖恢复。
- `backend/src/records.rs`：按日用餐记录、历史名称保留、日期范围查询及四种格式导出。
- `backend/src/builtin.rs`：首个菜单请求触发一次性内置菜单安装，保留既有内容，事务提交完成状态；Windows 预置详情 JPEG 从最终 EXE 的 ZIP 附加数据读取，全部预置缩略图按摘要直接读取编译资源。初始化失败反馈给加载界面的重试入口。
- `src-tauri/`：平台数据目录、窗口、原生文件选择、应用状态和 IPC。业务服务由互斥锁串行访问，阻塞 I/O 在后台任务执行。
- `src/api.ts`、`src/menu-state.ts`：类型化 IPC 与响应式快照。无连接时明确报错，不回退到示例或 localStorage。

Vue 负责显示、筛选和草稿；保存、引用保护、合并、汇总和文件操作以 Rust 结果为准。

## IPC 契约

`menu_request({ request: { action, ... } })` 使用 snake_case 动作名，DTO 字段使用 camelCase。动作包含 `snapshot`、`save_dish`、`delete_dish`、`save_ingredient`、`delete_ingredient`、`save_category`、`delete_category`、`preview_merge`、`merge_ingredients`、`summarize`、`read_image`、`read_thumbnail`。缩略图接口使用同一原图引用并检查引用权限，返回 JPEG data URL；缓存缺失时从原图生成。

设置页新增 `save_group({entity,id,name})`、`save_subcategory({id,name,groupId})`、`preview_management({operation})`、`execute_management({preview})`。`entity` 为 `dish_group`、`category`、`ingredient_group`、`dish` 或 `ingredient`；操作包含 `action`（`move`／`delete`／`merge`／`reorder`）、`ids`、`targetId` 和 `mergeMatching`。预览返回完整操作、校验标记和逐项影响；提交时数据变化或预览被改变均拒绝。设置界面不使用旧的单层分类保存入口。

快照增加 `dishGroups`、`ingredientGroups`；子分类含 `groupId`／`position`，食材含可空 `groupId`，菜品含 `fruit`。大组中的 `fruitDefault` 仅决定新建空白条目的默认录入方式，已有菜品以自身 `fruit` 为准。移动分类只改变归属，不重建配料；原水果条目不改名保存时保留既有用量。

数量使用十进制字符串或 null，内部大整数不会进入 JavaScript Number。图片保存接受 data URL 或已有受管相对引用；数据库只存相对引用，读取只接受被菜品或食材引用的摘要路径，不向前端暴露任意文件访问。

失败返回 `{ code, message }`，如 `validation`、`duplicate_dish`、`name_conflict`、`referenced`、`unit_mismatch`、`quantity_overflow`、`stale_preview`、`invalid_backup`。前端在同名提示得到确认后才重试 `allowDuplicate=true`。

菜品字段和整组关联在同一事务更新，失败回滚。更换食材会清空原数量及用量备注，要求重新填写，不自动换算。合并预览展示原记录、结果记录、受影响菜品和别名；提交在写事务内重算并比较预览，相关数据变化时拒绝执行。

清单对菜品 ID 去重，从数据库读取最新数据；以 i128 按食材 ID 和可选标记累加，保留所有备注及未指定用量的来源。不按人数换算，不扣减库存。

图片在写事务锁内写入受管目录，同步文件成功才保存引用。保存失败保留旧引用／文件；可能产生的无引用文件在后续成功操作时清理。清理同样取得写锁，检查菜品和食材两类引用后才删除。

## 用餐记录接口与导出

- `meal_dates` 返回已记录日期（降序），`meal_records({start,end})` 返回包含起止日期的记录，按日期、当天顺序排列。
- `save_meal_record({date,entries})` 原子替换一天的记录；`entries` 为 `{id,dishId}` 数组，新选择使用空 `id`，由后端查询已有菜名；已保存项携带其记录 ID，必须属于当天且引用未变。后端保留原名称，不接受任意名称；空数组清空当天。返回保存后的记录列表。
- `MealRecord` 为 `{id,date,dishId,name,position}`，删除菜品后 `dishId` 置空，历史名称保留。`snapshot` 及备份包含 `mealRecords`。
- 原生命令 `export_meal_records({start,end,format})` 的格式为 `txt`、`markdown`、`csv`、`xlsx`。后端先查询并生成已保存记录的文件内容，再打开保存对话框；取消返回 null，成功返回路径。前端不能提供任意文件路径。文件先写同目录临时文件，完成后原子替换。
- CSV 为带 BOM 的 UTF-8，正确引用双引号、逗号及换行，对公式前缀加单引号以保持文本。XLSX 使用 [rust_xlsxwriter](https://docs.rs/rust_xlsxwriter/0.101.0/rust_xlsxwriter/) 的字符串单元格，提供列宽、表头、冻结首行和筛选；Markdown 转义菜名中的标记。CSV/XLSX 为日期与菜名两列，不导出图片或食材用量。

## 新版备份格式

扩展名 `.shmenu`，版本 2。ZIP 包含 `manifest.json` 和被引用的 `images/<sha256>.<extension>`；清单结构为：

```json
{ "format": "SweetHomeMenu", "version": 2, "dataVersion": 2, "data": { "dishGroups": [], "ingredientGroups": [], "categories": [], "ingredients": [], "dishes": [], "dishIngredients": [], "mealRecords": [] } }
```

字段对应业务快照。数据库 schema 版本与备份版本独立。按用户 2026-11-13 的确认，不保留旧版兼容性、不导入版本 1。不包含密钥、设备配置或历史恢复备份。

仍支持改版前的格式 2 备份：缺少 `dataVersion` 且不带扩展字段时按旧分类生成大组、默认子分类、食材组和水果录入标记；无数据版本及 `dataVersion: 1` 的备份补齐空用餐记录。当前 `dataVersion: 2` 必须含完整 `mealRecords` 数组；记录日期、名称、ID、顺序及菜品外键通过隔离数据库校验。更高数据版本、缺少必需字段、非法引用或缺少匹配版本标记均拒绝，不能把损坏的新结构当作旧备份补齐。旧应用拒绝此数据版本。恢复清空当前用餐记录后导入备份内容，覆盖前恢复备份保留原记录；同时清空待安装的预置记录，避免恢复后首次启动额外插入菜品。

归档和实际解压总量上限 4 GiB，清单 16 MB，单图 20 MB。恢复前校验版本、字段、整数 ID、业务约束、外键、非空菜品食材、重复文件、图片缺失／额外文件、路径和摘要，并在临时数据库中验证。预览指向已校验的临时副本，源文件变化不会替换已确认内容。

导出先写同目录临时文件，同步成功后替换用户选择的目标。恢复先在 `recovery/` 创建当前完整备份，失败中止；准备图片后，在单一事务中覆盖数据库。失败不删除旧图片，不提交部分数据；成功后清理未引用图片并清空前端选菜。

原生命令 `export_backup`、`inspect_backup`、`restore_backup` 管理文件对话框与预览状态；前端不能传入任意路径。iOS 文件选择与分享需要 Mac/Xcode 和真机单独验证。

清单复制使用原生 `copy_text` 命令与剪贴板插件，不依赖 WebView 的浏览器剪贴板权限。

## 验证边界

Rust 测试使用真实 SQLite 验证持久化、校验与回滚、合并、汇总、图片和完整备份恢复。视图检查显式注入测试快照，检查渲染、空状态、错误状态和表单校验，不代替原生窗口点击、缩放或 iOS 真机验收。

另有 Tauri MockRuntime 的 IPC 测试，经过真实命令处理器及 SQLite 服务，包括新分组、子分类、影响预览及执行；前端测试验证请求格式和结构化错误适配。Windows 原生交互验证范围见[开发记录](development.md)，不等同于 iOS 真机验收。开发版可用 `SWEETHOME_DATA_DIR` 指定隔离测试目录，发布版忽略此变量。

接口依据 Tauri 官方 [Rust 调用文档](https://v2.tauri.app/develop/calling-rust/) 和 [文件对话框文档](https://docs.rs/tauri-plugin-dialog/latest/tauri_plugin_dialog/struct.FileDialogBuilder.html)。
