@echo off
setlocal
pushd "%~dp0.." || exit /b 1
cargo xtask tailwind %*
set "EXIT_CODE=%ERRORLEVEL%"
popd
exit /b %EXIT_CODE%
