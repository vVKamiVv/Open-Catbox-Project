<#
.SYNOPSIS
  Builds the game as an Android APK (research/docs/android-port.md, step 1): android\build\OpenCatbox.apk.

.DESCRIPTION
  1. cargo-ndk builds shin-android (libshin_android.so) for each ABI: arm64-v8a for phones, x86_64 for the emulator.
  2. aapt2 makes the APK from AndroidManifest.xml (no resources or Java code: Android's NativeActivity runs the
     library), and the libraries are added under lib\<abi>\.
  3. zipalign, then apksigner signs it with the Android debug key (%USERPROFILE%\.android\debug.keystore, made by
     keytool if missing). A release key comes later (step 6).

  Needs the Android SDK (platform 35, build-tools), the NDK, the Rust targets aarch64-linux-android and
  x86_64-linux-android, and cargo-ndk (`cargo install cargo-ndk`). ANDROID_HOME defaults to
  %LOCALAPPDATA%\Android\Sdk, the NDK to the newest one in it.

.EXAMPLE
  .\android\build-apk.ps1
  adb install -r android\build\OpenCatbox.apk
#>
param(
  [string[]] $Abi = @("arm64-v8a", "x86_64"),
  [string] $Profile = "dist"
)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$out = Join-Path $PSScriptRoot "build"

if (-not $env:ANDROID_HOME) { $env:ANDROID_HOME = Join-Path $env:LOCALAPPDATA "Android\Sdk" }
if (-not $env:ANDROID_NDK_HOME) {
  $env:ANDROID_NDK_HOME = (Get-ChildItem (Join-Path $env:ANDROID_HOME "ndk") -Directory | Sort-Object Name | Select-Object -Last 1).FullName
}
$tools = (Get-ChildItem (Join-Path $env:ANDROID_HOME "build-tools") -Directory | Sort-Object Name | Select-Object -Last 1).FullName
$platform = Join-Path $env:ANDROID_HOME "platforms\android-35\android.jar"
if (-not (Test-Path $platform)) { throw "Android platform 35 is missing: $platform" }

# cargo reports progress on stderr, which Windows PowerShell turns into errors
function Invoke-Native([string] $What, [scriptblock] $Block) {
  $eap = $ErrorActionPreference
  $ErrorActionPreference = "Continue"
  try { & $Block } finally { $ErrorActionPreference = $eap }
  if ($LASTEXITCODE) { throw "$What failed (exit code $LASTEXITCODE)." }
}

New-Item -ItemType Directory -Force -Path $out | Out-Null
$libs = Join-Path $out "lib"
$targets = $Abi | ForEach-Object { "-t"; $_ }
Push-Location $root
try {
  # a dependency is C++ (the sound output), so the NDK's C++ library goes with it
  Invoke-Native "Building the game" { cargo ndk @targets -P 28 --link-libcxx-shared -o $libs build -p shin-android --profile $Profile }
} finally { Pop-Location }

$unsigned = Join-Path $out "unsigned.apk"
$aligned = Join-Path $out "aligned.apk"
$apk = Join-Path $out "OpenCatbox.apk"
Invoke-Native "aapt2" { & (Join-Path $tools "aapt2.exe") link -o $unsigned --manifest (Join-Path $PSScriptRoot "AndroidManifest.xml") -I $platform }

Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::Open($unsigned, "Update")
try {
  # (not $abi: PowerShell names ignore case, and that is the string[] parameter)
  foreach ($one in $Abi) {
    foreach ($so in Get-ChildItem (Join-Path $libs $one) -Filter *.so) {
      [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $so.FullName, "lib/$one/$($so.Name)") | Out-Null
    }
  }
} finally { $zip.Dispose() }

Invoke-Native "zipalign" { & (Join-Path $tools "zipalign.exe") -P 16 -f 4 $unsigned $aligned }

$keystore = Join-Path $env:USERPROFILE ".android\debug.keystore"
if (-not (Test-Path $keystore)) {
  # Android's standard debug key, with its public, well-known password
  Invoke-Native "keytool" { keytool -genkeypair -keystore $keystore -storepass android -keypass android -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug,O=Android,C=US" }
}
Invoke-Native "apksigner" { & (Join-Path $tools "apksigner.bat") sign --ks $keystore --ks-pass pass:android --key-pass pass:android --ks-key-alias androiddebugkey --out $apk $aligned }
Remove-Item $unsigned, $aligned
Write-Output "Built $apk"
