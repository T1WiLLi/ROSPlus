# Sign a versioned release. By default, only stage it on the Pi.
param(
    [Parameter(Mandatory)][string]$Directory,
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
    [string]$Target='adminpi@rustserver.local',
    [string]$Key="$HOME\.ssh\rsos_pi4",
    [string]$Kernel='',
    [string[]]$Packages=@(),
    [string]$OutFile,
    [switch]$Apply
)
$ErrorActionPreference='Stop'
if ($Target -notmatch '^[a-z][a-z0-9-]*@[a-zA-Z0-9][a-zA-Z0-9.-]*$') {throw 'Invalid target'}
$root=(Resolve-Path -LiteralPath $Directory).Path.TrimEnd('\')
$keyPath=(Resolve-Path -LiteralPath $Key).Path
$files=@(Get-ChildItem -LiteralPath $root -File -Recurse -Force | Sort-Object @{Expression={if($_.FullName -ceq (Join-Path $root 'rsp')){0}else{1}}},FullName)
if (!$files.Count -or $files.Count -gt 2048) {throw 'File count'}
$entries=@(foreach($file in $files) {
    $name=$file.FullName.Substring($root.Length+1).Replace('\','/')
    if ($name -cnotmatch '^(rsp|rsp-admin|rsp-manage|rsp-watch@\.service|rsp-app-[A-Za-z0-9_.+-]+\.service|config/[a-zA-Z0-9_.+-]+|Image|board\.dtb|modules/[a-zA-Z0-9_./+-]+)$' -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) {throw "Unexpected release file $name"}
    @{name=$name; size=$file.Length}
})
$manifest=@{version=$Version;kernel=$Kernel;packages=@($Packages);files=$entries} | ConvertTo-Json -Depth 5 -Compress
$copy=Join-Path $PSScriptRoot ('.rsp-'+[guid]::NewGuid().ToString('N'))
try {
    $stream=[IO.File]::Open($copy,[IO.FileMode]::CreateNew)
    try {
        $json=[Text.Encoding]::UTF8.GetBytes($manifest+[char]10)
        $stream.Write($json,0,$json.Length)
        foreach($file in $files) {
            $source=$file.OpenRead()
            try {$source.CopyTo($stream)} finally {$source.Dispose()}
        }
        if ($stream.Length+4096 -gt 134217728) {throw 'Max 128 MiB'}
    } finally {$stream.Dispose()}
    & ssh-keygen.exe -Y sign -f $keyPath -n rosplus-system-v1 $copy
    if ($LASTEXITCODE) {throw 'Signing failed'}
    $header=New-Object byte[] 4096
    [IO.File]::ReadAllBytes("$copy.sig").CopyTo($header,0)
    if ($OutFile) {
        $stream=[IO.File]::Open($OutFile,[IO.FileMode]::CreateNew)
    } else {
        $process=New-Object Diagnostics.Process
        $process.StartInfo.FileName='ssh.exe'
        $process.StartInfo.Arguments='-T -o StrictHostKeyChecking=yes -o BatchMode=yes -i "'+$keyPath+'" '+$Target+' rsp update --stage'
        $process.StartInfo.UseShellExecute=$false
        $process.StartInfo.RedirectStandardInput=$true
        [void]$process.Start()
        $stream=$process.StandardInput.BaseStream
    }
    try {
        $stream.Write($header,0,$header.Length)
        $source=[IO.File]::OpenRead($copy)
        try {$source.CopyTo($stream)} finally {$source.Dispose()}
    } finally {$stream.Dispose()}
    if ($OutFile) {return}
    $process.WaitForExit()
    if ($process.ExitCode) {throw 'Release rejected'}
    if ($Apply) {
        $conn=@('-T','-o','BatchMode=yes','-o','StrictHostKeyChecking=yes','-i',$keyPath,$Target)
        & ssh.exe @conn rsp update
        if ($LASTEXITCODE) {throw 'Update failed'}
        if ($Kernel) {Write-Host 'Use rsp update --boot and rsp confirm after reconnecting.';return}
        $status=& ssh.exe @conn rsp status --json
        if ($LASTEXITCODE -or !($status | ConvertFrom-Json).version) {throw 'SSH check failed. Pending automatic recovery.'}
        if (($entries.name -contains 'rsp') -and ($status | ConvertFrom-Json).version -ne $Version) {throw 'Unexpected rsp version. Pending automatic recovery.'}
        & ssh.exe @conn rsp confirm
        if ($LASTEXITCODE) {throw 'Confirmation failed'}
    }
} finally {
    foreach ($f in @($copy,"$copy.sig")) {if (Test-Path -LiteralPath $f) {Remove-Item -LiteralPath $f}}
}
