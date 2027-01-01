# Publish only a clean, tested build of main. The signing key stays on this PC.
param([string]$Key="$HOME\.ssh\rsos_pi4")
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$repo='T1WiLLi/ROSPlus'
if ((gh api user --jq .id) -ne '48188781') {throw 'Owner required'}
$sha=git rev-parse HEAD
if (!$sha -or $sha -ne (gh api "repos/$repo/commits/main" --jq .sha) -or (git status --porcelain)) {throw 'Clean main required'}
$version=(Select-String -Path Cargo.toml -Pattern '^version = "(\d+\.\d+\.\d+)"').Matches[0].Groups[1].Value
$tag="v$version"
$dir=Join-Path $PSScriptRoot "dist\$tag"
if (!(Test-Path "$dir\ROSPlus.img.xz")) {throw 'Build the compressed image first'}
Copy-Item rsos.example.toml $dir
[IO.File]::WriteAllText("$dir\COMMIT",$sha+[char]10,[Text.Encoding]::ASCII)
if ($version -in @('0.5.0','0.6.0')) {
    & .\package-network.ps1 -Directory $dir -Version $version -Key $Key
} elseif ($version -in @('0.6.1','0.6.3','0.7.0','0.7.1','0.7.2')) {
    $patch=Join-Path $dir 'payload'
    if (Test-Path -LiteralPath $patch) {throw 'Unexpected payload directory'}
    try {
        $null=New-Item -ItemType Directory -Path $patch
        Copy-Item -LiteralPath "$dir/rsp","$PSScriptRoot/rsp-manage" -Destination $patch
        Copy-Item -LiteralPath "$PSScriptRoot/network" -Destination "$patch/config" -Recurse
        & .\send-system.ps1 -Directory $patch -Version $version -Key $Key -OutFile "$dir/ROSPlus.rsp"
    } finally {
        if ((Resolve-Path -LiteralPath $patch).Path -eq (Join-Path $dir 'payload')) {Remove-Item -LiteralPath $patch -Recurse -Force}
    }
} else {
    & .\update-rsp.ps1 -IncludeManage -Key $Key -Binary "$dir\rsp" -Version $version -OutFile "$dir\ROSPlus.rsp"
}
$names=@('ROSPlus.img.xz','ROSPlus.rsp','rsos.example.toml','COMMIT')
$lines=foreach($f in $names){(Get-FileHash -LiteralPath "$dir\$f").Hash.ToLowerInvariant()+'  '+$f}
[IO.File]::WriteAllText("$dir\SHA256SUMS",($lines -join [char]10)+[char]10,[Text.Encoding]::ASCII)
& ssh-keygen.exe -Y sign -f $Key -n rosplus-public-v1 "$dir\SHA256SUMS"
if($LASTEXITCODE){throw 'Signing failed'}
$assets=@(($names+@('SHA256SUMS','SHA256SUMS.sig')) | ForEach-Object {"$dir\$_"})
gh release create $tag @assets --repo $repo --draft --target $sha --title "ROSPlus $tag" --notes-file "changelog/$tag.md"
if($LASTEXITCODE){throw 'Draft failed'}
gh workflow run release.yml --repo $repo --ref main -f "tag=$tag"
if($LASTEXITCODE){throw 'Dispatch failed'}
