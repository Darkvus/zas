@echo off
rem The query is the first argument. Output is read as UTF-8.
chcp 65001 >nul
>> "%USERPROFILE%\zas-notes.txt" echo %~1
echo Saved to %USERPROFILE%\zas-notes.txt:
echo   %~1
