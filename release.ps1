# Baut die Release-Exe und veroeffentlicht sie als GitHub-Release (Tag = v<Version aus Cargo.toml>).
# Braucht $env:GITHUB_TOKEN mit Recht "repo".
$ErrorActionPreference = "Stop"
$repo = "FallenGME/rgb-studio"
$ver = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"(.+)"').Matches[0].Groups[1].Value
$tag = "v$ver"
cargo build --release
$exe = "target\release\rgb-studio.exe"
$iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "C:\Program Files (x86)\Inno Setup 6\ISCC.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw "Inno Setup 6 nicht gefunden (winget install JRSoftware.InnoSetup)" }
& $iscc "/DAppVersion=$ver" installer\rgb-studio.iss | Out-Null
if ($LASTEXITCODE -ne 0) { throw "Installer-Build fehlgeschlagen" }
$setup = "target\installer\RGB-Studio-Setup-$ver.exe"
$sum = (Get-FileHash $exe -Algorithm SHA256).Hash.ToLower()
Set-Content -NoNewline -Path "target\release\rgb-studio.exe.sha256" -Value "$sum  rgb-studio.exe"
$h = @{ Authorization = "Bearer $env:GITHUB_TOKEN"; "User-Agent" = "rgb-studio-release"; Accept = "application/vnd.github+json" }
$rel = Invoke-RestMethod -Method Post -Uri "https://api.github.com/repos/$repo/releases" -Headers $h `
  -Body (@{ tag_name = $tag; name = "RGB Studio $tag"; generate_release_notes = $true } | ConvertTo-Json)
foreach ($f in @($exe, "target\release\rgb-studio.exe.sha256", $setup)) {
  $name = Split-Path $f -Leaf
  Invoke-RestMethod -Method Post -Headers $h -ContentType "application/octet-stream" -InFile $f `
    -Uri ("https://uploads.github.com/repos/$repo/releases/$($rel.id)/assets?name=$name") | Out-Null
}
Write-Host "Release $tag veroeffentlicht: $($rel.html_url)"
