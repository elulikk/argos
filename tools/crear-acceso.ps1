# Crea el acceso directo de Argos en el escritorio, apuntando al ejecutable compilado en esta carpeta.
$ErrorActionPreference = 'Stop'
$raiz = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $raiz 'target\release\argos.exe'
if (-not (Test-Path $exe)) { throw 'Falta compilar: en la carpeta app, correr «npm run tauri build -- --no-bundle».' }

$acceso = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath('Desktop')) 'Argos.lnk'))
$acceso.TargetPath = $exe
$acceso.WorkingDirectory = Split-Path $exe
$acceso.IconLocation = (Join-Path $raiz 'app\src-tauri\icons\icon.ico') + ',0'
$acceso.Description = 'Argos, de Tiniebla Studio'
$acceso.Save()
"Listo: $($acceso.FullName)"
