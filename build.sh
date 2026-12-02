#!/usr/bin/env bash
# 构建免安装绿色包：dist/LiBaiPet
# 用法：在 cat-pet 目录下执行 ./build.sh
set -euo pipefail

cd "$(dirname "$0")"

if [ ! -d desktop/node_modules/electron/dist ]; then
  echo "✗ 找不到 desktop/node_modules/electron/dist"
  echo "  请先在 desktop 目录执行 npm install（详见 README 三、3.2 手动补二进制）"
  exit 1
fi

echo "→ 清理 dist/LiBaiPet"
rm -rf dist/LiBaiPet
mkdir -p dist/LiBaiPet/app

echo "→ 拷贝 Electron 运行时"
cp -a desktop/node_modules/electron/dist/. dist/LiBaiPet/

echo "→ 拷贝应用代码"
cp index.html dist/LiBaiPet/app/
cp desktop/main.js desktop/preload.js desktop/package.json dist/LiBaiPet/app/

echo "→ 拷贝图标"
cp -r desktop/assets dist/LiBaiPet/app/

echo "→ 拷贝原生依赖（全局键鼠监听）"
mkdir -p dist/LiBaiPet/app/node_modules
cp -r desktop/node_modules/uiohook-napi dist/LiBaiPet/app/node_modules/
cp -r desktop/node_modules/node-gyp-build dist/LiBaiPet/app/node_modules/


echo "→ 拷贝使用说明"
cp "使用说明.txt" dist/LiBaiPet/

echo "→ 生成启动器"
printf '@echo off\r\nset "ELECTRON_RUN_AS_NODE="\r\ncd /d "%%~dp0"\r\nstart "" "%%~dp0electron.exe" "%%~dp0app"\r\n' \
  > "dist/LiBaiPet/启动李白.cmd"

echo "✓ 构建完成：dist/LiBaiPet（双击 启动李白.cmd）"
du -sh dist/LiBaiPet
