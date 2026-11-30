# 应用图标

`strawberry.png` 是圆角白底、倾斜草莓的图标母版。草莓沿用菜品图片的水粉／水彩笔触，白底外部透明。由内置 `image_gen` 生成并清理圆角边缘，提示词记录在 `prompts.json`。

通过项目自带的 Tauri CLI 转换为多尺寸 ICO、桌面 PNG、ICNS 以及白底不透明的 iOS 图标：

```powershell
node node_modules/@tauri-apps/cli/tauri.js icon assets/app-icon/strawberry.png --output .runtime/generated-app-icons --ios-color '#fff'
```

将输出的根目录文件与 `ios/` 文件更新到 `src-tauri/icons/`；当前目标平台不使用生成的 Android 文件。iOS 输出进一步转存为 24 位 RGB PNG，移除转换器留下的 254–255 alpha 通道；Windows 图标保留圆角外的透明像素。`src-tauri/tauri.conf.json` 引用这些图标，重新构建后嵌入 Windows EXE。图片格式转换只缩放或适配平台透明度，不重新绘制草莓。
