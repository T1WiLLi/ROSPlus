# Assemble only files accepted by the existing signed system updater.
param([Parameter(Mandatory)][string]$Directory,
      [Parameter(Mandatory)][string]$Version,
      [Parameter(Mandatory)][string]$Key)
$ErrorActionPreference='Stop'
$dir=(Resolve-Path -LiteralPath $Directory).Path
$kernel=(Get-Content -Raw -LiteralPath "$dir/kernel-release").Trim()
$expected=@{'0.5.0'='rsp050'; '0.6.0'='rsp060'}[$Version]
if(!$expected -or $kernel -notmatch '^[a-zA-Z0-9.+_-]+$' -or !$kernel.EndsWith("-$expected")){throw 'Unexpected trial kernel'}
foreach($f in 'rsp','kernel/Image','kernel/board.dtb','kernel/modules/modules.dep'){
    if(!(Test-Path -LiteralPath "$dir/$f" -PathType Leaf)){throw "Missing $f"}
}
$staging=Join-Path $PSScriptRoot ('.rsp-'+[guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $staging
try {
    Copy-Item -LiteralPath "$dir/rsp","$dir/kernel/Image","$dir/kernel/board.dtb","$PSScriptRoot/rsp-manage" -Destination $staging
    Copy-Item -LiteralPath "$dir/kernel/modules" -Destination $staging -Recurse
    Copy-Item -LiteralPath "$PSScriptRoot/network" -Destination "$staging/config" -Recurse
    & "$PSScriptRoot/send-system.ps1" -Directory $staging -Version $Version -Key $Key -Kernel $kernel -Packages @('ufw','nftables','dnsmasq-base','wireguard-tools') -OutFile "$dir/ROSPlus.rsp"
} finally {
    $resolved=(Resolve-Path -LiteralPath $staging).Path
    if ((Split-Path $resolved -Parent) -ne $PSScriptRoot -or (Split-Path $resolved -Leaf) -notmatch '^\.rsp-[a-f0-9]{32}$') {throw 'Invalid temporary directory'}
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
