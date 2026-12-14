# SweetHomeMenu

家的菜单使用 Vue 3、TypeScript、Rust 和 SQLite。Windows 采用 Tauri 2，iOS 采用 Swift 和 WKWebView。两端均可离线使用。

## Windows EXE 直接运行

当前发布版本为 **0.1.4（完整内置菜单重打包版）**：单个 EXE 内置全部 663 道菜品、食材与分类、高清配图及压缩小图，首次启动自动载入；另支持按日期记录用餐及 TXT／Markdown／CSV／XLSX 导出。版本说明见 [0.1.4 发布说明](docs/releases/0.1.4.md)。

打包产物位于 `release/SweetHomeMenu.exe`，面向 Windows 11 x64。双击即可运行，前端资源和 SQLite 已内置，不需要 Node.js、Rust、源码或数据库服务器。运行依赖系统的 Microsoft Edge WebView2 Runtime；若系统缺失，请安装 [微软官方 WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。本次 EXE 未进行代码签名，不是安装程序。

数据保存在 `%LOCALAPPDATA%/com.sweethomemenu.client/`，不会随 EXE 移动。换电脑时请先在应用中导出 `.shmenu` 完整备份，再在另一台电脑恢复。替换 EXE 升级前先退出应用，保留数据目录。

重新生成正式版先运行 `npm.cmd run desktop:build -- -- --locked`，再用 Python 3 运行 `python scripts/package-release.py`。第二步把单张不超过 500,000 字节的详情 JPEG 作为 ZIP 附加数据写入 EXE，并生成可分发 ZIP 与 SHA-256 校验文件，不能省略。`target/release/sweethome-menu-app.exe` 是尚未附加完整图片的中间产物；最终只分发 `release/` 中的产物，该目录不提交到源码仓库。打包前须完整保留 `content/catalog.json`、`content/catalog-groups.json`、`content/images/` 和 `content/images-s/`，以及升级用的 `content/legacy-png-sha256.json`。本地 PNG 备份不参与发布。

## Windows 开发启动

需要 Node.js 22.12+ 或 24、Rust stable、Visual Studio C++ 构建工具和 Windows SDK，以及 WebView2 Runtime。

```powershell
npm.cmd install
npm.cmd run desktop
```

`desktop` 自动识别项目内 `.tools/` Rust 工具链（如果存在），否则使用系统 PATH 中的 Rust。首次启动自动安装完整的 663 道预置菜品及其食材、分类和配图；开发模式从项目图片目录读取压缩详情图，正式版从 EXE 内读取。初始化期间界面显示加载提示，成功后不会在每次启动时重新添加。

桌面开发启动优先使用端口 5173；若该端口已被前端预览或其他程序占用，启动脚本自动选择可用端口，并同步设置 Vite 和桌面窗口地址。无需手动结束占用端口的进程。请使用 `npm.cmd run desktop` 启动，以启用这项处理。

`npm.cmd run desktop:build` 构建可执行程序（暂不生成签名安装包）。签名、分发方案仍待确定。单独运行 `npm.cmd run dev` 只启动 Vite；浏览器无法连接本地数据库，完整功能请使用 Tauri 窗口。

## 已连接功能

- 菜品列表、详情、全部字段新增／编辑、删除；同名二次确认，失败保留草稿，修改保存后留在详情。
- 菜名／食材别名搜索、多食材全部／任意模式、分类／难度筛选；会话内选菜，删除后清理选择。
- 食材与分类维护，别名冲突检查、引用展示、被引用食材的单位／删除保护。
- 在菜品编辑中替换食材并重新填写用量；同单位合并先预览，再整体保存。
- 从最新数据精确汇总必需／可选食材，保留未知用量及来源，预览并复制文字。
- 图片校验、摘要命名、持久保存及未引用文件清理；缺图显示默认图。
- 按日期记录吃过的菜，仅允许选择菜品库已有菜品，输入部分菜名即时匹配；按单日或日期范围导出 TXT、Markdown、CSV、XLSX。
- 新版 `.shmenu` 格式 2 完整备份、校验预览、覆盖确认、自动恢复备份。不兼容历史 Python 原型。

数据目录由 Tauri `app_local_data_dir()` 解析：Windows 为 `%LOCALAPPDATA%/com.sweethomemenu.client/`，包含 `menu.sqlite3`、`images/` 和 `recovery/`。卸载和设备损坏后的恢复依赖用户另外保存的完整备份。

## iOS 开发

在 WSL Ubuntu 的仓库根目录执行 `bash ios/build.sh build` 编译，执行 `bash ios/build.sh ipa` 生成未签名包。连接并信任 iPhone 后，执行 `bash ios/build.sh run` 签名安装。具体环境、VS Code 任务和真机验收见 [iOS 开发指南](ios/README.md)。

## 检查

```powershell
npm.cmd run build
npm.cmd run check:views
cargo test --workspace --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
```

若使用项目内 Rust，可先在当前 PowerShell 会话配置：

```powershell
$env:CARGO_HOME = Join-Path (Get-Location) '.tools/cargo'
$env:RUSTUP_HOME = Join-Path (Get-Location) '.tools/rustup'
$env:PATH = "$env:CARGO_HOME/bin;$env:PATH"
```

独立数据库示例：`cargo run -p sweethome-core --example init_db -- .runtime/database-dev`，不访问正式用户数据目录。

`src/demo.ts` 只供视图测试，不是运行时数据来源。说明见 [需求](docs/requirements.md)、[架构](docs/architecture.md)、[数据库](docs/database.md)、[业务与 IPC](docs/business.md) 和 [开发记录](docs/development.md)。
