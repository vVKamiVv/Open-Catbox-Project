<#
.SYNOPSIS
  Builds the Android app (research/docs/android-port.md, steps 1, 5 and 6): android/build/OpenCatbox.apk, the
  launcher with the game inside.

.DESCRIPTION
  1. cargo-ndk builds the game, shin-android (libshin_android.so), for each ABI: arm64-v8a for phones, x86_64 for the
     emulator, into the launcher's Android project (launcher/gen/android/app/src/main/jniLibs), where GameActivity
     loads it.
  2. Tauri builds the launcher (its Rust library and the Gradle project in launcher/gen/android) into a release APK.
  3. apksigner signs it: with the project's release key when ANDROID_KEYSTORE (the keystore file) and
     ANDROID_KEYSTORE_PASSWORD are set (the release workflow, from GitHub secrets; ANDROID_KEY_ALIAS defaults to
     opencatbox), else with the Android debug key (~/.android/debug.keystore, made by keytool if missing).

  Needs the Android SDK (build-tools), the NDK, a JDK (on Windows, Android Studio's by default), the Rust targets
  aarch64-linux-android and x86_64-linux-android, cargo-ndk (`cargo install cargo-ndk`) and the Tauri CLI
  (`cargo install tauri-cli`). ANDROID_HOME defaults to %LOCALAPPDATA%/Android/Sdk on Windows (set it elsewhere), the NDK to the newest one in it.
  Runs in Windows PowerShell, and in PowerShell on Linux (the release workflow).

.EXAMPLE
  .\android\build-apk.ps1
  adb install -r android\build\OpenCatbox.apk
#>
param(
  [string[]] $Abi = @("arm64-v8a", "x86_64"),
  [string] $Profile = "dist"
)
$ErrorActionPreference = "Stop"
$onWindows = $env:OS -eq "Windows_NT"
# forward slashes: the paths go to native programs on Linux too
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path -replace '\\', '/'
$out = "$root/android/build"

if (-not $env:ANDROID_HOME) {
  if (-not $onWindows) { throw "Set ANDROID_HOME to the Android SDK folder (and JAVA_HOME to a JDK 17 or newer)." }
  $env:ANDROID_HOME = Join-Path $env:LOCALAPPDATA "Android/Sdk"
}
if (-not $env:ANDROID_NDK_HOME) {
  $env:ANDROID_NDK_HOME = (Get-ChildItem (Join-Path $env:ANDROID_HOME "ndk") -Directory | Sort-Object Name | Select-Object -Last 1).FullName
}
$env:NDK_HOME = $env:ANDROID_NDK_HOME
if (-not $env:JAVA_HOME -and $onWindows) { $env:JAVA_HOME = "C:/Program Files/Android/Android Studio/jbr" }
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
$project = "$root/launcher/gen/android"
$libs = "$project/app/src/main/jniLibs"
$targets = $Abi | ForEach-Object { "-t"; $_ }
# Tauri names the ABIs by their architecture
$names = @{ "arm64-v8a" = "aarch64"; "x86_64" = "x86_64" }
$tauriTargets = @($Abi | ForEach-Object { $names[$_] })
Push-Location $root
try {
  # a dependency is C++ (the sound output), so the NDK's C++ library goes with it
  Invoke-Native "Building the game" { cargo ndk @targets -P 28 --link-libcxx-shared -o $libs build -p shin-android --profile $Profile }
} finally { Pop-Location }
# the app's version is the launcher's (launcher/Cargo.toml): Tauri only reads it from its config on Android, and makes
# the version code from it (major * 1000000 + minor * 1000 + patch), so each release installs over the one before
$version = (Select-String -Path "$root/launcher/Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
$versionConfig = "$out/version.json"
Set-Content -Path $versionConfig -Value "{ `"version`": `"$version`" }" -Encoding ascii
Push-Location "$root/launcher"
try {
  Invoke-Native "Building the launcher" { cargo tauri android build --apk --ci --config $versionConfig --target @tauriTargets }
} finally { Pop-Location }

$unsigned = "$project/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk"
$apk = "$out/OpenCatbox.apk"
$apksigner = Join-Path $tools $(if ($onWindows) { "apksigner.bat" } else { "apksigner" })

if ($env:ANDROID_KEYSTORE -and $env:ANDROID_KEYSTORE_PASSWORD) {
  $alias = if ($env:ANDROID_KEY_ALIAS) { $env:ANDROID_KEY_ALIAS } else { "opencatbox" }
  # the password goes through the environment, never on the command line
  Invoke-Native "apksigner" { & $apksigner sign --ks $env:ANDROID_KEYSTORE --ks-pass env:ANDROID_KEYSTORE_PASSWORD --ks-key-alias $alias --out $apk $unsigned }
} else {
  $keystore = Join-Path $HOME ".android/debug.keystore"
  if (-not (Test-Path $keystore)) {
    # Android's standard debug key, with its public, well-known password
    Invoke-Native "keytool" { keytool -genkeypair -keystore $keystore -storepass android -keypass android -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug,O=Android,C=US" }
  }
  Invoke-Native "apksigner" { & $apksigner sign --ks $keystore --ks-pass pass:android --key-pass pass:android --ks-key-alias androiddebugkey --out $apk $unsigned }
}
Write-Output "Built $apk"
