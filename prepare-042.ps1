param([string]$Key="$HOME\.ssh\rsos_pi4")
$ErrorActionPreference='Stop'
$dir=Join-Path $PSScriptRoot 'dist\0.4.2'
$files=@('rsp','rsp-system','rsp-admin','rsp-manage','rsp-watch@.service','rsp-rescue.service','rsp-rescue.timer')
$lines=foreach($f in $files) {
    $path=Join-Path $dir $f
    if ($f -notin @('rsp','rsp-system')) {
        $body=[IO.File]::ReadAllText((Join-Path $PSScriptRoot $f)).Replace([string][char]13,'')
        [IO.File]::WriteAllText($path,$body,[Text.UTF8Encoding]::new($false))
    }
    (Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash.ToLowerInvariant()+'  '+$f
}
$manifest=Join-Path $dir 'SHA256SUMS'
if (Test-Path -LiteralPath "$manifest.sig") {throw 'Already signed'}
[IO.File]::WriteAllText($manifest,($lines -join [char]10)+[char]10,[Text.Encoding]::ASCII)
& ssh-keygen.exe -Y sign -f $Key -n rosplus-bootstrap-042 $manifest
if ($LASTEXITCODE) {throw 'Signing failed'}
