@echo off
rem Double-click this file to test Snipdeck on this Windows PC. It asks 1.0 check (about 40 minutes), Quick
rem check (about 14 minutes) or Full test (about an hour), then starts the test wizard (tools\windows-test\run-tests.ps1) in Windows
rem PowerShell 5.1 and keeps this window open at the end. Any argument skips the question and goes to the wizard
rem unchanged (for example: -Mode release, or -SelfTest).
setlocal
title Test Snipdeck on Windows
cd /d "%~dp0"
set "CODE=1"
set "PSEXE=%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe"
set "WIZARD=%~dp0tools\windows-test\run-tests.ps1"

set "PICK="
if not exist "%WIZARD%" goto :nofiles
if not exist "%PSEXE%" goto :nopowershell

if not "%~1"=="" goto :run
echo.
echo  What do you want to do?
echo.
echo    1  1.0 check - about 40 minutes. What has to work before 1.0
echo       (backup, password, pasting, clipboard, triggers, docking, start-up).
echo       The first 22 of 30 steps run by themselves.
echo    2  Quick check - about 14 minutes. Only what changed lately
echo       (the new Panel, Recent, Alt+Tab, docking, the render check).
echo    3  Full test - about an hour. Everything.
echo.
choice /c 123 /n /m " Press 1, 2 or 3: "
set "ANSWER=%ERRORLEVEL%"
if "%ANSWER%"=="1" set "PICK=-Mode release"
if "%ANSWER%"=="2" set "PICK=-Mode qc"

:run
"%PSEXE%" -NoProfile -ExecutionPolicy Bypass -File "%WIZARD%" %PICK% %*
set "CODE=%ERRORLEVEL%"
if "%CODE%"=="0" goto :end
echo.
echo  The test wizard stopped because of a problem (code %CODE%).
echo  Read the message above. More detail is saved in:
echo    %~dp0spikes-results\wizard-log.txt
echo  If you ask Claude for help, send that file.
goto :end

:nofiles
echo.
echo  Some Snipdeck files are missing next to this file.
echo  If you downloaded a ZIP: right-click the ZIP, choose "Extract All", open the new folder,
echo  and double-click this file again from there (not from inside the ZIP).
goto :end

:nopowershell
echo.
echo  Windows PowerShell was not found on this PC, so the test wizard cannot start.
echo  It is part of Windows 10 and 11; ask Claude for help if it is missing.
goto :end

:end
echo.
echo  Press any key to close this window.
pause >nul
endlocal & exit /b %CODE%
