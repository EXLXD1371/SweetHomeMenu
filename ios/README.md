# 在 Windows 上开发「家的菜单」iOS 版

项目根目录保留 Vue、Rust 和 Windows 桌面工程。iPhone 工程在 `ios/`。首次导入 663 道内置菜品和图片需要一些时间，完成后可离线使用。iPhone 与电脑的用户数据各自独立，需要在应用里导出和恢复格式 2 的 `.shmenu` 完整备份来迁移。

## 用 VS Code 打开

1. Windows 端 VS Code 安装 WSL 扩展（`ms-vscode-remote.remote-wsl`）。
2. 在 Ubuntu 终端进入仓库并运行下方命令。左下角应显示 WSL 与 Ubuntu。首次配置环境后请新开终端。
3. 在 WSL 扩展环境安装 Vue - Official、rust-analyzer、Swift，分别用于编辑前端、业务层和 iOS 容器。运行构建任务无需这些语言扩展。

```bash
cd ~/development/project/SweetHomeMenu
code .
```

当前 Ubuntu 使用 Node.js 24、npm、Rust stable（含 `aarch64-apple-ios`）、Swift、clang、llvm-ar、xtool 和已配置的 iPhoneOS SDK。打包还需 zip。可用 `swift sdk list`、`rustup target list --installed`、`xtool --version` 检查环境。新环境需先用 `xtool setup` 配置 SDK，并用 `rustup target add aarch64-apple-ios` 添加 Rust 目标。SDK 位置与默认值不同时将 `IPHONEOS_SDKROOT` 指向 iPhoneOS.sdk 目录。

## 编译与打包

在 VS Code 按 Ctrl+Shift+P，选择“任务: 运行任务”，再选择以 iOS 开头的任务。也可在 Ubuntu 仓库根目录执行对应命令。

| 操作 | 命令 | 输出 |
| --- | --- | --- |
| 编译 | `bash ios/build.sh build` | `ios/xtool/SweetHomeMenu.app` |
| 打包 | `bash ios/build.sh ipa` | `ios/xtool/SweetHomeMenu.ipa`，未签名 |
| 查看 USB 设备 | `xtool devices --usb --no-wait` | 设备列表 |
| 真机安装 | `bash ios/build.sh run` | 重新编译并通过 xtool 签名、安装 |

也可使用 `npm run ios:build`、`npm run ios:ipa`、`npm run ios:run`。脚本会检查 TypeScript，构建离线页面和 ARM64 Rust 静态库，最后进入 `ios/` 运行 xtool。默认构建最低支持 iOS 17.0。未签名的 IPA 无法直接在手机上安装。

如果遇到 `Could not find Package.swift`，请从仓库根目录运行上面的脚本。`Package.swift` 位于 `ios/`。单独调试 Swift 可先在根目录运行 `bash ios/build.sh prepare`，再执行 `(cd ios && xtool dev build)`。修改 Vue 或 Rust 后需要重新准备资源。

## 通过 USB 连接 iPhone

解锁手机，用数据线连接。保持 Ubuntu 终端打开，退出可能正在使用手机的 Windows 程序。先在 Windows PowerShell 执行 `usbipd list`，找到 Apple Mobile Device 的 BUSID。下面以 2-5 为例，换接口后请重新查看。

```powershell
$bus = '2-5'
# 仅当状态为 Not shared 时，在管理员 PowerShell 执行下一行
usbipd bind --busid $bus
# 已是 Shared 时直接执行这一行，已是 Attached 时跳过
usbipd attach --wsl --busid $bus
```

如果报 `Device busy (exported)`，先确认没有进行手机同步或备份。可以在管理员 PowerShell 中临时暂停正在占用手机的 Apple Mobile Device Service 并重试。

```powershell
$bus = '2-5'
$svc = Get-Service -Name 'Apple Mobile Device Service' -ErrorAction Stop
$wasRunning = $svc.Status -eq 'Running'
try {
    if ($wasRunning) { Stop-Service -Name $svc.Name -ErrorAction Stop }
    usbipd attach --wsl --busid $bus
} finally {
    if ($wasRunning) { Start-Service -Name $svc.Name }
}
usbipd list
```

确认显示 Attached 后回到 Ubuntu，手机保持解锁。初次配对时在 iPhone 上点“信任”并输入手机密码，然后再次验证。

```bash
cd ~/development/project/SweetHomeMenu
idevicepair pair
idevicepair validate
xtool devices --usb --no-wait
bash ios/build.sh run
```

设备列表为空时先检查 Windows 是否显示 Attached，再查看 `systemctl status usbmuxd`。如果手机要求开启开发者模式，在“设置 → 隐私与安全性 → 开发者模式”中启用并按提示重启。重启或拔线后重新检查 USB 转接。按 xtool 的提示在本机完成 Apple 账户验证，切勿提交凭据。如果提示未受信任的开发者，在“设置 → 通用 → VPN 与设备管理”中确认自己的开发者身份。结束后在 PowerShell 运行 `usbipd detach --busid 2-5` 将手机交回 Windows。

## 回归测试

在仓库根目录运行。最后两行用于 Linux WebKit 测试，需先完成 `bash ios/build.sh build`，并安装 Python 3、python3-gi、gir1.2-webkit2-4.1、xvfb、xauth。

```bash
npm run build
npm run check:views
cargo test --workspace --locked
cargo test --release --locked -p sweethome-ios -- --include-ignored
cargo rustc --locked -p sweethome-ios --release --lib --crate-type cdylib
GDK_BACKEND=x11 xvfb-run -a python3 ios/check-web.py
```

Linux WebKit 使用临时数据库测试页面和 Rust 接口。真机仍需验证触控、键盘、选图、复制和系统文件选择器。建议新增一条带图菜品，重启确认图片和数据仍可读取，再分别测试用餐记录导出和两端备份互导。恢复会覆盖当前数据，先保存独立备份。

## 本机 WSL 大文件传输兼容模式

本机用系统 usbmuxd 传输完整应用时曾在连接后停住。可用 `journalctl -u usbmuxd -n 30` 检查是否出现 `asyncReadComplete, message was too large (65536 bytes, max = 65535)`。若已卡住，先按 Ctrl+C 中断，重新插线并转接 USB，确认 `idevicepair validate` 成功。

建议在这台电脑上使用下面的命令安装更新，或选择 VS Code 的“iOS 安装到 iPhone（WSL 小传输块）”任务。

```bash
cd ~/development/project/SweetHomeMenu
bash ios/wsl-usb.sh
```

脚本只在传输期间使用较小的 USB 发送块，不修改应用内容。请用普通用户运行，按提示输入 Ubuntu 的 sudo 密码。它会临时切换 WSL 内的 USB 服务，期间不要进行其他手机传输。结束时恢复系统 usbmuxd。若终端异常关闭，可执行 `sudo systemctl stop shm-xtool-usb.service` 和 `sudo systemctl restart usbmuxd`。只检查配对及服务切换时运行 `bash ios/wsl-usb.sh check`。本次安装已缓存编译好的工具。新环境需安装 curl、build-essential、pkg-config、libusb-1.0-0-dev、libplist-dev、libimobiledevice-dev、libtool、automake、autoconf、libimobiledevice-utils 和 usbmuxd，首次会下载并校验上游源码。

如果安装及验证均达到 100%，但 `xtool launch` 报调试服务错误，请在 iPhone 上检查开发者模式和信任设置，再从主屏幕手动启动。已安装的版本无需因此重新打包。

