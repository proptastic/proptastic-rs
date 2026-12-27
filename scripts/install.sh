#!/bin/sh
# Installs the `proptastic` command, for Gradle, Maven, cargo and Swift projects:
#   curl -fsSL https://proptastic.io/install.sh | sh
# or, from a clone of proptastic-rs:
#   sh scripts/install.sh
#
# Downloads the proptastic for this machine from a GitHub release into ~/.proptastic, checks it
# against the release's SHA256SUMS, and links `proptastic` into ~/.local/bin. Run it again to
# update. proptastic runs a project's properties through the project's own build, so it needs
# nothing else installed: the build fetches the library, at the version the project names. To
# uninstall, delete ~/.proptastic and the one link, ~/.local/bin/proptastic; the rest of
# ~/.local/bin is other tools'.
#
# In Git Bash, MSYS2 or Cygwin, which run on Windows, it installs the Windows build, as
# scripts/install.ps1 does from PowerShell: the same release and folders, so either updates the
# other's install. The command is copied into ~/.proptastic/bin, as Windows has no links every
# program follows.
#
# Settings, each optional, named as mutastic's installer names its own:
#   PROPTASTIC_NATIVE_VERSION  the release of the command to install; the latest unless set
#   PROPTASTIC_HOME            where releases go, ~/.proptastic unless set
#   PROPTASTIC_BIN_DIR         where the command is linked, ~/.local/bin (on Windows, the bin
#                              folder in PROPTASTIC_HOME) unless set
#   PROPTASTIC_NATIVE_RELEASES where releases are downloaded from, for a mirror
#
# Everything is in functions, called on the last line, so a download cut short runs nothing.

set -eu

RELEASES=${PROPTASTIC_NATIVE_RELEASES:-https://github.com/proptastic/proptastic-rs/releases}

say() {
  printf 'proptastic: %s\n' "$*"
}

fail() {
  printf 'proptastic: %s\n' "$*" >&2
  exit 1
}

need() {
  command -v "$1" > /dev/null 2>&1 || fail "the installer needs $1, which isn't on the PATH"
}

# Whether this is Windows underneath: Git Bash and MSYS2 say MINGW64_NT-10.0 or MSYS_NT-10.0, and
# Cygwin CYGWIN_NT-10.0.
windows() {
  case $(uname -s) in
    MINGW* | MSYS* | CYGWIN*) return 0 ;;
    *) return 1 ;;
  esac
}

# This machine's release, as its archive names it: <os>-<arch>. On Windows, the processor is
# Windows' own word for it: a shell built for x86-64 runs on Arm64 too, and says x86_64.
target() {
  if windows; then
    case "${PROCESSOR_ARCHITEW6432:-${PROCESSOR_ARCHITECTURE:-}}" in
      ARM64) echo windows-arm64 ;;
      AMD64) echo windows-x86_64 ;;
      *) fail "there's no proptastic release for Windows on ${PROCESSOR_ARCHITECTURE:-this processor}: build it from a clone with \`just install\`" ;;
    esac
    return
  fi
  os=$(uname -s)
  arch=$(uname -m)
  case "$os/$arch" in
    Darwin/arm64 | Darwin/aarch64) echo macos-arm64 ;;
    Darwin/x86_64) echo macos-x86_64 ;;
    Linux/x86_64 | Linux/amd64) echo linux-x86_64 ;;
    Linux/aarch64 | Linux/arm64) echo linux-arm64 ;;
    *) fail "there's no proptastic release for $os on $arch yet: build it from a clone with \`just install\`" ;;
  esac
}

# The newest release's version, from where GitHub's "latest release" page redirects to. With no
# release at all, GitHub sends it to the list of releases, which is empty: say so, and install
# nothing.
latest() {
  url=$(curl -fsSLI --retry 3 -o /dev/null -w '%{url_effective}' "$RELEASES/latest") ||
    fail "couldn't reach $RELEASES to find the latest release"
  version=${url##*/v}
  case "$version" in
    [0-9]*.[0-9]*.[0-9]*) printf '%s\n' "$version" ;;
    *)
      case "${url%/}" in
        "${RELEASES%/}") fail "no release of proptastic's command yet; build from a clone with \`just install\` (https://github.com/proptastic/proptastic-rs)" ;;
        *) fail "couldn't tell the latest release from $url" ;;
      esac
      ;;
  esac
}

# Every download asks curl to try again, three times, when the server answers that it's busy or down
# (a 429 or a 5xx) or takes too long: GitHub does for a moment now and then.

# Checks the download against the release's SHA256SUMS: every release has one. sh has no local
# variables, so these are named apart from main's.
verify() {
  file=$1 listed=$2 sums=$3
  curl -fsSL --retry 3 -o "$sums" "$RELEASES/download/v$VERSION/SHA256SUMS" ||
    fail "couldn't download the release's SHA256SUMS: not installed"
  expected=$(grep " \*\{0,1\}$listed\$" "$sums" | cut -d ' ' -f 1)
  [ -n "$expected" ] || fail "SHA256SUMS doesn't list $listed: not installed"
  if command -v sha256sum > /dev/null 2>&1; then
    actual=$(sha256sum "$file" | cut -d ' ' -f 1)
  else
    actual=$(shasum -a 256 "$file" | cut -d ' ' -f 1)
  fi
  [ "$actual" = "$expected" ] || fail "the download doesn't match its checksum: not installed"
}

# Unpacks a Windows release's zip into a directory: with unzip, as Git Bash has, or else with
# PowerShell, which every Windows has.
unzip_into() {
  if command -v unzip > /dev/null 2>&1; then
    unzip -q "$1" -d "$2"
  else
    need powershell.exe
    powershell.exe -NoProfile -Command "Expand-Archive -LiteralPath '$(windows_path "$1")' -DestinationPath '$(windows_path "$2")'" ||
      fail "couldn't unpack $1"
  fi
}

# A path as Windows programs take it, C:\Users\...: cygpath is in Git Bash, MSYS2 and Cygwin.
windows_path() {
  cygpath -w "$1"
}

# The person's home: on Windows, Windows' own, where install.ps1 installs too (Cygwin's HOME is a
# folder of its own).
user_home() {
  if windows && [ -n "${USERPROFILE:-}" ]; then
    cygpath -u "$USERPROFILE"
  else
    printf '%s\n' "$HOME"
  fi
}

main() {
  need curl
  TARGET=$(target)
  VERSION=${PROPTASTIC_NATIVE_VERSION:-$(latest)}
  home=${PROPTASTIC_HOME:-$(user_home)/.proptastic}
  name="proptastic-$VERSION-$TARGET"
  if windows; then
    bin=${PROPTASTIC_BIN_DIR:-$home/bin}
    archive="$name.zip" exe=.exe
  else
    need tar
    bin=${PROPTASTIC_BIN_DIR:-$HOME/.local/bin}
    archive="$name.tar.gz" exe=
  fi

  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  say "downloading $VERSION for $TARGET"
  curl -fsSL --retry 3 -o "$work/$archive" "$RELEASES/download/v$VERSION/$archive" ||
    fail "couldn't download $VERSION for $TARGET: is it a release? ($RELEASES)"
  verify "$work/$archive" "$archive" "$work/SHA256SUMS"

  if windows; then
    unzip_into "$work/$archive" "$work"
  else
    tar -xzf "$work/$archive" -C "$work"
  fi
  [ -x "$work/$name/proptastic$exe" ] || fail "the download had no proptastic command in it"
  mkdir -p "$home" "$bin"
  rm -rf "$home/native-$VERSION"
  mv "$work/$name" "$home/native-$VERSION"
  if windows; then
    cp -f "$home/native-$VERSION/proptastic.exe" "$bin/proptastic.exe" ||
      fail "couldn't copy proptastic.exe into $bin: is it running?"
  else
    ln -sf "$home/native-$VERSION/proptastic" "$bin/proptastic"
  fi

  # The Swift library is for Apple's systems and Linux.
  projects="Gradle, Maven, cargo or Swift"
  if windows; then projects="Gradle, Maven or cargo"; fi

  say "installed $VERSION: $bin/proptastic$exe"
  say "your project needs the proptastic library too: https://docs.proptastic.io/getting-started/install/"
  case ":$PATH:" in
    *":$bin:"*) say "next, in a $projects project: proptastic run" ;;
    *)
      say "$bin isn't on your PATH: add it, then open a new terminal"
      path_line "$bin"
      say "then, in a $projects project: proptastic run"
      ;;
  esac
  if windows; then
    say "for PowerShell and cmd as well, this puts it on your Windows PATH:"
    say "  powershell -c \"irm https://proptastic.io/install.ps1 | iex\""
  fi
}

# The line that puts `bin` on the PATH, for the shell the person uses: zsh, as macOS starts with,
# reads ~/.zshrc; bash ~/.bashrc; fish has its own command.
path_line() {
  case "${SHELL##*/}" in
    zsh) printf "  echo 'export PATH=\"%s:\$PATH\"' >> ~/.zshrc\n" "$1" ;;
    bash) printf "  echo 'export PATH=\"%s:\$PATH\"' >> ~/.bashrc\n" "$1" ;;
    fish) printf '  fish_add_path %s\n' "$1" ;;
    *) printf '  export PATH="%s:$PATH"   (in your shell'"'"'s startup file)\n' "$1" ;;
  esac
}

main "$@"
