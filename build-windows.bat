@echo off
cd /d "%~dp0"
where cargo >nul 2>&1
if errorlevel 1 (
  echo Rust is not installed. Visit https://rustup.rs/ and install it first.
  pause
  exit /b 1
)
cargo build --release
if errorlevel 1 (
  echo Build failed. See the messages above.
  pause
  exit /b 1
)
echo Built target\release\rust-notepad.exe
pause
