@echo off
rem site/ を再生成して Vercel にデプロイする
cd /d %~dp0
powershell -ExecutionPolicy Bypass -File build-site.ps1 || exit /b 1

rem Vercel は git リポジトリ内でデプロイすると最新コミットの作者を
rem デプロイ元として扱い、チーム未参加だと TEAM_ACCESS_REQUIRED で
rem ブロックされる。site/ をリポジトリ外の一時フォルダへコピーして
rem デプロイすることで、CLI ログインユーザーとしてデプロイする。
set "DEPLOY_DIR=%TEMP%\kaken-site-deploy"
if exist "%DEPLOY_DIR%" rmdir /s /q "%DEPLOY_DIR%"
mkdir "%DEPLOY_DIR%"
robocopy site "%DEPLOY_DIR%\site" /E /NFL /NDL /NJH /NJS >nul
cd /d "%DEPLOY_DIR%\site"
call npx vercel deploy . --prod --yes
