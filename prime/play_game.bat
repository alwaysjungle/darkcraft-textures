@echo off
setlocal
pushd "%~dp0"
if exist "target\debug\worldplanner.exe" (
    "target\debug\worldplanner.exe" --play %*
) else (
    "target\release\worldplanner.exe" --play %*
)
set "game_exit=%errorlevel%"
popd
exit /b %game_exit%
