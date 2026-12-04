#!/usr/bin/env bash
#
# 构建免安装绿色包（Electron 运行时 + 应用代码 + 原生依赖）
#
#   ./build.sh                    输出到 <本脚本目录>/dist/LiBaiPet
#   ./build.sh /d/out/LiBaiPet    输出到指定目录（相对路径按当前工作目录解析）
#   ./build.sh -h                 查看帮助
#
set -euo pipefail

usage() {
  cat <<'EOF'
用法: ./build.sh [--slim] [输出目录]

  输出目录     可选。默认 <本脚本目录>/dist/LiBaiPet
               相对路径按“当前工作目录”解析，支持 /d/xxx 与 D:/xxx 两种写法
  --slim       精简包：只保留 zh-CN / en-US 语言包，去掉 D3D12 / Vulkan 着色器组件
               体积约从 359MB 降到 280MB（纯 2D 界面用不到这些）
  -h, --help   显示本帮助

示例:
  ./build.sh
  ./build.sh ~/Desktop/LiBaiPet
  ./build.sh "D:/portable/LiBaiPet"
EOF
}

SLIM=0
if [ "${1:-}" = "--slim" ]; then SLIM=1; shift; fi

OUT_ARG=""
case "${1:-}" in
  -h|--help) usage; exit 0 ;;
  "") ;;
  *) OUT_ARG="$1" ;;
esac

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# ---------- 解析输出目录 ----------
if [ -z "$OUT_ARG" ]; then
  OUT="$SCRIPT_DIR/dist/LiBaiPet"
else
  case "$OUT_ARG" in
    /*)                 OUT="$OUT_ARG" ;;        # POSIX 绝对路径（Git Bash 的 /d/...）
    [A-Za-z]:[\\/]*)    OUT="$OUT_ARG" ;;        # Windows 盘符路径 D:/ 或 D:\
    *)                  OUT="$(pwd)/$OUT_ARG" ;; # 相对当前工作目录
  esac
fi
OUT="${OUT%/}"

# ---------- 安全检查 ----------
case "$OUT" in
  /|/[a-zA-Z]|/[a-zA-Z]/)
    echo "✗ 拒绝把根目录作为输出目录：$OUT" >&2; exit 1 ;;
esac
if [ -f "$OUT" ]; then
  echo "✗ 输出路径是一个文件，不是目录：$OUT" >&2; exit 1
fi
if [ "$OUT" = "$SCRIPT_DIR" ]; then
  echo "✗ 输出目录不能是脚本所在目录本身：$OUT" >&2; exit 1
fi

# ---------- 环境检查 ----------
if [ ! -d "$SCRIPT_DIR/desktop/node_modules/electron/dist" ]; then
  echo "✗ 找不到 desktop/node_modules/electron/dist" >&2
  echo "  请先在 desktop 目录执行 npm install（详见 README 三、3.2 手动补二进制）" >&2
  exit 1
fi

# ---------- 清理旧产物 ----------
if [ -d "$OUT" ]; then
  if [ -f "$OUT/app/index.html" ] || [ -f "$OUT/electron.exe" ]; then
    echo "→ 清理上一次的产物：$OUT"
    rm -rf "$OUT"
  else
    echo "✗ 目标目录已存在，但不像构建产物，拒绝删除：$OUT" >&2
    echo "  请手动确认后删除，或换一个输出目录。" >&2
    exit 1
  fi
fi

mkdir -p "$OUT/app"

# ---------- 拷贝 ----------
echo "→ 拷贝 Electron 运行时"
cp -a "$SCRIPT_DIR/desktop/node_modules/electron/dist/." "$OUT/"

echo "→ 拷贝应用代码"
cp "$SCRIPT_DIR/index.html" "$OUT/app/"
cp "$SCRIPT_DIR/desktop/main.js" "$SCRIPT_DIR/desktop/preload.js" \
   "$SCRIPT_DIR/desktop/package.json" "$OUT/app/"

echo "→ 拷贝图标"
cp -r "$SCRIPT_DIR/desktop/assets" "$OUT/app/"

echo "→ 拷贝原生依赖（全局键鼠监听）"
mkdir -p "$OUT/app/node_modules"
cp -r "$SCRIPT_DIR/desktop/node_modules/uiohook-napi" "$OUT/app/node_modules/"
cp -r "$SCRIPT_DIR/desktop/node_modules/node-gyp-build" "$OUT/app/node_modules/"

if [ "$SLIM" = "1" ]; then
  echo "→ 精简：只保留 zh-CN / en-US 语言包"
  find "$OUT/locales" -maxdepth 1 -type f ! -name 'zh-CN.pak' ! -name 'en-US.pak' -delete
  echo "→ 精简：移除 D3D12 / Vulkan 着色器组件"
  rm -f "$OUT/dxcompiler.dll" "$OUT/vk_swiftshader.dll" "$OUT/vk_swiftshader_icd.json" "$OUT/vulkan-1.dll"
fi

echo "→ 拷贝使用说明与启动器"
cp "$SCRIPT_DIR/使用说明.txt" "$OUT/"
cp "$SCRIPT_DIR/launcher/启动李白.cmd" "$OUT/"

# ---------- 完成 ----------
echo
echo "✓ 构建完成"
echo "  输出目录：$OUT"
echo "  启动方式：双击「启动李白.cmd」（首次运行会在同目录生成 桌宠李白.lnk）"
du -sh "$OUT" 2>/dev/null || true
