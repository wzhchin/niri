# Maintainer: wangzh <wzhchin@outlook.com>
#
# Git package for wzhchin/niri (a fork of niri-wm/niri), tracking the main branch.
# The dependency lists mirror the official "niri" package.

pkgname=niri-chin-git
_pkgname=niri
pkgver=26.04.r390.g12d279e
pkgrel=1
pkgdesc="A scrollable-tiling Wayland compositor (wzhchin's fork, git)"
arch=('x86_64')
url="https://github.com/wzhchin/niri"
license=('GPL-3.0-or-later')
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
makedepends=(
	clang
	git
	rust
)
optdepends=(
	"alacritty: a suggested GPU-accelerated terminal emulator"
	"fuzzel: a suggested Wayland application launcher"
	"mako: a suggested Wayland notification daemon"
	"org.freedesktop.secrets: for apps to rely on secrets portal"
	"swaybg: a suggested Wayland wallpaper tool"
	"swaylock: a suggested Wayland screen locker"
	"waybar: a suggested Wayland customizable desktop bar"
	"xwayland-satellite: for running X11 apps in XWayland"
	"xdg-desktop-portal-gtk: a suggested XDG desktop portal"
	"xdg-desktop-portal-gnome: a XDG desktop portal required for screencasting"
)
provides=("niri=${pkgver}" 'wayland-compositor')
conflicts=('niri' 'niri-git')
# !lto: makepkg's `-flto=auto` (from the "lto" build option) would only reach the few C shims
#        compiled by Rust dependencies (e.g. libspa-sys) and makes the final Rust link fail with
#        undefined `_libspa_rs` symbols. Rust's own LTO is set in Cargo.toml (lto = "thin").
# !strip: the release profile keeps line tables (debug = "line-tables-only") so that niri's
#        crash backtraces show file:line information; stripping would remove them.
# !debug: never split debug symbols into a separate *-debug package.
options=(!debug !lto !strip)
source=("${_pkgname}::git+${url}.git#branch=main")
b2sums=('SKIP')

pkgver() {
	cd "${_pkgname}"
	git describe --long --tags --always --abbrev=7 | sed 's/\([^-]*-g\)/r\1/;s/-/./g;s/^v//'
}

# Directory where cargo actually puts the artifacts: honors $CARGO_TARGET_DIR and the
# `build.target-dir` option from the user's cargo config, and is "./target" otherwise (as in a
# clean build chroot).
_cargo_target_dir() {
	cargo metadata --format-version 1 --no-deps --offline \
		| sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p'
}

prepare() {
	cd "${_pkgname}"

	# Download everything up front so that build() and check() can run with --frozen.
	cargo fetch --locked --target "$(rustc --print host-tuple)"
}

build() {
	cd "${_pkgname}"

	# Shown by `niri --version` as "<version> (<commit>)". Without it, the build falls back to
	# `git describe`, which depends on the tags that happen to be present in this checkout.
	export NIRI_BUILD_COMMIT="$(git rev-parse --short=7 HEAD)"

	cargo build --frozen --release

	# Generate shell completions
	local niri="$(_cargo_target_dir)/release/niri"
	for shell in bash fish zsh; do
		"${niri}" completions "${shell}" > "${shell}-completions"
	done
}

check() {
	cd "${_pkgname}"

	# Mirror the official package: niri's IPC socket code reads XDG_RUNTIME_DIR, which a clean
	# build chroot does not set. (The test suite currently passes without it as well.)
	local xdg_runtime_dir="${srcdir}/xdg-runtime-dir"
	mkdir -p -m 700 "${xdg_runtime_dir}"
	export XDG_RUNTIME_DIR="${xdg_runtime_dir}"
	export RAYON_NUM_THREADS=1 # required so we can build in environments with _many_ threads

	cargo test --all --exclude niri-visual-tests --frozen
}

package() {
	cd "${_pkgname}"

	install -Dm 755 -t "${pkgdir}/usr/bin" "$(_cargo_target_dir)/release/niri" resources/niri-session

	install -Dm 644 -t "${pkgdir}/usr/lib/systemd/user" \
		resources/niri.service resources/niri-shutdown.target

	install -Dm 644 resources/niri.desktop \
		"${pkgdir}/usr/share/wayland-sessions/niri.desktop"
	install -Dm 644 resources/niri-portals.conf \
		"${pkgdir}/usr/share/xdg-desktop-portal/niri-portals.conf"
	install -Dm 644 resources/rs.bxt.niri.desktop \
		"${pkgdir}/usr/share/applications/rs.bxt.niri.desktop"

	install -Dm 644 resources/niri.png \
		"${pkgdir}/usr/share/icons/hicolor/256x256/apps/niri.png"
	install -Dm 644 resources/niri.svg \
		"${pkgdir}/usr/share/icons/hicolor/scalable/apps/niri.svg"

	install -Dm 644 -t "${pkgdir}/usr/share/licenses/${pkgname}" LICENSE
	install -Dm 644 -t "${pkgdir}/usr/share/doc/${pkgname}" README.md resources/default-config.kdl

	install -Dm 644 bash-completions "${pkgdir}/usr/share/bash-completion/completions/niri"
	install -Dm 644 fish-completions "${pkgdir}/usr/share/fish/vendor_completions.d/niri.fish"
	install -Dm 644 zsh-completions "${pkgdir}/usr/share/zsh/site-functions/_niri"
}
