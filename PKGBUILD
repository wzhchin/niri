# Maintainer: David Runge <dvzrv@archlinux.org>
# Maintainer: Caleb Maclennan <caleb@alerque.com>
# Maintainer: Robin Candau <antiz@archlinux.org>
#
# Local packaging of this checkout, modeled on the official niri package:
# https://gitlab.archlinux.org/archlinux/packaging/packages/niri/-/blob/main/PKGBUILD

pkgname=niri
pkgver=26.04
pkgrel=1
pkgdesc="A scrollable-tiling Wayland compositor"
arch=(x86_64)
url="https://github.com/niri-wm/niri"
license=(GPL-3.0-or-later)
depends=(
  cairo
  glib2
  glibc
  libdisplay-info
  libgcc
  libinput
  libpipewire
  libxkbcommon
  mesa
  pango
  pixman
  seatd
  systemd-libs
  xdg-desktop-portal-impl
)
options=(strip !debug)
makedepends=(
  clang
  git
  rust
)
optdepends=(
  'alacritty: a suggested GPU-accelerated terminal emulator'
  'bash: for niri-session script'
  'fuzzel: a suggested Wayland application launcher'
  'mako: a suggested Wayland notification daemon'
  'org.freedesktop.secrets: for apps to rely on secrets portal'
  'swaybg: a suggested Wayland wallpaper tool'
  'swaylock: a suggested Wayland screen locker'
  'waybar: a suggested Wayland customizable desktop bar'
  'xwayland-satellite: for running X11 apps in XWayland'
  'xdg-desktop-portal-gtk: a suggested XDG desktop portal'
  'xdg-desktop-portal-gnome: a XDG desktop portal required for screencasting'
)
provides=(wayland-compositor)

# Package this checkout. Official niri downloads the v$pkgver tag; that tarball
# does not contain unreleased changes, so the local tree is the source instead.
# Run makepkg from this directory. $srcdir stays empty because source=().
source=()

_root="$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")"

prepare() {
  cd "$_root"
  cargo fetch --locked --target "$(rustc --print host-tuple)"
}

build() {
  cd "$_root"
  if [[ -n "${COMMIT:-}" ]]; then
    export NIRI_BUILD_COMMIT="${COMMIT:0:7}"
  fi

  CFLAGS+=(' -ffat-lto-objects')
  cargo build --frozen --release --features default

  # generate shell completions
  for shell in bash fish zsh; do
    cargo run --frozen --release --bin niri -- \
      completions "$shell" > "$shell-completions"
  done
}

check() {
  cd "$_root"
  export XDG_RUNTIME_DIR="$(mktemp -d)"
  export RAYON_NUM_THREADS=1  # required so we can build in environments with _many_ threads
  cargo test --all --exclude niri-visual-tests --frozen
}

package() {
  cd "$_root"
  # Cargo's configured target directory may be outside this checkout.
  local metadata target_dir
  metadata="$(cargo metadata --frozen --no-deps --format-version 1)" || return
  target_dir="$(sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p' <<< "$metadata")"
  install -vDm 755 "$target_dir/release/$pkgname" "resources/$pkgname-session" -t "$pkgdir/usr/bin/"
  install -vDm 644 resources/$pkgname{.service,-shutdown.target} -t "$pkgdir/usr/lib/systemd/user/"
  install -vDm 644 resources/$pkgname.desktop -t "$pkgdir/usr/share/wayland-sessions/"
  install -vDm 644 resources/$pkgname-portals.conf -t "$pkgdir/usr/share/xdg-desktop-portal/"
  install -vDm 644 resources/default-config.kdl README.md -t "$pkgdir/usr/share/doc/$pkgname/"
  # shell auto-completions
  install -vDm 644 bash-completions "$pkgdir/usr/share/bash-completion/completions/niri"
  install -vDm 644 fish-completions "$pkgdir/usr/share/fish/vendor_completions.d/niri.fish"
  install -vDm 644 zsh-completions "$pkgdir/usr/share/zsh/site-functions/_niri"
}
