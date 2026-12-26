@echo off
rem Trial only: runs once at the end of the Windows setup in the virtual machine. Copies the test folder in and starts the
rem check at the next sign-in, on an ordinary desktop.
echo here > \\host.lan\Data\out\installed.txt
:wait
if not exist \\host.lan\Data\snipdeck\Cargo.toml ( timeout /t 5 /nobreak >nul & goto wait )
robocopy \\host.lan\Data\snipdeck C:\snipdeck /E /NFL /NDL /NJH /NP > \\host.lan\Data\out\copy.txt
schtasks /Create /F /TN SnipdeckTrial /SC ONLOGON /RU %USERNAME% /IT /RL HIGHEST /TR "C:\snipdeck\tools\windows-trial\vm\start.cmd" >> \\host.lan\Data\out\copy.txt 2>&1
shutdown /r /t 10
