# Produce an offline, signed preflight only. Never apply or confirm it automatically.
param([Parameter(Mandatory)][string]$Key, [Parameter(Mandatory)][string]$OutFile)
$ErrorActionPreference='Stop'
$dir=Join-Path $PSScriptRoot ('.rsp-'+[guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $dir
try {
    $admin=[IO.File]::ReadAllText("$PSScriptRoot/rsp-admin")
    $step=[IO.File]::ReadAllText("$PSScriptRoot/migration/network-prep.sh")
    $marker='test "$#" = 1'
    if (!$admin.Contains($marker)) {throw 'Unknown dispatcher'}
    $text=$admin.Replace($marker,$step+[char]10+$marker)
    [IO.File]::WriteAllText("$dir/rsp-admin",$text.Replace("`r",''),[Text.UTF8Encoding]::new($false))
    & "$PSScriptRoot/send-system.ps1" -Directory $dir -Key $Key -Version '0.4.8' -OutFile $OutFile
} finally {
    Remove-Item -LiteralPath "$dir/rsp-admin" -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $dir
}
