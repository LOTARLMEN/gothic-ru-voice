@echo off
setlocal
cd /d "%~dp0"
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvarsall.bat" x86 >nul
if errorlevel 1 exit /b 1
if not exist bin mkdir bin
if not defined READER_TEST_DIR set "READER_TEST_DIR=%~dp0installer\work\runtime"
cl /nologo /DREADER_BRIDGE_TEST /utf-8 /EHsc /std:c++17 /MT /O2 /Febin\bridge-test.exe /Fobin\bridge-test.obj tests\Bridge.cpp
if errorlevel 1 exit /b 1
bin\bridge-test.exe
