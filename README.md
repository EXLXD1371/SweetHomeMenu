# SweetHomeMenu

目标技术栈：Tauri 2 + Vue 3 + TypeScript + Rust + SQLite。当前检出目录仅实现 Vue 菜品展示页设计预览，未接入 Tauri、Rust 或数据库。

## 预览

使用 Node.js 22.12+ 或 24：

```powershell
npm.cmd install
npm.cmd run dev
```

访问终端输出的本地地址。`npm.cmd run build` 执行 TypeScript 检查并构建至 `dist/`；`npm.cmd run preview` 预览构建结果。Vite 服务器仅用于开发预览，不是产品业务服务。

## 本次范围

- 单一菜品展示页，桌面四列、平板三或两列、手机两列布局。
- 菜名搜索、食材及别名搜索、多食材全部／任意匹配、分类、两项难度上限筛选。
- 多选、已选总数、查看已选、逐项取消和清空；切换筛选保留选择。
- 本地原创 SVG 示意插图、缺图默认图、搜索空状态和键盘焦点。
- 新增、详情、食材清单入口仅提示暂未开放；删除入口及其他页面留待对应功能阶段实施。

`src/demo.ts` 为示例展示数据，刷新恢复初始状态，不持久化。无真实图片下载、业务汇总、IPC 命令或后端实现。示例插图仅用于设计预览。

设计说明见 [菜品展示页](docs/dish-display.md)，产品约束见 [需求](docs/requirements.md)，架构见 [技术方案](docs/architecture.md)。历史 Python 原型记录保留于文档，源码不在本次检出目录中。
