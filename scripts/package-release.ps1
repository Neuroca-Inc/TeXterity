$ErrorActionPreference = "Stop"
$Workspace = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $Workspace

$VersionOutput = @(& cargo xtask release-version)
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$VersionLines = @($VersionOutput | ForEach-Object { $_.ToString().Trim() } | Where-Object { $_ -ne "" })
if ($VersionLines.Count -ne 1) {
  throw "cargo xtask release-version must print exactly one non-empty line"
}
$Version = $VersionLines[0]
$PackageRoot = "target/package"
$Stage = "$PackageRoot/texterity-$Version"
if (Test-Path $Stage) { throw "Refusing to overwrite existing stage directory: $Stage" }

cargo xtask verify --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo build --release --locked --bin texterity
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$ManifestCommand = Get-Command mt.exe -ErrorAction SilentlyContinue
$ManifestToolPath = if ($ManifestCommand) { $ManifestCommand.Path } else { $null }
if (-not $ManifestToolPath) {
  $ManifestToolPath = Get-ChildItem -Path "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\mt.exe" -ErrorAction SilentlyContinue |
    Sort-Object FullName -Descending |
    Select-Object -First 1 -ExpandProperty FullName
}
if (-not $ManifestToolPath) {
  throw "Windows SDK mt.exe is required to embed the TeXterity application manifest"
}
& $ManifestToolPath -nologo -manifest "packaging/windows/texterity.manifest" '-outputresource:target/release/texterity.exe;#1'
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

New-Item -ItemType Directory -Force "$Stage/bin", "$Stage/share/docs" | Out-Null
Copy-Item "target/release/texterity.exe" "$Stage/bin/texterity.exe"
Copy-Item "README.md", "CHANGELOG.md", "LICENSE", "THIRD_PARTY_NOTICES.md" "$Stage/share/"
Copy-Item -Recurse "docs/*" "$Stage/share/docs/"
Copy-Item "assets/texterity.svg" "$Stage/share/texterity.svg"

$SmokeDirectory = Join-Path ([System.IO.Path]::GetTempPath()) ("texterity-smoke-" + [guid]::NewGuid())
New-Item -ItemType Directory $SmokeDirectory | Out-Null
try {
  $env:TEXTERITY_DATA_DIR = $SmokeDirectory
  & "$Stage/bin/texterity.exe" --self-check
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
  Remove-Item Env:TEXTERITY_DATA_DIR -ErrorAction SilentlyContinue
  Remove-Item -Recurse -Force $SmokeDirectory
}

$PortableArchive = "$PackageRoot/texterity-$Version-windows-x64.zip"
Compress-Archive -Path "$Stage/*" -DestinationPath $PortableArchive

if (-not (Get-Command wix -ErrorAction SilentlyContinue)) {
  throw "WiX 5 is required for the Windows installer: dotnet tool install --global wix --version 5.0.2"
}
$StageAbsolute = (Resolve-Path $Stage).Path
$Installer = "$PackageRoot/texterity-$Version-windows-x64.msi"
wix build "packaging/windows/TeXterity.wxs" -arch x64 -d "StageDir=$StageAbsolute" -d "ProductVersion=$Version" -o $Installer
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$Artifacts = @($PortableArchive, $Installer)
$ChecksumFile = "$PackageRoot/SHA256SUMS"
$ChecksumLines = foreach ($Artifact in $Artifacts) {
  $Length = (Get-Item $Artifact).Length
  if ($Length -gt 62914560) {
    throw "Release artifact exceeds the 60 MiB target: $Artifact ($Length bytes)"
  }
  $Hash = (Get-FileHash -Algorithm SHA256 $Artifact).Hash.ToLowerInvariant()
  "$Hash  $([System.IO.Path]::GetFileName($Artifact))"
}
$ChecksumLines | Set-Content -Encoding ascii $ChecksumFile
Write-Host "Release package(s) and SHA-256 checksums written under $PackageRoot"
