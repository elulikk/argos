<#
.SYNOPSIS
  Saca de CHANGELOG.md las novedades de una versión, para el release de GitHub y el aviso «Actualizar Argos».
.EXAMPLE
  tools/notas-version.ps1 -Version 0.4.0
#>
param(
    [Parameter(Mandatory)] [string] $Version,
    [string] $Changelog = (Join-Path $PSScriptRoot '..\CHANGELOG.md')
)

$ErrorActionPreference = 'Stop'
$lineas = Get-Content -LiteralPath $Changelog -Encoding utf8
$dentro = $false
$notas = foreach ($linea in $lineas) {
    if ($linea -match '^## ') {
        if ($dentro) { break }
        $dentro = $linea -match ('^## \[' + [regex]::Escape($Version) + '\]')
        continue
    }
    if ($dentro) { $linea }
}
$texto = ($notas -join "`n").Trim()
if (-not $texto) {
    throw "CHANGELOG.md no tiene novedades para la versión $Version."
}
$texto
