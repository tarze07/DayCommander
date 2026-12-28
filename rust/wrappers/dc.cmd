@echo off
rem DayCommander (Rust) for cmd.exe: after F10 the console stays in the directory
rem of the active panel, like mc. Keep this file next to daycommander-rs.exe
rem (or set DAYCOMMANDER_EXE) and run "dc" instead of the exe.
setlocal
set "DC_EXE=%DAYCOMMANDER_EXE%"
if not defined DC_EXE set "DC_EXE=%~dp0daycommander-rs.exe"
set "DC_FILE=%TEMP%\daycommander-pwd-%RANDOM%%RANDOM%.txt"
"%DC_EXE%" --printwd "%DC_FILE%" %*
set "DC_DIR="
if exist "%DC_FILE%" (
  rem The file is UTF-8: read it in code page 65001, then switch back.
  for /f "tokens=2 delims=:." %%c in ('chcp') do set "DC_CP=%%c"
  chcp 65001 >nul
  set /p DC_DIR=<"%DC_FILE%"
  call chcp %%DC_CP%% >nul
  del "%DC_FILE%" >nul 2>&1
)
endlocal & if not "%DC_DIR%"=="" cd /d "%DC_DIR%"
