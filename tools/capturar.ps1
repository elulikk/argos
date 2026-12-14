# Abre Argos, saca una captura solo de su ventana, comprueba la instancia única y cierra lo que abrió.
# Uso: tools\capturar.ps1 -Destino C:\carpeta\captura.png
param([Parameter(Mandatory)][string]$Destino, [int]$Espera = 5)
$ErrorActionPreference = 'Stop'
$exe = Join-Path (Split-Path $PSScriptRoot -Parent) 'target\release\argos.exe'
if (Get-Process argos -ErrorAction SilentlyContinue) { throw 'Argos ya está abierto y lo puede estar usando alguien: no se toca.' }

Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Ventana {
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
}
'@
[void][Ventana]::SetProcessDPIAware()
$argos = Start-Process $exe -PassThru
try {
  Start-Sleep -Seconds $Espera
  $argos.Refresh()
  if ($argos.HasExited) { throw "Argos se cerró solo (código $($argos.ExitCode))" }
  if ($argos.MainWindowHandle -eq [IntPtr]::Zero) { throw 'Argos no mostró ninguna ventana' }

  $r = New-Object Ventana+Rect
  [void][Ventana]::GetWindowRect($argos.MainWindowHandle, [ref]$r)
  $foto = New-Object Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
  $lienzo = [Drawing.Graphics]::FromImage($foto)
  $dc = $lienzo.GetHdc()
  [void][Ventana]::PrintWindow($argos.MainWindowHandle, $dc, 2)
  $lienzo.ReleaseHdc($dc); $lienzo.Dispose()
  $foto.Save($Destino); $foto.Dispose()

  $segunda = Start-Process $exe -PassThru
  if (-not $segunda.WaitForExit(5000)) { $segunda.Kill(); throw 'Se abrió una segunda copia de Argos' }
  "Ventana «$($argos.MainWindowTitle)» abierta, instancia única bien, captura en $Destino"
} finally {
  if (-not $argos.HasExited) {
    [void]$argos.CloseMainWindow()
    if (-not $argos.WaitForExit(5000)) { $argos.Kill() }
  }
}
