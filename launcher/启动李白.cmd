@echo off
setlocal
set "ELECTRON_RUN_AS_NODE="
cd /d "%~dp0"

set "PET_DIR=%~dp0"
if "%PET_DIR:~-1%"=="\" set "PET_DIR=%PET_DIR:~0,-1%"

rem --- Create a shortcut next to this file (create if missing, repair if the folder moved) ---
rem The shortcut name is stored as base64 so this file stays pure ASCII under any codepage.
rem It is written to %TEMP% first and then moved, so Windows stores an ABSOLUTE target
rem and the .lnk keeps working after being dragged to the desktop.
powershell -NoProfile -ExecutionPolicy Bypass -Command "$d=$env:PET_DIR; $n=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('5qGM5a6g5p2O55m9')); $p=Join-Path $d ($n+'.lnk'); $w=New-Object -ComObject WScript.Shell; $need=$true; if(Test-Path -LiteralPath $p){ try { $o=$w.CreateShortcut($p); if($o.TargetPath -eq (Join-Path $d 'electron.exe')){ $need=$false } } catch {} } if($need){ $tmp=Join-Path $env:TEMP ([guid]::NewGuid().ToString()+'.lnk'); $s=$w.CreateShortcut($tmp); $s.TargetPath=(Join-Path $d 'electron.exe'); $s.Arguments=([char]34+(Join-Path $d 'app')+[char]34); $s.WorkingDirectory=$d; $s.IconLocation=((Join-Path $d 'app\assets\app.ico')+',0'); $s.Description=$n; $s.Save(); Move-Item -LiteralPath $tmp -Destination $p -Force }"

start "" "%~dp0electron.exe" "%~dp0app"
