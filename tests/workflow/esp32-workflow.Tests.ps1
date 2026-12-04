# Hardware-free tests. Functions in this test shadow every device operation.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repo = Split-Path (Split-Path $PSScriptRoot)
$testState = @{}
$workflow = Join-Path $repo 'scripts/pinora-esp32.ps1'
$fixture = Join-Path $repo 'test/build/polish-workflow/fixture with spaces'
$elf = Join-Path $fixture 'Firmware_Templates'
$bootloader = Join-Path $fixture 'build/bootloader/bootloader.bin'
$partition = Join-Path $fixture 'build/partition_table/partition-table.bin'
foreach ($file in @($elf, $bootloader, $partition)) {
    [void][System.IO.Directory]::CreateDirectory((Split-Path $file))
    [System.IO.File]::WriteAllText($file, 'fixture')
}

function ldproxy {}
function rustup {
    $global:LASTEXITCODE = 0
    if ($args[1] -eq 'stable') { 'host: x86_64-pc-windows-msvc' } else { 'cargo ESP test stub' }
}
function Get-PnpDevice {
    ++$testState.discoveries
    if ($testState.replacement -and $testState.discoveries -gt 1) {
        $testState.replacement
    } else {
        $testState.devices
    }
}
function cargo {
    $global:LASTEXITCODE = 0
    $testState.trace.Add('firmware-build')
    if ($args -notcontains '--locked' -or $args -notcontains '--release' -or
        (Split-Path $PWD.Path -Leaf) -ne 'Firmware_Templates') { throw 'Wrong firmware invocation' }
    if ($testState.failure -eq 'firmware') {
        $global:LASTEXITCODE = 19
        return
    }
    @{
        reason = 'compiler-artifact'
        executable = $elf
        target = @{ name = 'Firmware_Templates' }
    } | ConvertTo-Json -Depth 3 -Compress
    if ($testState.failure -ne 'missing-artifacts') {
        @{
            reason = 'build-script-executed'
            package_id = 'git+https://example.invalid/esp-idf-sys#esp-idf-sys@0.37.2'
            out_dir = $fixture
        } | ConvertTo-Json -Compress
    }
}
function espflash {
    $global:LASTEXITCODE = 0
    if ($args[0] -eq '--version') {
        if ($testState.failure -eq 'preflight') { $global:LASTEXITCODE = 8 }
        'espflash 4.6.0 test stub'
        return
    }
    if ($args[0] -ne 'flash' -or (Split-Path $PWD.Path -Leaf) -ne 'Firmware_Templates' -or
        $args[-1] -ne $elf -or $args[[array]::IndexOf($args, '--bootloader') + 1] -ne $bootloader -or
        $args[[array]::IndexOf($args, '--partition-table') + 1] -ne $partition -or
        $args[[array]::IndexOf($args, '--chip') + 1] -ne 'esp32' -or $args -notcontains '--non-interactive') {
        throw 'Wrong flash invocation'
    }
    $mode = if ($args -contains '--monitor') { 'monitor' } else { 'no-monitor' }
    $selectedPort = $args[[array]::IndexOf($args, '--port') + 1]
    $testState.trace.Add("flash $selectedPort $mode")
    if ($testState.failure -eq 'flash') { $global:LASTEXITCODE = 20 }
}
function just {
    $testState.trace.Add($args -join ' ')
    $global:LASTEXITCODE = if ($args[0] -eq $testState.failure) { 21 } else { 0 }
}

function Test-Workflow($Name, $Arguments, $Inventory, $ExpectedTrace, $Failure = '', $ExpectedError = '', $Replacement = $null) {
    $testState.trace = [System.Collections.Generic.List[string]]::new()
    $testState.devices = $Inventory
    $testState.failure = $Failure
    $testState.replacement = $Replacement
    $testState.discoveries = 0
    $failureMessage = ''
    try { & $workflow @Arguments } catch { $failureMessage = $_.Exception.Message }
    if (($ExpectedError -and $failureMessage -notlike "*$ExpectedError*") -or
        (-not $ExpectedError -and $failureMessage)) {
        throw "$Name returned an unexpected error [$failureMessage]."
    }
    if (($testState.trace -join '|') -ne ($ExpectedTrace -join '|')) {
        throw "$Name produced the wrong command sequence [$($testState.trace -join ', ')]."
    }
    Write-Host "PASS $Name"
}

$known = [pscustomobject]@{ InstanceId = 'USB\VID_303A&PID_1001\01'; FriendlyName = 'ESP32 (COM3)'; Status = 'OK' }
$generic = [pscustomobject]@{ InstanceId = 'USB\VID_10C4&PID_EA60\01'; FriendlyName = 'CP210x bridge (COM5)'; Status = 'OK' }
$bluetooth = [pscustomobject]@{ InstanceId = 'BTHENUM\SerialPort'; FriendlyName = 'Bluetooth (COM7)'; Status = 'OK' }
$replacement = [pscustomobject]@{ InstanceId = 'USB\VID_10C4&PID_EA60\02'; FriendlyName = 'CP210x bridge (COM3)'; Status = 'OK' }
$build = @{ Action = 'BuildAll' }
Test-Workflow 'doctor without discovery' @{ Action = 'Doctor' } @() @()
if ($testState.discoveries -ne 0) { throw 'Default doctor enumerated devices.' }
Test-Workflow 'unique identified USB' $build @($known, $bluetooth) @('firmware-build', 'flash COM3 no-monitor', 'build-ui dev', 'run-ui dev')
Test-Workflow 'explicit generic port and release profile' @{ Action = 'BuildAll'; Port = 'com5'; Profile = 'release' } @($known, $generic) @('firmware-build', 'flash COM5 no-monitor', 'build-ui release', 'run-ui release')
Test-Workflow 'standalone flash retains monitor' @{ Action = 'Flash'; Port = 'COM3' } @($known) @('firmware-build', 'flash COM3 monitor')
Test-Workflow 'standalone flash can release the port' @{ Action = 'Flash'; Port = 'COM3'; Mode = 'no-monitor' } @($known) @('firmware-build', 'flash COM3 no-monitor')
Test-Workflow 'no available USB port' $build @($bluetooth) @() '' 'No USB serial port'
Test-Workflow 'generic bridge needs explicit port' $build @($generic) @() '' 'explicit port'
Test-Workflow 'multiple USB ports' $build @($known, $generic) @() '' 'explicit port'
Test-Workflow 'explicit Bluetooth port is refused' @{ Action = 'Flash'; Port = 'COM7' } @($bluetooth) @() '' 'does not identify'
Test-Workflow 'invalid port argument is refused' @{ Action = 'Flash'; Port = 'COM0' } @($known) @() '' 'positive number'
Test-Workflow 'reused COM number is refused' $build @($known) @('firmware-build') '' 'changed or disappeared' $replacement
Test-Workflow 'preflight failure stops workflow' $build @($known) @() 'preflight' 'espflash is installed but could not run'
Test-Workflow 'firmware failure stops workflow' $build @($known) @('firmware-build') 'firmware' 'Firmware build failed'
Test-Workflow 'missing artifacts stop workflow' $build @($known) @('firmware-build') 'missing-artifacts' 'did not produce'
Test-Workflow 'flash failure stops workflow' $build @($known) @('firmware-build', 'flash COM3 no-monitor') 'flash' 'espflash returned'
Test-Workflow 'native build failure prevents launch' $build @($known) @('firmware-build', 'flash COM3 no-monitor', 'build-ui dev') 'build-ui' 'native UI build failed'
Test-Workflow 'launch failure reports flashed firmware and built UI' $build @($known) @('firmware-build', 'flash COM3 no-monitor', 'build-ui dev', 'run-ui dev') 'run-ui' 'app returned exit'

# The last mock deliberately set a failing native exit code. The assertions passed.
exit 0
