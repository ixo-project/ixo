param(
    [string]$Version = "",
    [string]$BinPath = "",
    [string]$CefDir = "",
    [string]$OutDir = ""
)

$ErrorActionPreference = "Stop"
$RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path

if (-not $Version) {
    $CargoToml = Get-Content (Join-Path $RootDir "Cargo.toml") -Raw
    if ($CargoToml -match 'version\s*=\s*"([^"]+)"') {
        $Version = $Matches[1]
    } else {
        $Version = "1.0.0-beta"
    }
}
if (-not $BinPath) { $BinPath = Join-Path $RootDir "target\release\ixo.exe" }
if (-not $OutDir)  { $OutDir  = Join-Path $RootDir "dist\windows" }
$StageDir = Join-Path $OutDir "stage"

if (-not (Test-Path $BinPath)) {
    throw "[Error] Release binary not found at $BinPath"
}

if (-not $CefDir) {
    $SearchRoots = @()
    if ($env:CEF_PATH) { $SearchRoots += $env:CEF_PATH }
    $SearchRoots += (Join-Path $RootDir ".cef-sdk")
    $SearchRoots += (Join-Path $RootDir "target\release")
    $SearchRoots += (Join-Path $RootDir "target\release\build")
    if ($env:LOCALAPPDATA) { $SearchRoots += (Join-Path $env:LOCALAPPDATA "cef") }
    $SearchRoots += (Join-Path $env:USERPROFILE ".local\share\cef")
    foreach ($Root in $SearchRoots) {
        if (Test-Path $Root) {
            $Found = Get-ChildItem -Path $Root -Filter "libcef.dll" -Recurse -Depth 5 -ErrorAction SilentlyContinue | Select-Object -First 1
            if ($Found) {
                $CefDir = $Found.DirectoryName
                break
            }
        }
    }
}

if (-not $CefDir -or -not (Test-Path (Join-Path $CefDir "libcef.dll"))) {
    throw "[Error] Could not locate libcef.dll. Set CEF_PATH or pass -CefDir."
}

Write-Host "[Package] Ixo v$Version (Windows x64)"
Write-Host "[Package] Binary:  $BinPath"
Write-Host "[Package] CEF dir: $CefDir"

if (Test-Path $OutDir) { Remove-Item -Recurse -Force $OutDir }
New-Item -ItemType Directory -Force -Path $StageDir | Out-Null

# 1. Stage clean binary + icon + CEF runtime files ONLY
Copy-Item $BinPath (Join-Path $StageDir "ixo.exe")
$IconSrc = Join-Path $RootDir "assets\ixo.ico"
if (Test-Path $IconSrc) {
    Copy-Item $IconSrc (Join-Path $StageDir "ixo.ico")
}

$CefPatterns = @(
    "*.dll",
    "*.bin",
    "*.dat",
    "*.pak",
    "*.json"
)
foreach ($Pat in $CefPatterns) {
    Get-ChildItem -Path $CefDir -Filter $Pat -File -ErrorAction SilentlyContinue | ForEach-Object {
        if ($_.Name -ne "archive.json") {
            Copy-Item $_.FullName (Join-Path $StageDir $_.Name)
        }
    }
}
$LocalesSrc = Join-Path $CefDir "locales"
if (Test-Path $LocalesSrc) {
    Copy-Item -Recurse $LocalesSrc (Join-Path $StageDir "locales")
}

# CI only: prove the staged build starts Chromium and answers over the private DevTools pipe.
# A control run with the old loopback port tells a broken pipe apart from a runner that
# cannot start Chromium at all.
function Invoke-IxoSmoke([string]$Label, [bool]$UsePort) {
    Write-Host "[Smoke] $Label"
    $Out = Join-Path $env:RUNNER_TEMP "ixo-smoke-$($Label -replace '\W','')-out.txt"
    $Err = Join-Path $env:RUNNER_TEMP "ixo-smoke-$($Label -replace '\W','')-err.txt"
    if ($UsePort) { $env:IXO_CDP_PORT = "1" } else { Remove-Item Env:IXO_CDP_PORT -ErrorAction SilentlyContinue }
    $Proc = Start-Process -FilePath (Join-Path $StageDir "ixo.exe") -ArgumentList "--cdp-self-test" `
        -WorkingDirectory $StageDir -PassThru -RedirectStandardOutput $Out -RedirectStandardError $Err
    $null = $Proc.Handle
    $Finished = $Proc.WaitForExit(120000)
    if (-not $Finished) { Stop-Process -Id $Proc.Id -Force -ErrorAction SilentlyContinue }
    $Proc.WaitForExit()
    Remove-Item Env:IXO_CDP_PORT -ErrorAction SilentlyContinue
    Get-Content $Out, $Err -ErrorAction SilentlyContinue | Where-Object { $_ -notmatch "dbus" } | Select-Object -Last 60 | Out-Host
    return ($Finished -and $Proc.ExitCode -eq 0)
}
if ($env:IXO_CI_SMOKE -eq "1") {
    $ControlOk = Invoke-IxoSmoke "Control run (loopback port)" $true
    $PipeOk = Invoke-IxoSmoke "Private DevTools pipe" $false
    if (-not $PipeOk) {
        if ($ControlOk) { throw "[FATAL] Chromium starts with the port but not with the private pipe" }
        Write-Host "::warning::Chromium could not start on this runner at all; pipe not verified here"
    }
    # Download protection: scan the harmless EICAR test file with Microsoft Defender.
    Write-Host "[Smoke] Download scan with Microsoft Defender (EICAR test file)"
    $AvOut = Join-Path $env:RUNNER_TEMP "ixo-av-out.txt"
    $Av = Start-Process -FilePath (Join-Path $StageDir "ixo.exe") -ArgumentList "--av-self-test" `
        -WorkingDirectory $StageDir -PassThru -RedirectStandardOutput $AvOut
    $null = $Av.Handle
    if (-not $Av.WaitForExit(180000)) { Stop-Process -Id $Av.Id -Force -ErrorAction SilentlyContinue }
    Get-Content $AvOut -ErrorAction SilentlyContinue | Out-Host
    if ($Av.ExitCode -ne 0) { Write-Host "::warning::Microsoft Defender did not report the EICAR test file on this runner" }
}

# 2. Clean-room privacy audit: abort if ANY user/test data leaked into stage
$Forbidden = @(
    "ixo.db*", "config.toml", "history.json*", "bookmarks.json*",
    "bookmark_folders.json*", "passwords.*", "session.json",
    "site_prefs.json", "vault.key", "cef_profile", "downloads.json"
)
foreach ($Pat in $Forbidden) {
    $Leaked = Get-ChildItem -Path $StageDir -Filter $Pat -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($Leaked) {
        throw "[FATAL] Clean-room audit failed! User data found in bundle: $($Leaked.FullName)"
    }
}
Write-Host "[Audit] Clean-room privacy check passed (0 user profile/test files bundled)."

# Optional Authenticode signing. Windows shows "Unknown publisher" for any unsigned program;
# only a code-signing certificate issued to the publisher's name changes that. When the
# WINDOWS_SIGN_PFX_BASE64 / WINDOWS_SIGN_PASSWORD secrets are set, ixo.exe and the Setup .exe
# are signed and a missing signtool stops the build instead of shipping unsigned files.
function Find-SignTool {
    $Cmd = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if ($Cmd) { return $Cmd.Source }
    $Kits = Join-Path ${env:ProgramFiles(x86)} "Windows Kits\10\bin"
    if (Test-Path $Kits) {
        $Found = Get-ChildItem -Path $Kits -Filter signtool.exe -Recurse -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match '\\x64\\' } | Sort-Object FullName -Descending | Select-Object -First 1
        if ($Found) { return $Found.FullName }
    }
    return $null
}
function Invoke-Sign([string]$File) {
    $Tool = Find-SignTool
    if (-not $Tool) { throw "[Error] Signing secrets are set but signtool.exe was not found" }
    Write-Host "[Sign] Signing $File..."
    & $Tool sign /fd SHA256 /f $env:WINDOWS_SIGN_PFX /p $env:WINDOWS_SIGN_PASSWORD /tr http://timestamp.digicert.com /td SHA256 /d "Ixo Browser" $File
    if ($LASTEXITCODE -ne 0) { throw "[Error] signtool failed for $File" }
}
$DoSign = [bool]($env:WINDOWS_SIGN_PFX -and $env:WINDOWS_SIGN_PASSWORD)
if ($DoSign) {
    Invoke-Sign (Join-Path $StageDir "ixo.exe")
} else {
    Write-Host "[Sign] No code-signing certificate configured; Windows will show Unknown publisher."
}

# 3. Small in-app update files: per-file list plus a pack with only ixo.exe and its icon.
python (Join-Path $RootDir "scripts\make-update-pack.py") $StageDir $OutDir $Version "windows-x86_64" "ixo.exe" "ixo.ico"
if ($LASTEXITCODE -ne 0) { throw "[Error] make-update-pack.py failed with exit code $LASTEXITCODE" }

# 3b. Build portable .zip archive
$ZipPath = Join-Path $OutDir "ixo-$Version-windows-x86_64-portable.zip"
Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $ZipPath -Force
Write-Host "[OK] Built $ZipPath"

# 4. Build Inno Setup wizard installer (.exe) when ISCC is available
$IsccPath = $null
$IsccCmd = Get-Command iscc.exe -ErrorAction SilentlyContinue
if ($IsccCmd) {
    $IsccPath = $IsccCmd.Source
} else {
    $DefaultIscc = "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
    if (Test-Path $DefaultIscc) { $IsccPath = $DefaultIscc }
}
if ($IsccPath) {
    $IssPath = Join-Path $RootDir "packaging\windows\ixo.iss"
    $NumVersion = ($Version -split '-')[0]
    & $IsccPath "/DAppVersion=$Version" "/DAppNumVersion=$NumVersion" "/DStageDir=$StageDir" "/DOutDir=$OutDir" $IssPath
    if ($LASTEXITCODE -ne 0) {
        throw "[Error] Inno Setup (ISCC) failed with exit code $LASTEXITCODE"
    }
    $SetupExe = Join-Path $OutDir "Ixo-Setup-$Version-x64.exe"
    if ((Test-Path $SetupExe) -and $DoSign) {
        Invoke-Sign $SetupExe
    }
    Write-Host "[OK] Built $SetupExe"
} else {
    Write-Warning "[Skip] Inno Setup (ISCC.exe) not found; skipping Setup.exe wizard build."
}

Remove-Item -Recurse -Force $StageDir
Get-ChildItem $OutDir
