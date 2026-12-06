#!/usr/bin/env sh
set -eu

REPO="muktiaji13/mukutistsh"

# Determine install destination (Termux vs standard Unix)
if [ -n "${PREFIX:-}" ] && echo "${PREFIX}" | grep -q "com.termux"; then
  INSTALL_DIR="${PREFIX}/bin"
else
  INSTALL_DIR="${MUKTI_INSTALL_DIR:-$HOME/.local/bin}"
fi

mkdir -p "$INSTALL_DIR"

OS="$(uname -s)"
ARCH="$(uname -m)"

TARGET=""
case "$OS" in
  Linux*)
    case "$ARCH" in
      x86_64|amd64) TARGET="x86_64-unknown-linux-musl" ;;
      aarch64|arm64) TARGET="aarch64-unknown-linux-musl" ;;
    esac
    ;;
  Darwin*)
    case "$ARCH" in
      x86_64) TARGET="x86_64-apple-darwin" ;;
      arm64|aarch64) TARGET="aarch64-apple-darwin" ;;
    esac
    ;;
esac

TMP_DIR="$(mktemp -d)"
cleanup() { rm -rf "$TMP_DIR"; }
trap cleanup EXIT

INSTALLED=0
if [ -n "$TARGET" ] && command -v curl >/dev/null 2>&1 && command -v tar >/dev/null 2>&1; then
  URL="https://github.com/${REPO}/releases/latest/download/mukutistsh-${TARGET}.tar.gz"
  printf "[Mukti] Checking prebuilt release for %s...\n" "$TARGET"
  if curl -fsSL "$URL" -o "$TMP_DIR/mukutistsh.tar.gz" 2>/dev/null; then
    tar -xzf "$TMP_DIR/mukutistsh.tar.gz" -C "$TMP_DIR"
    cp "$TMP_DIR/mukutistsh" "$INSTALL_DIR/mukutistsh"
    cp "$TMP_DIR/mksh" "$INSTALL_DIR/mksh"
    chmod +x "$INSTALL_DIR/mukutistsh" "$INSTALL_DIR/mksh"
    INSTALLED=1
    printf "[Mukti] Installed prebuilt mukutistsh & mksh -> %s\n" "$INSTALL_DIR"
  fi
fi

if [ "$INSTALLED" -eq 0 ]; then
  if command -v cargo >/dev/null 2>&1; then
    printf "[Mukti] Building from source via Cargo...\n"
    cargo install --git "https://github.com/${REPO}.git" --locked --root "$TMP_DIR/cargo_out"
    cp "$TMP_DIR/cargo_out/bin/mukutistsh" "$INSTALL_DIR/mukutistsh"
    cp "$TMP_DIR/cargo_out/bin/mksh" "$INSTALL_DIR/mksh"
    chmod +x "$INSTALL_DIR/mukutistsh" "$INSTALL_DIR/mksh"
    printf "[Mukti] Installed mukutistsh & mksh -> %s\n" "$INSTALL_DIR"
  else
    printf "[Mukti Error] No prebuilt binary found for %s/%s and 'cargo' is not installed.\n" "$OS" "$ARCH" >&2
    exit 1
  fi
fi

case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *)
    printf "\n[Mukti] Add %s to your PATH if not already configured:\n" "$INSTALL_DIR"
    printf "  export PATH=\"%s:\$PATH\"\n" "$INSTALL_DIR"
    ;;
esac
