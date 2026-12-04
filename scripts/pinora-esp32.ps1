[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidateSet('Doctor', 'BuildAll', 'Flash')]
    [string]$Action,
    [string]$Port,
    [ValidateSet('dev', 'release')]
    [string]$Profile = 'dev',
    [ValidateSet('monitor', 'no-monitor')]
    [string]$Mode = 'monitor',
    [ValidateSet('', 'ports')]
    [string]$Discover = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

function Assert-Command($Name, $Hint) {
    if (-not (Get-Command $Name -ErrorAction SilentlyContinue)) {
        throw "$Name is missing. $Hint"
    }
}

function Assert-NativeTools {
    Assert-Command just 'Install just and put it on PATH.'
    Assert-Command rustup 'Install the stable Windows MSVC Rust toolchain through rustup.'
    if (-not (Test-Path -LiteralPath 'UI_GPUI/Cargo.toml' -PathType Leaf)) {
        throw 'UI_GPUI/Cargo.toml is missing.'
    }
    $rust = rustup run stable rustc -vV
    if ($LASTEXITCODE -ne 0 -or $rust -notcontains 'host: x86_64-pc-windows-msvc') {
        throw 'The stable x86_64-pc-windows-msvc Rust toolchain is required.'
    }
    $installer = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio/Installer/vswhere.exe'
    if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) {
        throw 'Visual Studio Build Tools with Desktop development with C++ are required.'
    }
    $vcPath = & $installer -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if ($LASTEXITCODE -ne 0 -or -not $vcPath) {
        throw 'Install the Visual Studio C++ x64 build tools.'
    }
    if ($Profile -eq 'release') {
        $sdkKey = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Microsoft SDKs\Windows\v10.0'
        $sdk = Get-ItemPropertyValue -LiteralPath $sdkKey -Name InstallationFolder -ErrorAction SilentlyContinue
        $hasSdkCompiler = $sdk -and (Get-ChildItem (Join-Path $sdk 'bin/*/x64/fxc.exe') -File -ErrorAction SilentlyContinue)
        $hasExplicitCompiler = $env:GPUI_FXC_PATH -and (Test-Path -LiteralPath $env:GPUI_FXC_PATH -PathType Leaf)
        if (-not ($hasExplicitCompiler -or (Get-Command fxc.exe -ErrorAction SilentlyContinue) -or $hasSdkCompiler)) {
            throw 'GPUI release builds need fxc.exe from the Windows SDK. Install the SDK or set GPUI_FXC_PATH.'
        }
    }
    Write-Host 'Native Pinora Studio prerequisites available.'
}

function Assert-FirmwareTools {
    Assert-Command cargo 'Install Rust through rustup.'
    Assert-Command rustup 'Install Rust through rustup.'
    Assert-Command ldproxy 'Install ldproxy using the Rust on ESP setup guide.'
    Assert-Command espflash 'Install espflash 4.6 or later using the Rust on ESP setup guide.'
    foreach ($path in @('Cargo.toml', 'Cargo.lock', '.cargo/config.toml', 'rust-toolchain.toml')) {
        if (-not (Test-Path -LiteralPath (Join-Path 'Firmware_Templates' $path) -PathType Leaf)) {
            throw "Missing Firmware_Templates/$path."
        }
    }
    $cargoVersion = rustup run esp-1.93 cargo --version
    if ($LASTEXITCODE -ne 0) {
        throw 'ESP Rust toolchain esp-1.93 is required. See the root README.'
    }
    $flashVersion = espflash --version
    if ($LASTEXITCODE -ne 0) {
        throw 'espflash is installed but could not run.'
    }
    Write-Host "Firmware prerequisites available ($cargoVersion, $flashVersion)."
}

function Get-UsbSerialPorts {
    Assert-Command Get-PnpDevice 'USB COM discovery uses the Windows PnpDevice module.'
    foreach ($device in Get-PnpDevice -PresentOnly -Class Ports) {
        if ($device.Status -eq 'OK' -and $device.InstanceId -match '^(USB|FTDIBUS)\\' -and
            $device.FriendlyName -match '\((COM[1-9][0-9]*)\)$') {
            $name = $Matches[1]
            # USB-UART bridges shared by multiple products require an explicit port.
            $identified = $device.InstanceId -match '^USB\\VID_303A&' -and
                $device.FriendlyName -match '\bESP32\b(?![-_]\w)'
            [pscustomobject]@{ Name = $name; InstanceId = $device.InstanceId; IdentifiedEsp32 = $identified }
        }
    }
}

function Select-FlashPort {
    if ($Port -and $Port -notmatch '^COM[1-9][0-9]*$') {
        throw 'Specify the USB serial port as COM followed by a positive number.'
    }
    $ports = @(Get-UsbSerialPorts | Sort-Object Name, InstanceId -Unique)
    if ($Port) {
        $selection = @($ports | Where-Object Name -eq $Port)
        if ($selection.Count -ne 1) {
            throw "$Port does not identify one present USB serial port. Run 'just doctor ports'."
        }
        return $selection[0]
    }
    if ($ports.Count -eq 1 -and $ports[0].IdentifiedEsp32) {
        return $ports[0]
    }
    if ($ports.Count -eq 0) {
        throw "No USB serial port found. Connect the intended ESP32 and run 'just doctor ports'."
    }
    $choices = $ports.Name -join ', '
    throw "USB ports: $choices. Identify the intended ESP32 and rerun with its explicit port, for example 'just flash COM3' or 'just build-all COM3'."
}

function Build-FlashImage {
    Write-Host 'Building ESP32 firmware (release)...'
    $image = @{ Elf = $null; Bootloader = $null; PartitionTable = $null }
    Push-Location -LiteralPath 'Firmware_Templates'
    try {
        cargo +esp-1.93 build --locked --release --message-format=json-render-diagnostics | ForEach-Object {
            if (-not $_.StartsWith('{')) {
                Write-Host $_
                return
            }
            $message = ConvertFrom-Json -InputObject $_ -AsHashtable
            if ($message.reason -eq 'compiler-artifact' -and
                $message.target.name -eq 'Firmware_Templates' -and $message.executable) {
                $image.Elf = $message.executable
            }
            if ($message.reason -eq 'build-script-executed' -and $message.package_id -match '#esp-idf-sys@') {
                $image.Bootloader = Join-Path $message.out_dir 'build/bootloader/bootloader.bin'
                $image.PartitionTable = Join-Path $message.out_dir 'build/partition_table/partition-table.bin'
            }
        }
        if ($LASTEXITCODE -ne 0) {
            throw "Firmware build failed (exit $LASTEXITCODE). No flash attempted."
        }
    } finally {
        Pop-Location
    }
    foreach ($component in @('Elf', 'Bootloader', 'PartitionTable')) {
        if (-not $image[$component] -or -not (Test-Path -LiteralPath $image[$component] -PathType Leaf)) {
            throw "The firmware build did not produce $component. No flash attempted."
        }
    }
    return $image
}

function Write-FlashImage($Target, $Image) {
    $flashArgs = @('flash', '--chip', 'esp32', '--port', $Target, '--non-interactive', '--skip-update-check',
        '--bootloader', $Image.Bootloader, '--partition-table', $Image.PartitionTable)
    if ($Action -eq 'Flash' -and $Mode -eq 'monitor') {
        $flashArgs += '--monitor'
    }
    Write-Host "Flashing the ESP32 on $Target..."
    Push-Location -LiteralPath 'Firmware_Templates'
    try {
        espflash @flashArgs $Image.Elf
        if ($LASTEXITCODE -ne 0) {
            throw "espflash returned $LASTEXITCODE. See its output for device and flash status."
        }
    } finally {
        Pop-Location
    }
    Write-Host "Firmware flash completed on $Target."
}

Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    Assert-FirmwareTools
    if ($Action -ne 'Flash') {
        Assert-NativeTools
    }

    if ($Action -eq 'Doctor') {
        if ($Discover -eq 'ports') {
            $ports = @(Get-UsbSerialPorts | Sort-Object Name -Unique)
            if ($ports.Count -gt 0) {
                Write-Host "Present USB COM ports: $($ports.Name -join ', ')."
            } else {
                Write-Host 'No present USB serial ports.'
            }
        }
        return
    }

    $target = Select-FlashPort
    $image = Build-FlashImage
    # Check identity again after compilation, in case Windows reused the COM number.
    if (@(Get-UsbSerialPorts | Where-Object {
        $_.Name -eq $target.Name -and $_.InstanceId -eq $target.InstanceId
    }).Count -ne 1) {
        throw "$($target.Name) changed or disappeared. No flash attempted."
    }
    Write-FlashImage $target.Name $image

    if ($Action -eq 'BuildAll') {
        just build-ui $Profile
        if ($LASTEXITCODE -ne 0) {
            throw "Firmware was flashed, but the native UI build failed (exit $LASTEXITCODE)."
        }
        Write-Host 'Native UI build completed. Launching Pinora Studio...'
        just run-ui $Profile
        if ($LASTEXITCODE -ne 0) {
            throw "Firmware was flashed and the native UI built, but the app returned exit $LASTEXITCODE."
        }
    }
} finally {
    Pop-Location
}
