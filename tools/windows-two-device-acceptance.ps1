# Owner-operated acceptance menu. No unattended consent, network configuration,
# password handling, administrator privileges, saved production profiles or logs.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][ValidateSet('base','client')][string]$Role,
    [Parameter(Mandatory=$true)][string]$Executable,
    [Parameter(Mandatory=$true)][ValidatePattern('^[0-9a-fA-F]{64}$')][string]$ExpectedSha256
)
$ErrorActionPreference = 'Stop'
if ([Console]::IsInputRedirected -or [Console]::IsOutputRedirected) {
    throw 'Run this menu in an interactive local PowerShell console.'
}
$binary = (Resolve-Path -LiteralPath $Executable).Path
function Assert-Binary {
    $actual = (Get-FileHash -LiteralPath $binary -Algorithm SHA256).Hash
    if ($actual -ne $ExpectedSha256) { throw 'Executable SHA-256 mismatch.' }
}
Assert-Binary
$root = Join-Path $env:LOCALAPPDATA 'IntraLink\OwnerAcceptance'
$vault = Join-Path $root "$Role.vault"
Write-Host "IntraLink acceptance / $($Role.ToUpperInvariant())"
Write-Host "Verified executable: $binary"
Write-Host "Isolated test profile: $vault"
Write-Host 'Local owner must enter every password and approve every scope in IntraLink.'
Write-Host 'Keep this terminal visible. Close sensitive content before screen approval.'
Write-Host 'This menu will never create a production profile or modify firewall/router settings.'

function Invoke-IntraLink {
    param([string[]]$Arguments)
    Assert-Binary
    & $binary --vault $vault @Arguments
    if ($LASTEXITCODE -ne 0) {
        Write-Warning "IntraLink ended with code $LASTEXITCODE. Inspect the local output before retrying."
    }
}
function Require-Vault {
    if (!(Test-Path -LiteralPath $vault -PathType Leaf)) {
        throw 'Create the isolated test identity first (1).'
    }
}
function Read-PrivateIPv4 {
    param([string]$Prompt)
    $value = (Read-Host $Prompt).Trim()
    $address = $null
    if (![Net.IPAddress]::TryParse($value, [ref]$address) -or
        $address.AddressFamily -ne [Net.Sockets.AddressFamily]::InterNetwork -or
        $address.ToString() -cne $value) { throw 'Enter a canonical private IPv4 address.' }
    $bytes = $address.GetAddressBytes()
    if (!($bytes[0] -eq 10 -or ($bytes[0] -eq 172 -and $bytes[1] -ge 16 -and $bytes[1] -le 31) -or
        ($bytes[0] -eq 192 -and $bytes[1] -eq 168))) { throw 'Private IPv4 only.' }
    return $value
}
function Read-TailnetIPv4 {
    param([string]$Prompt)
    $value = (Read-Host $Prompt).Trim()
    $address = $null
    if (![Net.IPAddress]::TryParse($value, [ref]$address) -or
        $address.AddressFamily -ne [Net.Sockets.AddressFamily]::InterNetwork -or
        $address.ToString() -cne $value) { throw 'Use a canonical Tailscale IPv4 address.' }
    $b = $address.GetAddressBytes()
    if ($b[0] -ne 100 -or $b[1] -lt 64 -or $b[1] -gt 127 -or
        ($b[1] -eq 100 -and $b[2] -in @(0,100)) -or
        ($b[1] -eq 115 -and $b[2] -in @(92,93)) -or
        ($b[1] -eq 64 -and $b[2] -eq 0 -and $b[3] -eq 0) -or
        ($b[1] -eq 127 -and $b[2] -eq 255 -and $b[3] -eq 255)) {
        throw 'Use a non-reserved default-pool Tailscale IPv4.'
    }
    return $value
}
function Check-Tailnet {
    Assert-Binary
    & $binary tailnet-check
    if ($LASTEXITCODE -ne 0) { throw 'Join the intended Headscale network using the installed Tailscale client first.' }
}
function Read-Port {
    param([string]$Prompt, [int]$Default)
    $text = (Read-Host "$Prompt [$Default]").Trim()
    if ($text.Length -eq 0) { return $Default }
    $port = 0
    if (![int]::TryParse($text, [ref]$port) -or $port -lt 1024 -or $port -gt 65535) {
        throw 'Use a UDP port between 1024 and 65535.'
    }
    return $port
}
function Read-Relay {
    $value = (Read-Host 'Explicit HTTPS relay origin (same on all selected machines)').Trim()
    $uri = $null
    if (![Uri]::TryCreate($value,[UriKind]::Absolute,[ref]$uri) -or
        $uri.Scheme -ne 'https' -or $uri.UserInfo -or $uri.Query -or $uri.Fragment -or
        $uri.AbsolutePath -ne '/') { throw 'Use an HTTPS origin without credentials, path, query or fragment.' }
    Write-Host 'The selected HTTPS service sees public identities and connection metadata.'
    return $value
}
function Start-Acceptance {
    param([ValidateSet('lan','relay','tailnet','native','native-edges')][string]$Network)
    Require-Vault
    if ($Network -eq 'tailnet') {
        Check-Tailnet
        $route = @('--tailnet')
        if ($Role -eq 'client') {
            $address = Read-TailnetIPv4 'This CLIENT Tailscale IPv4 (from the check above)'
            $port = Read-Port 'Shared UDP port (must match the paired route)' 45100
            $route += @('--bind',"$($address):$port")
        }
        Write-Host 'Only Tailscale routes; no automatic LAN or Iroh relay fallback.'
    } elseif ($Network -in @('relay','native','native-edges')) {
        $relay = Read-Relay
        $route = @('--online-relay',$relay)
        if ($Network -in @('native','native-edges')) {
            $route += @('--native-peer')
            if ($Network -eq 'native-edges') {
                if ($Role -ne 'base') { throw 'Only BASE selects physical edges.' }
                $route += @('--native-edges')
                Write-Host 'Select 2-8 paired CLIENTs; review layout, then separately ARM EDGES.'
            }
            Write-Host 'Native P2P uses ephemeral UDP sockets and requires a direct IP path before screen/input. No Tailscale installation.'
        }
    } else {
        $inputPort = Read-Port 'Input UDP port (same on selected LAN machines)' 45101
        if ($Role -eq 'client') {
            $screenPort = Read-Port 'Screen UDP port (must match the paired route)' 45100
            if ($screenPort -eq $inputPort) { throw 'Distinct LAN ports are required.' }
            $address = Read-PrivateIPv4 'This CLIENT private IPv4 address'
            $route = @('--bind',"${address}:$screenPort",'--input-port',"$inputPort")
        } else { $route = @('--input-port',"$inputPort") }
    }
    if ($Role -eq 'client') {
        $capture = (Read-Host 'Capture backend: snapshot, wgc or wgc-gpu [wgc]').Trim()
        if (!$capture) { $capture = 'wgc' }
        if ($capture -notin @('snapshot','wgc','wgc-gpu')) { throw 'Unknown backend.' }
        $command = @('client-desktop','--controller','base','--bound-display','--capture',$capture,
            '--height','1080','--fps','60','--seconds','300') + $route
        Write-Host 'Review the complete peer and separately allow SCREEN and INPUT. STOP is local.'
    } else {
        $command = @('control-desktop','--choose','--bound-display') + $route
        Write-Host 'Open the selected CLIENTs first. Choose their paired cards (up to 8), then start SAFE.'
        Write-Host 'Start SCREEN/INPUT on each approved device, verify the binding and ARM. F12 releases; Escape closes.'
    }
    Invoke-IntraLink $command
}
while ($true) {
    Write-Host ''
    Write-Host '1  Create isolated identity (only if absent)'
    Write-Host '2  Show exact public identity'
    if ($Role -eq 'client') {
        Write-Host '3  Create signed invite for verified BASE'
        Write-Host '4  Confirm signed BASE acceptance'
    } else {
        Write-Host '3  Accept signed CLIENT invite'
    }
    Write-Host '5  Show paired devices'
    Write-Host '6  Start LAN screen/input session'
    Write-Host '7  Start online screen/input session'
    Write-Host '8  Native 20-second owned-window WGC check (no remote connection)'
    Write-Host '9  Start Tailscale / Headscale screen and input session'
    Write-Host '10 Check local Tailscale membership (no vault or listener)'
    Write-Host '11 Start native P2P (direct IP required, explicit bootstrap)'
    if ($Role -eq 'base') {
        Write-Host '12 Native P2P spatial KVM preview (2-8 CLIENTs)'
        Write-Host '13 Native P2P screen-only workspace (including Android)'
        Write-Host '14 Native P2P app-only canvas (Android, no system control)'
        Write-Host '15 Native P2P app canvas + separate read-only screen (Android)'
    }
    Write-Host '0  Exit'
    try {
        switch ((Read-Host 'Select').Trim()) {
            '0' { return }
            '1' {
                if (Test-Path -LiteralPath $vault) { throw 'Test vault already exists; never overwrite it.' }
                New-Item -ItemType Directory -Path $root -Force | Out-Null
                Invoke-IntraLink @('setup','--role',$Role,'--name',("Acceptance-"+$Role))
            }
            '2' { Require-Vault; Invoke-IntraLink @('identity') }
            '3' {
                Require-Vault
                if ($Role -eq 'client') {
                    $id = (Read-Host 'Independently verified full BASE public identity').Trim()
                    if ($id -cnotmatch '^[0-9a-f]{64}$') { throw 'Enter the complete lowercase public identity.' }
                    $kind = (Read-Host 'Pairing route: native (no IP), lan or tailnet [native]').Trim()
                    if (!$kind) { $kind = 'native' }
                    if ($kind -eq 'native') {
                        Invoke-IntraLink @('invite','--controller-id',$id,'--native-peer','--ttl','900','--gui')
                        Write-Host 'Transfer the exact signed IL2I offer to BASE over a trusted channel.'
                        continue
                    }
                    if ($kind -eq 'tailnet') {
                        Check-Tailnet
                        $address = Read-TailnetIPv4 'CLIENT Tailscale IPv4'
                    } elseif ($kind -eq 'lan') {
                        $address = Read-PrivateIPv4 'CLIENT private IPv4 for the saved LAN route'
                    } else { throw 'Unknown route type.' }
                    $port = Read-Port 'Screen UDP port' 45100
                    Invoke-IntraLink @('invite','--controller-id',$id,'--host',$address,'--port',"$port",'--ttl','900','--gui')
                    Write-Host 'Transfer the exact signed IL1I offer to BASE over a trusted channel.'
                } else {
                    Write-Host 'Paste the signed IL1I or IL2I offer, verify both full identities and approve locally.'
                    $alias = (Read-Host 'Unique local CLIENT name [client]').Trim()
                    if (!$alias) { $alias = 'client' }
                    if ([Text.Encoding]::UTF8.GetByteCount($alias) -gt 64 -or $alias -match '[\p{Cc}\u202a-\u202e\u2066-\u2069]') {
                        throw 'Use a unique name of 1-64 UTF-8 bytes without control characters.'
                    }
                    Invoke-IntraLink @('accept-invite','--name',$alias,'--gui')
                    Write-Host 'Return the exact signed IL1A or IL2A acceptance to CLIENT.'
                }
            }
            '4' {
                if ($Role -ne 'client') { throw 'Only CLIENT confirms the signed acceptance.' }
                Require-Vault
                Invoke-IntraLink @('confirm-invite','--name','base','--gui')
            }
            '5' { Require-Vault; Invoke-IntraLink @('devices') }
            '6' { Start-Acceptance 'lan' }
            '7' { Start-Acceptance 'relay' }
            '8' { Invoke-IntraLink @('desktop-media-check','--wgc','--height','1080','--seconds','20','--codec','compact') }
            '9' { Start-Acceptance 'tailnet' }
            '10' { Check-Tailnet }
            '11' { Start-Acceptance 'native' }
            '12' { Start-Acceptance 'native-edges' }
            '13' {
                if ($Role -ne 'base') { throw 'Only BASE opens the viewer.' }
                Require-Vault
                $relay = Read-Relay
                Write-Host 'Start the independently approved native screen action on CLIENT first.'
                Invoke-IntraLink @('native-workspace','--choose','--online-relay',$relay)
            }
            {$_ -in @('14','15')} {
                if ($Role -ne 'base') { throw 'Only BASE opens the app canvas pad.' }
                Require-Vault
                $alias = (Read-Host 'Signed native paired Android CLIENT name').Trim()
                if (!$alias -or [Text.Encoding]::UTF8.GetByteCount($alias) -gt 64 -or
                    $alias -match '[\p{Cc}\u202a-\u202e\u2066-\u2069]') {
                    throw 'Use the saved CLIENT name, 1-64 UTF-8 bytes without control characters.'
                }
                $relay = Read-Relay
                $command = @('input','native-canvas','--device',$alias,'--online-relay',$relay)
                if ($_ -eq '15') {
                    Write-Host 'Approve Native screen + app canvas on Android, then the separate canvas checkbox and Android screen permission.'
                    Write-Host 'Read-only viewer and focused canvas pad are separate; close either independently.'
                    $command += '--with-screen'
                } else {
                    Write-Host 'Approve Native P2P app canvas on the Android CLIENT.'
                }
                Write-Host 'F1 activates the pad, F12 releases, Escape closes the focused window.'
                Invoke-IntraLink $command
            }
            default { Write-Warning 'Unknown choice.' }
        }
    } catch { Write-Warning $_.Exception.Message }
}
