<#
.SYNOPSIS
  Writes launcher/ui/THIRD-PARTY-NOTICES.txt: the licences of every crate the port builds with (cargo-about, set up in
  about.toml and about.hbs), of the fonts in the game and the launcher (shin/fonts, launcher/ui/fonts), and of the
  parts cargo-about can't see (the WebView2 loader, the Android app's Java and Kotlin libraries). The launcher's About
  screen shows it, and the sdu archives carry it. Run it after a dependency changes and commit the result.
  Needs cargo-about 0.9.3 (another version may lay the file out differently):
  cargo install cargo-about --version 0.9.3 --locked --features cli
#>
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$out = Join-Path $root "launcher\ui\THIRD-PARTY-NOTICES.txt"
$rule = "`n" + ("=" * 80) + "`n"

Get-Command cargo | Out-Null
Push-Location $root
try {
  # cargo-about logs on stderr, which Windows PowerShell would turn into errors
  $ErrorActionPreference = "Continue"
  cargo about generate --workspace --all-features about.hbs -o $out
  $ErrorActionPreference = "Stop"
  if ($LASTEXITCODE) { throw "cargo about failed (exit code $LASTEXITCODE)." }
} finally { Pop-Location }

$text = [IO.File]::ReadAllText($out)

# the fonts: Cinzel is in both folders, its licence listed once
$seen = @{}
foreach ($dir in "shin\fonts", "launcher\ui\fonts") {
  foreach ($font in Get-ChildItem (Join-Path $root $dir) -Filter "*-OFL.txt" | Sort-Object Name) {
    $name = $font.Name -replace '-OFL\.txt$', ''
    if ($seen[$name]) { continue }
    $seen[$name] = $true
    $text += $rule + "SIL Open Font License 1.1`nUsed by: the $name font`n`n" + [IO.File]::ReadAllText($font.FullName)
  }
}

# webview2-com-sys declares MIT, but the WebView2 loader it links into the Windows launcher is under the WebView2 SDK's
# licence
$text += $rule + @"
BSD 3-Clause License
Used by: the WebView2 loader (Microsoft WebView2 SDK, through webview2-com-sys)

Copyright (C) Microsoft Corporation. All rights reserved.

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the
following conditions are met:

* Redistributions of source code must retain the above copyright notice, this list of conditions and the following
  disclaimer.
* Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following
  disclaimer in the documentation and/or other materials provided with the distribution.
* The name of Microsoft Corporation, or the names of its contributors may not be used to endorse or promote products
  derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES,
INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY,
WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
"@

# the APK's Java and Kotlin libraries (launcher/gen/android/app/build.gradle.kts), all under the Apache License 2.0,
# whose text is above
$text += $rule + @"
Apache License 2.0 (text above)
Used by the Android app: AndroidX WebKit, AppCompat, Activity and Lifecycle by The Android Open Source Project;
Material Components for Android by Google; the Kotlin standard library by JetBrains s.r.o. and Kotlin contributors.
"@

[IO.File]::WriteAllText($out, $text.Replace("`r`n", "`n"), (New-Object Text.UTF8Encoding $false))
Write-Host "Wrote $out"
