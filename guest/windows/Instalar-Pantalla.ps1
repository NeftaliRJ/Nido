# Ejecutar con Windows PowerShell en la sesión de la persona que usará Nido.
$ErrorActionPreference = 'Stop'
$destino = Join-Path $env:LOCALAPPDATA 'Nido'
$archivo = Join-Path $destino 'PantallaNido.exe'
$temporal = Join-Path $destino ("Pantalla-{0}.exe" -f [guid]::NewGuid())
New-Item -ItemType Directory -Force -Path $destino | Out-Null
try {
    Add-Type -Path (Join-Path $PSScriptRoot 'PantallaNido.cs') -OutputType WindowsApplication -OutputAssembly $temporal
    Get-Process -Name PantallaNido -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $archivo } | Stop-Process
    Move-Item -Force $temporal $archivo
    New-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name NidoPantalla -Value ('"{0}"' -f $archivo) -PropertyType String -Force | Out-Null
    Start-Process -FilePath $archivo
} finally {
    if (Test-Path $temporal) { Remove-Item $temporal }
}
