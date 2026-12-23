@echo off
setlocal
cd /d "%~dp0"
echo [PersianVM 0.2.1] Building optimized Windows executable (WebView UI)...
echo.

REM Requirements (one-time):
REM   1. Rust toolchain          - https://rustup.rs
REM   2. Visual Studio Build Tools with "Desktop development with C++"
REM      (MSVC x64 + Windows SDK)  - needed by the MSVC linker and icon embedding
REM   3. WebView2 Runtime        - preinstalled on Windows 10/11

cargo build --release
if errorlevel 1 (
  echo.
  echo Build failed. Check the Rust toolchain and Visual C++ Build Tools.
  pause
  exit /b 1
)

if exist "target\release\persianvm.exe" (
  copy /Y "target\release\persianvm.exe" "target\release\PersianVM.exe" >nul
  echo.
  echo Build completed:
  echo   %CD%\target\release\PersianVM.exe
  echo.
  echo - The Rooyin font, UI and icon are embedded inside the EXE.
  echo - assets\icon.ico is embedded as the EXE icon automatically (build.rs).
  echo - On first launch, if QEMU is missing, the installer download starts
  echo   automatically (SHA-512 verified) exactly like PersianVM 0.1.x.
) else (
  echo Cargo completed, but the expected executable was not found.
  pause
  exit /b 1
)
pause
