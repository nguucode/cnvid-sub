@echo off
chcp 65001 >nul
echo === china-sub: cai dat lan dau ===
echo.

where uv >nul 2>nul
if errorlevel 1 (
  echo [1/2] Dang cai uv...
  powershell -ExecutionPolicy ByPass -c "irm https://astral.sh/uv/install.ps1 | iex"
  set "PATH=%USERPROFILE%\.local\bin;%PATH%"
) else (
  echo [1/2] Da co uv.
)

echo.
if defined ANTHROPIC_API_KEY (
  echo [2/2] Da co ANTHROPIC_API_KEY.
) else (
  echo [2/2] Dan key Claude API ^(lay tai https://platform.claude.com/settings/keys^):
  set /p KEY="Key: "
  call setx ANTHROPIC_API_KEY "%%KEY%%" >nul
  echo Da luu key.
)

echo.
echo Xong. Keo video tha vao run.bat de dich.
pause
