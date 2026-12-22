param([switch]$TestInstall)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$version = ((cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages[0].version -split '-')[0]
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Invalid MSI version' }
$tools = Join-Path $PWD 'target\wix'
$wix = Join-Path $tools 'wix.exe'
if (!(Test-Path $wix)) {
    dotnet tool install wix --version 4.0.6 --tool-path $tools
    if ($LASTEXITCODE) { throw 'WiX installation failed' }
}
& $wix extension add WixToolset.UI.wixext/4.0.6
if ($LASTEXITCODE) { throw 'WiX UI installation failed' }
$msi = Join-Path $PWD "target\release\AutoClickerPro-$version-x64.msi"
& $wix build installer\Product.wxs -arch x64 -ext WixToolset.UI.wixext -d "ProductVersion=$version" -out $msi
if ($LASTEXITCODE) { throw 'MSI build failed' }
Get-FileHash -LiteralPath $msi | Format-List
if (!$TestInstall) { return }
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Install tests require a disposable GitHub-hosted runner'
}

function Invoke-InstallerTest([string]$operation) {
    $log = Join-Path $PWD "target\msi-$operation.log"
    $process = Start-Process -FilePath msiexec.exe -ArgumentList "/$operation `"$msi`" /qn /norestart /L*v `"$log`"" -WindowStyle Hidden -Wait -PassThru
    if ($process.ExitCode -ne 0) {
        Get-Content $log -Tail 70
        throw "msiexec /$operation failed with $($process.ExitCode)"
    }
}
$installed = Join-Path $env:ProgramFiles 'AutoClicker Pro 2\AutoClickerPro.exe'
$desktop = Join-Path ([Environment]::GetFolderPath('CommonDesktopDirectory')) 'AutoClicker Pro 2.lnk'
$start = Join-Path ([Environment]::GetFolderPath('CommonPrograms')) 'AutoClicker Pro 2.lnk'
$paths = @($installed, $desktop, $start)
foreach ($path in $paths) { if (Test-Path $path) { throw "Already present: $path" } }
Invoke-InstallerTest 'i'
try {
    foreach ($path in $paths) {
        if (!(Test-Path -LiteralPath $path)) { throw "Missing: $path" }
        Write-Host "Verified $path"
    }
    if ((Get-FileHash $installed).Hash -ne (Get-FileHash 'target\release\AutoClickerPro.exe').Hash) {
        throw 'Installed executable mismatch'
    }
} finally {
    Invoke-InstallerTest 'x'
}
foreach ($path in $paths) { if (Test-Path $path) { throw "Left behind: $path" } }
Write-Host 'Verified uninstall'
