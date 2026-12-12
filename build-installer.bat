@echo off
setlocal
cd /d "%~dp0"
where cargo >nul 2>&1
if errorlevel 1 goto missingrust
set "ISCC="
for /f "delims=" %%I in ('where ISCC.exe 2^>nul') do if not defined ISCC set "ISCC=%%I"
for %%D in ("%ProgramFiles%" "%ProgramFiles(x86)%" "%LOCALAPPDATA%\Programs") do (
  if not defined ISCC if exist "%%~D\Inno Setup 7\ISCC.exe" set "ISCC=%%~D\Inno Setup 7\ISCC.exe"
  if not defined ISCC if exist "%%~D\Inno Setup 6\ISCC.exe" set "ISCC=%%~D\Inno Setup 6\ISCC.exe"
)
if not defined ISCC goto missinginno
cargo build --release
if errorlevel 1 goto failed
set "APPVER="
for /f "tokens=2 delims==" %%V in ('findstr /b /c:"version = " Cargo.toml') do set "APPVER=%%~V"
set "APPVER=%APPVER: =%"
set "APPVER=%APPVER:"=%"
if not defined APPVER set "APPVER=0.2.0"
"%ISCC%" /DAppVersion=%APPVER% installer.iss
if errorlevel 1 goto failed
echo.
echo Installer created: dist\Notepad-Setup.exe
explorer "%~dp0dist"
pause
exit /b 0
:missingrust
echo Cargo was not found. Install Rust and reopen this file.
pause
exit /b 1
:missinginno
echo Install Inno Setup from https://jrsoftware.org/inno-setup/downloads
 echo Or run: winget install --id JRSoftware.InnoSetup -e
pause
exit /b 1
:failed
echo Build failed. Review the error above.
pause
exit /b 1
