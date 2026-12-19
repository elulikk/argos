# Crea el acceso directo de Argos en el escritorio, apuntando al Argos instalado (el que se actualiza solo).
# Correrlo desde una terminal común: si se corre desde un programa empaquetado (MSIX), Windows le muestra una copia
# privada de AppData y el acceso directo terminaría abriendo esa copia, que nunca se actualiza.
$ErrorActionPreference = 'Stop'
$raiz = Split-Path $PSScriptRoot -Parent
$exe = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Argos\argos.exe'
if ($exe -match '\\Packages\\') { throw "Esta terminal ve una copia privada de AppData ($exe). Correlo desde una terminal común." }
if (-not (Test-Path $exe)) { throw 'Argos no está instalado: bajá el instalador del último release en GitHub.' }

$acceso = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath('Desktop')) 'Argos.lnk'))
$acceso.TargetPath = $exe
$acceso.WorkingDirectory = Split-Path $exe
$acceso.IconLocation = "$exe,0"
$acceso.Description = 'Argos, de Tiniebla Studio'
$acceso.Save()
"Listo: $($acceso.FullName) -> $exe (versión $((Get-Item $exe).VersionInfo.ProductVersion))"
