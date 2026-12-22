<#
.SYNOPSIS
  Builds a launcher release: OpenCatbox-Setup.exe, its updater signature, latest.json, sdu-extractor-windows-x64.zip
  (the modding tool), the portable zip for RecompLauncher and SHA-256 sums.

.DESCRIPTION
  OpenCatbox-Setup.exe is the launcher with shin.exe inside: run, it installs itself (see launcher/src/install/windows.rs).

  0. notices.ps1 rewrites launcher/ui/THIRD-PARTY-NOTICES.txt; if that changed it, the release stops until it is
     committed.
  1. shin.exe, then the launcher with the "installer" feature (which embeds that shin.exe), are built with the dist
     profile into target\installer, so normal builds are untouched. They carry their own C runtime (+crt-static), so a
     PC needs nothing installed first, and build paths are rewritten (--remap-path-prefix), so no folder or user name
     of this PC goes out with them: both binaries are searched for those and any hit stops the release.
  2. The Setup is signed for the updater with the key in -KeyDir (updater.key and updater.key.password). They are read
     into environment variables for the signing command only and never printed.
  3. make-latest-json.ps1 writes latest.json for the GitHub release v<version>; sdu.exe, built and checked as shin.exe,
     is zipped with LICENSE and THIRD-PARTY-NOTICES.txt as sdu-extractor-windows-x64.zip; then SHA256SUMS.txt lists
     the files, except latest.json, which release-unix.yml changes after publishing.
  4. OpenCatbox-<version>-windows-x64.zip is the same launcher as Open Catbox.exe with shin.exe and
     launcher/recomplauncher.json beside it: what RecompLauncher installs, as it runs no installers (see
     launcher/src/recomp.rs). Unzipped by hand, it is a portable copy.

  The version is the one in launcher/Cargo.toml; the notes are its "## v<version>" section of CHANGELOG.md.
  Upload OpenCatbox-Setup.exe, OpenCatbox-Setup.exe.sig, latest.json, sdu-extractor-windows-x64.zip,
  OpenCatbox-<version>-windows-x64.zip and SHA256SUMS.txt to the release v<version>.

.EXAMPLE
  .\launcher\scripts\release.ps1 -OutDir release
#>
param(
  [Parameter(Mandatory)] [string] $OutDir,
  [string] $NotesFile,
  [string] $KeyDir = (Join-Path $env:USERPROFILE ".open-catbox")
)
$ErrorActionPreference = "Stop"
# Windows PowerShell has no $PSScriptRoot yet in parameter defaults
$root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
if (-not $NotesFile) { $NotesFile = Join-Path $root "CHANGELOG.md" }

# cargo reports progress on stderr, which Windows PowerShell turns into errors when output is redirected
function Invoke-Native([string] $What, [scriptblock] $Block) {
  $eap = $ErrorActionPreference
  $ErrorActionPreference = "Continue"
  try { & $Block } finally { $ErrorActionPreference = $eap }
  if ($LASTEXITCODE) { throw "$What failed (exit code $LASTEXITCODE)." }
}

$manifest = [IO.File]::ReadAllText((Join-Path $root "launcher\Cargo.toml"))
$version = [regex]::Match($manifest, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
$key = Join-Path $KeyDir "updater.key"
$password = Join-Path $KeyDir "updater.key.password"
foreach ($f in $key, $password) { if (-not (Test-Path -LiteralPath $f)) { throw "The updater key is missing: $f" } }

# the licence texts the launcher shows and the sdu archives carry must match Cargo.lock
& (Join-Path $PSScriptRoot "notices.ps1")
# (status, not diff: an untracked or only staged file must stop it too)
$noticeFiles = "launcher/ui/THIRD-PARTY-NOTICES.txt", "launcher/scripts/notices.ps1", "about.toml", "about.hbs"
$dirty = Invoke-Native "Checking the notices" { git -C $root status --porcelain -- $noticeFiles }
if ($dirty) {
  throw "The third-party notices were out of date or are not committed: commit them, then run this again."
}

$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE ".cargo" }
$rustupHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE ".rustup" }
$targetDir = Join-Path $root "target\installer"
$built = Join-Path $targetDir "dist"

# CARGO_ENCODED_RUSTFLAGS (separated by 0x1F) keeps the spaces in this checkout's path
$flags = @(
  "-Ctarget-feature=+crt-static",
  "--remap-path-prefix=$root=open-catbox",
  "--remap-path-prefix=$cargoHome=cargo",
  "--remap-path-prefix=$rustupHome=rustup"
)
$saved = $env:CARGO_ENCODED_RUSTFLAGS
$savedC = $env:CFLAGS, $env:CXXFLAGS
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1F
# SDL's assertions (C, which the remapping above can't reach) would carry its sources' full paths; Visual Studio
# builds SDL's C files with its C++ flags too
$env:CFLAGS = $env:CXXFLAGS = "-DSDL_ASSERT_LEVEL=0"
try {
  Push-Location $root
  Invoke-Native "Building shin" { cargo build --profile dist --target-dir $targetDir -p shin }
  # on its own, so its dependencies' features cannot change shin.exe
  Invoke-Native "Building sdu" { cargo build --profile dist --target-dir $targetDir -p sdu }
  $env:OPEN_CATBOX_SHIN = Join-Path $built "shin.exe"
  Invoke-Native "Building the launcher" { cargo build --profile dist --target-dir $targetDir -p open-catbox-launcher --features installer }
} finally {
  Pop-Location
  $env:CARGO_ENCODED_RUSTFLAGS = $saved
  $env:CFLAGS, $env:CXXFLAGS = $savedC
  Remove-Item Env:OPEN_CATBOX_SHIN -ErrorAction SilentlyContinue
}

# nothing of this PC in what goes out: its user name or the checkout's path, as ASCII or UTF-16
$latin1 = [Text.Encoding]::GetEncoding(28591)
# the user name as written (ignoring case, short names hide in longer words), paths in any case
$needles = @(
  @($env:USERNAME, [StringComparison]::Ordinal),
  @($root, [StringComparison]::OrdinalIgnoreCase),
  @($root.Replace('\', '/'), [StringComparison]::OrdinalIgnoreCase)
)
foreach ($exe in (Join-Path $built "shin.exe"), (Join-Path $built "sdu.exe"), (Join-Path $built "open-catbox-launcher.exe")) {
  $text = $latin1.GetString([IO.File]::ReadAllBytes($exe))
  foreach ($needle in $needles) {
    $n = $needle[0]
    foreach ($form in $n, (($n.ToCharArray() | ForEach-Object { "$_`0" }) -join '')) {
      if ($text.IndexOf($form, $needle[1]) -ge 0) { throw "$exe holds '$n' (this PC's user name or path)." }
    }
  }
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$setup = Join-Path (Resolve-Path -LiteralPath $OutDir) "OpenCatbox-Setup.exe"
Copy-Item -LiteralPath (Join-Path $built "open-catbox-launcher.exe") -Destination $setup -Force

try {
  $env:TAURI_SIGNING_PRIVATE_KEY_PATH = $key
  $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [IO.File]::ReadAllText($password)
  Invoke-Native "Signing" { cargo tauri signer sign --app-version $version $setup | Out-Null }
} finally {
  Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY_PATH, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue
}

& (Join-Path $PSScriptRoot "make-latest-json.ps1") -Version $version -NotesFile $NotesFile -OutDir $OutDir

$sduFiles = (Join-Path $built "sdu.exe"), (Join-Path $root "LICENSE"), (Join-Path $root "launcher\ui\THIRD-PARTY-NOTICES.txt")
Compress-Archive -LiteralPath $sduFiles -DestinationPath (Join-Path $OutDir "sdu-extractor-windows-x64.zip") -Force

# RecompLauncher's download: the files at the top of the zip, as an installed copy has them
$portable = "OpenCatbox-$version-windows-x64.zip"
$stage = Join-Path $OutDir "portable"
New-Item -ItemType Directory -Force -Path $stage | Out-Null
Copy-Item -LiteralPath (Join-Path $built "open-catbox-launcher.exe") -Destination (Join-Path $stage "Open Catbox.exe") -Force
Copy-Item -LiteralPath (Join-Path $built "shin.exe"), (Join-Path $root "launcher\recomplauncher.json") -Destination $stage -Force
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath (Join-Path $OutDir $portable) -Force
Remove-Item -LiteralPath $stage -Recurse -Force

# without latest.json: release-unix.yml adds Linux and macOS to it once the release is published
$files = "OpenCatbox-Setup.exe", "OpenCatbox-Setup.exe.sig", "sdu-extractor-windows-x64.zip", $portable
$sums = $files | ForEach-Object { "$((Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $OutDir $_)).Hash.ToLower())  $_" }
[IO.File]::WriteAllText((Join-Path (Resolve-Path -LiteralPath $OutDir) "SHA256SUMS.txt"), ($sums -join "`n") + "`n", (New-Object Text.UTF8Encoding $false))
Write-Output "Release v$version in $OutDir`: $($files -join ', '), latest.json, SHA256SUMS.txt. Upload them to the GitHub release v$version."
