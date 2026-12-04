@echo off
rem One-click dev launcher: Vite HMR for frontend, auto rebuild for Rust.
rem Usage: double-click this file, or run "start-dev.bat" in a terminal.
setlocal
cd /d "%~dp0"

rem Step 1: check bun
where bun >nul 2>nul
if errorlevel 1 (
    echo [ERROR] bun not found. Install it from https://bun.sh
    pause
    exit /b 1
)

rem Step 2: check Rust toolchain (tauri dev needs cargo)
where cargo >nul 2>nul
if errorlevel 1 (
    echo [ERROR] cargo not found. Install Rust from https://rustup.rs
    pause
    exit /b 1
)

rem Step 3: free dev port 1420 if a stale vite instance is still listening
set PORT=1420
netstat -ano | findstr ":%PORT% .*LISTENING" >nul 2>nul
if not errorlevel 1 (
    for /f "tokens=5" %%P in ('netstat -ano ^| findstr ":%PORT% .*LISTENING"') do (
        echo [SETUP] Port %PORT% is held by PID %%P, killing stale instance...
        taskkill /PID %%P /F >nul 2>nul
    )
    timeout /t 1 /nobreak >nul
)

rem Step 4: install frontend deps on first run
if not exist node_modules (
    echo [SETUP] Installing frontend dependencies...
    bun install
    if errorlevel 1 (
        echo [ERROR] bun install failed. Check your network and retry.
        pause
        exit /b 1
    )
)

echo [DEV] Starting tauri dev: frontend hot-reloads instantly, Rust rebuilds on change.
echo [DEV] Close the app window or press Ctrl+C to stop.
bun run tauri dev
endlocal
