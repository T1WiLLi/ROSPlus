# Stage a signed dashboard-only release and verify SSH after activation.
param([string]$Target='adminpi@rustserver.local',
      [string]$Key="$HOME\.ssh\rsos_pi4",
      [string]$Binary="$PSScriptRoot\dist\rsp",
      [string]$Version,
      [switch]$StageOnly,
      [switch]$IncludeManage,
      [string]$OutFile)
$ErrorActionPreference='Stop'
if (!$Version) {
    $match=Select-String -Path "$PSScriptRoot\Cargo.toml" -Pattern '^version = "(\d+\.\d+\.\d+)"'
    $Version=$match.Matches[0].Groups[1].Value
}
$source=(Resolve-Path -LiteralPath $Binary).Path
$payload=[IO.File]::ReadAllBytes($source)
if ($payload.Length -lt 64 -or [BitConverter]::ToUInt16($payload,18) -ne 183) {throw 'ARM64 required'}
$dir=Join-Path $PSScriptRoot ('.rsp-'+[guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $dir
try {
    [IO.File]::WriteAllBytes((Join-Path $dir 'rsp'),$payload)
    if ($IncludeManage) { Copy-Item -LiteralPath "$PSScriptRoot\rsp-manage" -Destination $dir }
    & "$PSScriptRoot\send-system.ps1" -Directory $dir -Version $Version -Target $Target -Key $Key -Apply:(!$StageOnly) -OutFile $OutFile
} finally {
    Remove-Item -LiteralPath (Join-Path $dir 'rsp') -ErrorAction SilentlyContinue
    if ($IncludeManage) { Remove-Item -LiteralPath (Join-Path $dir 'rsp-manage') -ErrorAction SilentlyContinue }
    Remove-Item -LiteralPath $dir
}
