@echo off
rem site/ を再生成して Vercel にデプロイする
cd /d %~dp0
powershell -ExecutionPolicy Bypass -File build-site.ps1 || exit /b 1
call npx vercel deploy site --prod --yes
