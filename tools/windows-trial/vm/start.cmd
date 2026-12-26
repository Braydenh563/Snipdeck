@echo off
schtasks /Change /TN SnipdeckTrial /DISABLE >nul
cd /d C:\snipdeck
timeout /t 45 /nobreak >nul
powershell -NoProfile -ExecutionPolicy Bypass -File tools\windows-trial\drive.ps1 > C:\snipdeck\drive.txt 2>&1
:share
if not exist \\host.lan\Data\out ( timeout /t 5 /nobreak >nul & goto share )
copy /y C:\snipdeck\drive.txt \\host.lan\Data\out\ >nul
robocopy C:\snipdeck\spikes-results \\host.lan\Data\out\spikes-results /E /NFL /NDL /NJH /NP >nul
robocopy C:\snipdeck\trial-out \\host.lan\Data\out\trial-out /E /NFL /NDL /NJH /NP >nul
echo done> \\host.lan\Data\out\done.txt
