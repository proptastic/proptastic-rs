- **An installer, and a release for each system.** On macOS or Linux,
  `curl -fsSL https://proptastic.io/install.sh | sh`, or in PowerShell,
  `irm https://proptastic.io/install.ps1 | iex`, installs the latest release into `~/.proptastic`,
  checked against its `SHA256SUMS`, and puts `proptastic` on the `PATH`; run it again to update.
  Each release has the command for macOS, Linux and Windows, on Arm64 and x86-64.
