@echo off
chcp 65001 >nul
cd /d "%~dp0"
echo Сборка DIN-Schema (release)... Лог сохраняется в build.log
cargo build --release > build.log 2>&1
set BUILD_ERR=%ERRORLEVEL%
type build.log
if not "%BUILD_ERR%"=="0" (
    echo.
    echo Ошибка сборки! Полный лог сохранен в build.log
    pause
    exit /b 1
)
taskkill /F /IM din-schema.exe >nul 2>&1
timeout /t 1 /nobreak >nul
copy /Y "target\release\din-schema.exe" "din-schema.exe" >nul
if errorlevel 1 (
    echo.
    echo Не удалось перезаписать din-schema.exe — закрой программу вручную и запусти build_exe.bat снова.
    pause
    exit /b 1
)
echo.
echo Готово! Лог сборки: build.log. Запускаю din-schema.exe...
start "" "din-schema.exe"
