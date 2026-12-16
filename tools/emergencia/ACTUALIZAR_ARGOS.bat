@echo off
rem Salida de emergencia de Argos (Tiniebla Studio): si Argos no abre, baja e instala la ultima version.
title Actualizar Argos
echo Argos - Tiniebla Studio - San Martin de los Andes, Argentina
echo Salida de emergencia: baja el instalador de la ultima version y lo abre.
echo.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0actualizar-argos.ps1"
echo.
pause
