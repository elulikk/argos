<#
  Salida de emergencia de Argos: baja el instalador de la última versión publicada y lo abre.
  Sirve si Argos no abre y no puede actualizarse solo. Lo lanza ACTUALIZAR_ARGOS.bat.

  Solo baja desde los releases de github.com/elulikk/argos, por HTTPS, y pregunta antes de instalar.
  No verifica la firma de Argos como lo hace la app: para eso hace falta Argos andando.
#>
$ErrorActionPreference = 'Stop'
$repo = 'https://github.com/elulikk/argos/releases'

try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    Write-Host 'Buscando la última versión de Argos...'
    $ultima = Invoke-RestMethod -Uri "$repo/latest/download/latest.json" -UseBasicParsing
    $url = $ultima.platforms.'windows-x86_64'.url
    if (-not $url -or -not $url.StartsWith("$repo/download/")) {
        throw "La dirección del instalador no es de los releases de Argos: $url"
    }

    $destino = Join-Path $env:TEMP "Argos-$($ultima.version)-setup.exe"
    Write-Host "Bajando Argos $($ultima.version)..."
    Invoke-WebRequest -Uri $url -OutFile $destino -UseBasicParsing

    Write-Host ''
    $respuesta = Read-Host "¿Instalar Argos $($ultima.version) ahora? (s/n)"
    if ($respuesta -notmatch '^[sS]') {
        Write-Host "No se instaló nada. El instalador quedó en $destino"
        exit 0
    }
    Start-Process -FilePath $destino -Wait
    Write-Host 'Listo.'
}
catch {
    Write-Host ''
    Write-Host "No se pudo actualizar: $($_.Exception.Message)" -ForegroundColor Red
    Write-Host "Tu Argos quedó como estaba. También podés bajarlo a mano desde $repo"
    exit 1
}
