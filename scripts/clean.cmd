@echo off
setlocal
pushd "%~dp0.." || exit /b 1
cargo xtask clean %*
set "EXIT_CODE=%ERRORLEVEL%"
popd
exit /b %EXIT_CODE%
