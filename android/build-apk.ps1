<#
.SYNOPSIS
  Builds the Android app (research/docs/android-port.md, steps 1 and 5): android\build\OpenCatbox.apk, the launcher
  with the game inside.

.DESCRIPTION
  1. cargo-ndk builds the game, shin-android (libshin_android.so), for each ABI: arm64-v8a for phones, x86_64 for the
     emulator, into the launcher's Android project (launcher\gen\android\app\src\main\jniLibs), where GameActivity
     loads it.
  2. Tauri builds the launcher (its Rust library and the Gradle project in launcher\gen\android) into a release APK.
  3. apksigner signs it with the Android debug key (%USERPROFILE%\.android\debug.keystore, made by keytool if
     missing). A release key comes later (step 6).

  Needs the Android SDK (build-tools), the NDK, Android Studio's JDK (or JAVA_HOME), the Rust targets
  aarch64-linux-android and x86_64-linux-android, cargo-ndk (`cargo install cargo-ndk`) and the Tauri CLI
  (`cargo install tauri-cli`). ANDROID_HOME defaults to %LOCALAPPDATA%\Android\Sdk, the NDK to the newest one in it.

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
$env:NDK_HOME = $env:ANDROID_NDK_HOME
if (-not $env:JAVA_HOME) { $env:JAVA_HOME = "C:\Program Files\Android\Android Studio\jbr" }
# Gradle's daemon would outlive the build and keep its output open
$env:GRADLE_OPTS = "-Dorg.gradle.daemon=false"
$tools = (Get-ChildItem (Join-Path $env:ANDROID_HOME "build-tools") -Directory | Sort-Object Name | Select-Object -Last 1).FullName

# cargo reports progress on stderr, which Windows PowerShell turns into errors
function Invoke-Native([string] $What, [scriptblock] $Block) {
  $eap = $ErrorActionPreference
  $ErrorActionPreference = "Continue"
  try { & $Block } finally { $ErrorActionPreference = $eap }
  if ($LASTEXITCODE) { throw "$What failed (exit code $LASTEXITCODE)." }
}

New-Item -ItemType Directory -Force -Path $out | Out-Null
$project = Join-Path $root "launcher\gen\android"
$libs = Join-Path $project "app\src\main\jniLibs"
$targets = $Abi | ForEach-Object { "-t"; $_ }
# Tauri names the ABIs by their architecture
$names = @{ "arm64-v8a" = "aarch64"; "x86_64" = "x86_64" }
$tauriTargets = @($Abi | ForEach-Object { $names[$_] })
Push-Location $root
try {
  # a dependency is C++ (the sound output), so the NDK's C++ library goes with it
  Invoke-Native "Building the game" { cargo ndk @targets -P 28 --link-libcxx-shared -o $libs build -p shin-android --profile $Profile }
} finally { Pop-Location }
Push-Location (Join-Path $root "launcher")
try {
  Invoke-Native "Building the launcher" { cargo tauri android build --apk --ci --target @tauriTargets }
} finally { Pop-Location }

$unsigned = Join-Path $project "app\build\outputs\apk\universal\release\app-universal-release-unsigned.apk"
$apk = Join-Path $out "OpenCatbox.apk"

$keystore = Join-Path $env:USERPROFILE ".android\debug.keystore"
if (-not (Test-Path $keystore)) {
  # Android's standard debug key, with its public, well-known password
  Invoke-Native "keytool" { keytool -genkeypair -keystore $keystore -storepass android -keypass android -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug,O=Android,C=US" }
}
Invoke-Native "apksigner" { & (Join-Path $tools "apksigner.bat") sign --ks $keystore --ks-pass pass:android --key-pass pass:android --ks-key-alias androiddebugkey --out $apk $unsigned }
Write-Output "Built $apk"
