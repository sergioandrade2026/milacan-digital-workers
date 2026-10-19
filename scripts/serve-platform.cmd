@echo off
setlocal
cd /d "%~dp0.."
set "NUMAMATSU_ORIGIN=http://localhost:8080"
set "NUMAMATSU_DATA_DIR=%CD%\data"
set "NUMAMATSU_PORTFOLIO_DATA_DIR=%CD%\projects\portfolio\data"
set "NUMAMATSU_DEMO_BILLING=1"
set "NUMAMATSU_LOCAL_MAIL=1"
if not defined NUMAMATSU_REQUIRE_EMAIL_VERIFICATION set "NUMAMATSU_REQUIRE_EMAIL_VERIFICATION=0"
.tools\dx.exe serve --package numamatsu-platform --platform web --fullstack --port 8080 --addr 127.0.0.1 --open false --interactive false
