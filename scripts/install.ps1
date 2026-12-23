# Installs the `proptastic` command on Windows, for Gradle, Maven and cargo projects, from
# PowerShell 5.1 or 7:
#   irm https://proptastic.io/install.ps1 | iex
# or, from a clone of proptastic-rs:
#   powershell -ExecutionPolicy Bypass -File scripts\install.ps1
#
# Downloads the proptastic for this machine (x64 or Arm64) from a GitHub release, checks it against
# the release's SHA256SUMS, keeps it in %USERPROFILE%\.proptastic\native-<version>, copies
# proptastic.exe into %USERPROFILE%\.proptastic\bin, and adds that folder to your user PATH. Run it
# again to update. proptastic runs a project's properties through the project's own build, so it
# needs nothing else installed. Removing that folder, and its bin folder from the user PATH,
# uninstalls it.
#
# Settings, each optional, named as mutastic's installer names its own:
#   PROPTASTIC_NATIVE_VERSION  the release of the command to install; the latest unless set
#   PROPTASTIC_HOME            where releases go, %USERPROFILE%\.proptastic unless set
#   PROPTASTIC_BIN_DIR         where the command is copied, the bin folder in PROPTASTIC_HOME unless
#                              set
#   PROPTASTIC_NATIVE_RELEASES where releases are downloaded from, for a mirror: a URL, or a folder
#                              laid out as one (download\v<version>\...), with
#                              PROPTASTIC_NATIVE_VERSION
#
# `iex` runs this in your own session, so nothing here calls `exit`, which would close it: a problem
# stops it with an error instead. Everything is in one script block, run on the last line, so a
# download cut short runs nothing and its functions don't stay in your session.

& {
    function Install-Proptastic {
        $ErrorActionPreference = 'Stop'
        # Invoke-WebRequest's progress bar slows a download in PowerShell 5.1 many times over.
        $ProgressPreference = 'SilentlyContinue'
        # PowerShell 5.1 may not offer TLS 1.2, which GitHub needs, unless asked.
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

        $releases = $env:PROPTASTIC_NATIVE_RELEASES
        if (-not $releases) { $releases = 'https://github.com/proptastic/proptastic-rs/releases' }
        $releases = $releases.TrimEnd('/', '\')
        $target = Get-ProptasticTarget
        $version = $env:PROPTASTIC_NATIVE_VERSION
        if (-not $version) { $version = Get-ProptasticLatest $releases }
        $proptasticHome = $env:PROPTASTIC_HOME
        if (-not $proptasticHome) { $proptasticHome = Join-Path $env:USERPROFILE '.proptastic' }
        $bin = $env:PROPTASTIC_BIN_DIR
        if (-not $bin) { $bin = Join-Path $proptasticHome 'bin' }
        $name = "proptastic-$version-$target"

        $work = Join-Path ([IO.Path]::GetTempPath()) "proptastic-install-$([Guid]::NewGuid())"
        New-Item -ItemType Directory -Path $work | Out-Null
        try {
            Write-Proptastic "downloading $version for $target"
            $zip = Join-Path $work "$name.zip"
            try {
                Get-ProptasticFile $releases "download/v$version/$name.zip" $zip
            } catch {
                throw "proptastic: couldn't download $version for ${target}: is it a release? ($releases)"
            }
            Confirm-ProptasticChecksum $releases $version $zip "$name.zip" (Join-Path $work 'SHA256SUMS')

            Expand-Archive -LiteralPath $zip -DestinationPath $work
            $unpacked = Join-Path $work $name
            if (-not (Test-Path -LiteralPath (Join-Path $unpacked 'proptastic.exe') -PathType Leaf)) {
                throw 'proptastic: the download had no proptastic.exe in it'
            }
            $kept = Join-Path $proptasticHome "native-$version"
            New-Item -ItemType Directory -Force -Path $proptasticHome, $bin | Out-Null
            if (Test-Path -LiteralPath $kept) { Remove-Item -LiteralPath $kept -Recurse -Force }
            Move-Item -LiteralPath $unpacked -Destination $kept
            try {
                Copy-Item -LiteralPath (Join-Path $kept 'proptastic.exe') -Destination (Join-Path $bin 'proptastic.exe') -Force
            } catch {
                throw "proptastic: couldn't copy proptastic.exe into ${bin}: is it running?"
            }
        } finally {
            Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
        }

        Write-Proptastic "installed ${version}: $(Join-Path $bin 'proptastic.exe')"
        Write-Proptastic 'your project needs the proptastic library too: https://docs.proptastic.io/getting-started/install/'
        if (Add-ProptasticToPath $bin) {
            Write-Proptastic "added $bin to your user PATH: open a new terminal, then, in a Gradle, Maven or cargo project: proptastic run"
        } else {
            Write-Proptastic 'next, in a Gradle, Maven or cargo project: proptastic run'
        }
    }

    function Write-Proptastic([string] $message) {
        Write-Host "proptastic: $message"
    }

    # This machine's release, as its archive names it: the machine's own processor, from the
    # system environment, as an x64 PowerShell runs on Arm64 too and says AMD64 in its own.
    function Get-ProptasticTarget {
        $arch = [Environment]::GetEnvironmentVariable('PROCESSOR_ARCHITECTURE', 'Machine')
        if (-not $arch) { $arch = $env:PROCESSOR_ARCHITECTURE }
        switch ($arch) {
            'AMD64' { return 'windows-x86_64' }
            'ARM64' { return 'windows-arm64' }
            default { throw "proptastic: there's no proptastic release for Windows on $arch yet: build it from a clone with ``just install``" }
        }
    }

    # The newest release's version, from where GitHub's "latest release" page redirects to. With no
    # release at all, GitHub sends it to the list of releases, which is empty: say so, and install
    # nothing.
    function Get-ProptasticLatest([string] $releases) {
        if ($releases -notmatch '^https?://') {
            throw "proptastic: set PROPTASTIC_NATIVE_VERSION to the release to install from $releases"
        }
        try {
            $request = [Net.WebRequest]::Create("$releases/latest")
            $request.Method = 'HEAD'
            $response = $request.GetResponse()
            $url = $response.ResponseUri.AbsoluteUri
            $response.Close()
        } catch {
            throw "proptastic: couldn't reach $releases to find the latest release"
        }
        if ($url -match '/v(?<version>\d+\.\d+\.\d+)$') { return $Matches['version'] }
        if ($url.TrimEnd('/') -eq $releases) {
            throw "proptastic: no release of proptastic's command yet; build from a clone with ``just install`` (https://github.com/proptastic/proptastic-rs)"
        }
        throw "proptastic: couldn't tell the latest release from $url"
    }

    # A release's file, from a URL, or from a folder laid out as releases are.
    function Get-ProptasticFile([string] $releases, [string] $path, [string] $to) {
        if ($releases -match '^https?://') {
            # Tries again, three times, when the server answers that it's busy or down (a 429 or a
            # 5xx) or doesn't answer: GitHub does for a moment now and then.
            for ($try = 1; ; $try++) {
                try {
                    Invoke-WebRequest -UseBasicParsing -Uri "$releases/$path" -OutFile $to
                    return
                } catch {
                    $response = $null
                    if ($_.Exception.PSObject.Properties['Response']) { $response = $_.Exception.Response }
                    $status = if ($response) { [int]$response.StatusCode } else { 0 }
                    $passing = $status -eq 0 -or $status -in 408, 429 -or $status -ge 500
                    if ($try -gt 3 -or -not $passing) { throw }
                    Start-Sleep -Seconds ([Math]::Pow(2, $try - 1))
                }
            }
        } else {
            Copy-Item -LiteralPath (Join-Path $releases ($path -replace '/', '\')) -Destination $to
        }
    }

    # Checks the download against the release's SHA256SUMS: every release has one.
    function Confirm-ProptasticChecksum([string] $releases, [string] $version, [string] $file, [string] $listed, [string] $sums) {
        try {
            Get-ProptasticFile $releases "download/v$version/SHA256SUMS" $sums
        } catch {
            throw "proptastic: couldn't download the release's SHA256SUMS: not installed"
        }
        $expected = $null
        foreach ($line in Get-Content -LiteralPath $sums) {
            $sum, $named = $line -split '\s+', 2
            if ($named -and $named.TrimStart('*') -eq $listed) { $expected = $sum.ToLowerInvariant() }
        }
        if (-not $expected) { throw "proptastic: SHA256SUMS doesn't list ${listed}: not installed" }
        $actual = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($actual -ne $expected) { throw "proptastic: the download doesn't match its checksum: not installed" }
    }

    # Adds `bin` to the user PATH in the registry, where every new terminal reads it, and to this
    # session's: false when it's there already. The value is read and written as it's kept, so the
    # entries that name another variable (%USERPROFILE%\...) still do.
    function Add-ProptasticToPath([string] $bin) {
        $environment = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
        try {
            $userPath = [string] $environment.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
            $entries = @($userPath -split ';' | Where-Object { $_ })
            $already = $entries | Where-Object { [Environment]::ExpandEnvironmentVariables($_).TrimEnd('\') -eq $bin.TrimEnd('\') }
            if (-not $already) {
                $environment.SetValue('Path', (($entries + $bin) -join ';'), [Microsoft.Win32.RegistryValueKind]::ExpandString)
            }
        } finally {
            $environment.Close()
        }
        if (($env:Path -split ';') -notcontains $bin) { $env:Path = "$env:Path;$bin" }
        if ($already) { return $false }
        # Setting a user variable through .NET tells Windows the environment changed, so a terminal
        # opened from now on has the new PATH without signing out. This one is set and taken back.
        [Environment]::SetEnvironmentVariable('ProptasticPathChanged', '1', 'User')
        [Environment]::SetEnvironmentVariable('ProptasticPathChanged', $null, 'User')
        return $true
    }

    Install-Proptastic
}
