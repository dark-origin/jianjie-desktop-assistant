@echo off
rem Build distributable Windows packages for jianjie-desktop-assistant.
rem Output (release\):
rem   jianjie-desktop-assistant_<version>_x64-setup.exe     NSIS installer, one file
rem   jianjie-desktop-assistant_<version>_x64-portable.zip  unpack and run, no install
rem Notes:
rem   - Toolchain is x86_64-pc-windows-gnu, so WebView2Loader.dll cannot be linked
rem     into the exe; a truly single green exe is impossible on this toolchain.
rem   - The app stores config/data/cache next to the exe. NSIS installs into
rem     %LOCALAPPDATA%, writable without admin rights.
setlocal EnableDelayedExpansion
cd /d "%~dp0"

set "APP=jianjie-desktop-assistant"
set "OUT=release"
set "CONF=src-tauri\tauri.bundle.conf.json"

echo [1/6] Checking prerequisites
where bun >nul 2>nul
if errorlevel 1 (
    echo [ERROR] bun not found: https://bun.sh
    pause
    exit /b 1
)
where cargo >nul 2>nul
if errorlevel 1 (
    echo [ERROR] cargo not found: https://rustup.rs
    pause
    exit /b 1
)

echo [2/6] Closing a running instance so cargo can replace the exe
taskkill /IM "%APP%.exe" /F >nul 2>nul

echo [3/6] Installing frontend dependencies when node_modules is missing
if not exist node_modules (
    bun install
    if errorlevel 1 (
        echo [ERROR] bun install failed
        pause
        exit /b 1
    )
)

echo [4/6] Reading version from src-tauri\tauri.conf.json
set "VER="
for /f "usebackq delims=" %%v in (`bun -e "import {readFileSync} from 'fs'; console.log(JSON.parse(readFileSync('src-tauri/tauri.conf.json','utf8')).version)"`) do set "VER=%%v"
if not defined VER (
    echo [ERROR] cannot read version from src-tauri\tauri.conf.json
    pause
    exit /b 1
)
echo       version %VER%

echo [5/6] Building frontend, release binary and NSIS installer (first run takes a while)
call bun run tauri build --bundles nsis --config "%CONF%"
if errorlevel 1 (
    echo [ERROR] tauri build failed. Hints:
    echo   - crate registry unreachable: run "set CARGO_NET_OFFLINE=true" and retry
    echo   - NSIS missing: %%LOCALAPPDATA%%\tauri\NSIS must contain makensis.exe
    pause
    exit /b 1
)

echo [6/6] Collecting artifacts into %OUT%\
if exist "%OUT%" rmdir /s /q "%OUT%"
mkdir "%OUT%"

set "SETUP="
for %%f in ("src-tauri\target\release\bundle\nsis\*-setup.exe") do set "SETUP=%%~ff"
if not defined SETUP (
    echo [ERROR] NSIS installer not found under src-tauri\target\release\bundle\nsis
    pause
    exit /b 1
)
copy /y "!SETUP!" "%OUT%\%APP%_%VER%_x64-setup.exe" >nul

rem Portable zip: exe plus WebView2Loader.dll, which the GNU linker cannot embed.
set "PORT=%OUT%\_portable"
mkdir "%PORT%"
copy /y "src-tauri\target\release\%APP%.exe" "%PORT%\" >nul
set "WVL=src-tauri\target\release\WebView2Loader.dll"
if not exist "!WVL!" (
    for /d %%s in ("%USERPROFILE%\.cargo\registry\src\*") do (
        for /d %%d in ("%%s\webview2-com-sys-*") do (
            if exist "%%d\x64\WebView2Loader.dll" set "WVL=%%d\x64\WebView2Loader.dll"
        )
    )
)
if exist "!WVL!" (
    copy /y "!WVL!" "%PORT%\" >nul
) else (
    echo [WARN] WebView2Loader.dll not found, the portable zip may fail to start
)
powershell -NoProfile -Command "(Get-Date -Format 'yyyy-MM-ddTHH:mm:ss')" > "%PORT%\_stamp.txt"
set /p STAMP=<"%PORT%\_stamp.txt"
del "%PORT%\_stamp.txt"
> "%PORT%\build-info.txt" echo version=%VER%
>>"%PORT%\build-info.txt" echo built=%STAMP%
>>"%PORT%\build-info.txt" echo toolchain=x86_64-pc-windows-gnu
"%SystemRoot%\System32\tar.exe" -a -c -f "%OUT%\%APP%_%VER%_x64-portable.zip" -C "%PORT%" .
if errorlevel 1 (
    echo [ERROR] portable zip creation failed
    pause
    exit /b 1
)
rmdir /s /q "%PORT%"

echo.
echo Done. Artifacts in "%CD%\%OUT%":
for %%f in ("%OUT%\*") do echo   %%~nxf  %%~zf bytes
echo.
echo   NSIS installer installs into %%LOCALAPPDATA%%\%APP% without admin rights.
echo   Portable zip keeps config/data/cache beside the exe.
echo   Both are unsigned, so SmartScreen warns about an unknown publisher.
pause
endlocal
