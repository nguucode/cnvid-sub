@echo off
rem Kéo video thả vào file này. Kết quả: <tên video>.csv cạnh video.
chcp 65001 >nul
if "%~1"=="" (
  echo Keo video tha vao run.bat de bat dau.
  pause
  exit /b 1
)
where uv >nul 2>nul || (
  echo Chua cai uv. Mo PowerShell va chay:
  echo   powershell -ExecutionPolicy ByPass -c "irm https://astral.sh/uv/install.ps1 | iex"
  pause
  exit /b 1
)
:next
uv run --script "%~dp0china_sub.py" "%~1"
shift
if not "%~1"=="" goto next
pause
