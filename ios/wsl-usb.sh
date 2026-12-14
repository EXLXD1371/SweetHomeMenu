#!/usr/bin/env bash
# Work around "asyncReadComplete ... 65536 bytes, max = 65535" on WSL USB/IP.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ ${1:-run} == run || ${1:-run} == check ]] || { echo "Usage: bash ios/wsl-usb.sh [check|run]"; exit 2; }
grep -qi microsoft /proc/sys/kernel/osrelease || { echo '仅适用于 WSL 2'; exit 1; }
[[ $EUID != 0 ]] || { echo '请用普通用户运行，仅切换 USB 服务时需要 sudo。'; exit 1; }
unit=shm-xtool-usb
bin=/run/shm-xtool-usbmuxd
cache="$HOME/.cache/sweethome-xtool"
mkdir -p "$cache"
exec 9>"$cache/usb.lock"
flock -n 9 || { echo '另一个 USB 安装任务正在运行'; exit 1; }
build_helper() (
  temp=$(mktemp -d)
  cd "$temp"
  echo "正在临时目录 $temp 编译 usbmuxd"
  curl -fsSL --retry 2 --max-time 90 -o src.tar.bz2 \
    https://github.com/libimobiledevice/usbmuxd/releases/download/1.1.1/usbmuxd-1.1.1.tar.bz2
  echo 'c0ec9700172bf635ccb5bed98daae607d2925c2bc3597f25706ecd9dfbfd2d9e  src.tar.bz2' | sha256sum -c -
  tar -xjf src.tar.bz2 --strip-components=1
  # Avoid full USB frames, keep the inbound limit unchanged, and isolate the socket.
  sed -i 's/^#define USB_MTU .*/#define USB_MTU 16383/' src/usb.h
  sed -i 's/PLIST_FORMAT_XML/MUX_PLIST_FORMAT_XML/g;s/PLIST_FORMAT_BINARY/MUX_PLIST_FORMAT_BINARY/g' src/utils.h src/utils.c src/conf.c
  sed -i 's#/var/run/usbmuxd#/run/shm-xtool-usb/usbmuxd#g' src/main.c
  ./configure --without-systemd
  make -j4
  install -m 0755 src/usbmuxd "$cache/usbmuxd-1.1.1-mtu16383"
)
helper="$cache/usbmuxd-1.1.1-mtu16383"
if [[ ! -x $helper ]]; then build_helper; fi
if [[ ${1:-run} == run ]]; then bash ios/build.sh prepare; fi
systemctl is-active --quiet usbmuxd || { echo '请先用 usbipd 将 iPhone 连接到 WSL。'; exit 1; }
[[ -S /run/usbmuxd && ! -L /run/usbmuxd && ! -e /run/$unit ]] || { echo 'USB 服务状态异常，未改动现有服务。'; exit 1; }
timeout 10 idevicepair validate
sudo -v
restore() {
  sudo systemctl stop "$unit.service" 2>/dev/null || true
  sudo systemctl restart usbmuxd || echo '请运行 sudo systemctl restart usbmuxd 恢复 USB 服务。' >&2
}
sudo install -m 0755 -o root -g root "$helper" "$bin"
sudo systemctl stop usbmuxd
trap restore EXIT
trap 'exit 130' INT TERM HUP
# Preflight connects to /run/usbmuxd immediately on startup.
sudo ln -sTf "/run/$unit/usbmuxd" /run/usbmuxd
sudo systemd-run --unit="$unit" --collect -p User=usbmux -p RuntimeDirectory="$unit" \
  -p NoNewPrivileges=yes -p RuntimeMaxSec=1800 "$bin" -f
sleep 3
timeout 10 idevicepair validate
if [[ ${1:-run} == run ]]; then
  cd ios
  xtool dev run --usb
fi
