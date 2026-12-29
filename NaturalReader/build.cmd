@echo off
setlocal
cd /d "%~dp0"
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvarsall.bat" x86 >nul
if errorlevel 1 exit /b 1
if not exist bin mkdir bin
cl /nologo /EHsc /std:c++17 /MT /O2 /Febin\documents-test.exe /Fobin\documents-test.obj tests\Documents.cpp
if errorlevel 1 exit /b 1
bin\documents-test.exe
if errorlevel 1 exit /b 1
MSBuild.exe NaturalReader.vcxproj /p:Configuration=Release /p:Platform=Win32 /m:2 /v:minimal /nologo
if errorlevel 1 exit /b 1
copy /y bin\NaturalReader.dll Plugin\System\Autorun\NaturalReader.dll
