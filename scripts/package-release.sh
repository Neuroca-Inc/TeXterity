#!/usr/bin/env sh
set -eu

workspace_dir=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$workspace_dir"

version=$(cargo xtask release-version)
case "$version" in
  ''|*'
'*)
    echo "cargo xtask release-version must print exactly one non-empty line" >&2
    exit 2
    ;;
esac
package_root=target/package
portable_root="$package_root/texterity-$version"

if [ -e "$portable_root" ]; then
  echo "refusing to overwrite existing stage directory: $portable_root" >&2
  exit 2
fi

cargo xtask verify --release
cargo build --release --locked --bin texterity

mkdir -p \
  "$portable_root/bin" \
  "$portable_root/share/applications" \
  "$portable_root/share/doc/texterity" \
  "$portable_root/share/icons/hicolor/scalable/apps" \
  "$portable_root/share/metainfo"
cp target/release/texterity "$portable_root/bin/texterity"
cp README.md CHANGELOG.md LICENSE THIRD_PARTY_NOTICES.md "$portable_root/share/doc/texterity/"
cp -R docs "$portable_root/share/doc/texterity/docs"
cp assets/texterity.svg \
  "$portable_root/share/icons/hicolor/scalable/apps/com.texterity.TeXterity.svg"
cp packaging/linux/com.texterity.TeXterity.desktop "$portable_root/share/applications/"
cp packaging/linux/com.texterity.TeXterity.metainfo.xml "$portable_root/share/metainfo/"
chmod -R u=rwX,go=rX "$portable_root"
chmod 0755 "$portable_root/bin/texterity"

smoke_dir=$(mktemp -d "${TMPDIR:-/tmp}/texterity-smoke.XXXXXX")
cleanup_smoke() {
  rm -rf -- "$smoke_dir"
}
trap cleanup_smoke EXIT HUP INT TERM
TEXTERITY_DATA_DIR="$smoke_dir" "$portable_root/bin/texterity" --self-check

artifacts=""
system_name=$(uname -s)
machine_name=$(uname -m)

if [ "$system_name" = Darwin ]; then
  app_dir="$package_root/TeXterity.app"
  if [ -e "$app_dir" ]; then
    echo "refusing to overwrite existing application bundle: $app_dir" >&2
    exit 2
  fi
  mkdir -p "$app_dir/Contents/MacOS" "$app_dir/Contents/Resources"
  cp target/release/texterity "$app_dir/Contents/MacOS/texterity"
  cp packaging/macos/Info.plist "$app_dir/Contents/Info.plist"
  cp assets/texterity.svg "$app_dir/Contents/Resources/texterity.svg"
  cp CHANGELOG.md LICENSE THIRD_PARTY_NOTICES.md "$app_dir/Contents/Resources/"
  chmod -R u=rwX,go=rX "$app_dir"
  chmod 0755 "$app_dir/Contents/MacOS/texterity"
  TEXTERITY_DATA_DIR="$smoke_dir" "$app_dir/Contents/MacOS/texterity" --self-check
  if [ -n "${TEXTERITY_CODESIGN_IDENTITY:-}" ]; then
    codesign --force --deep --options runtime --sign "$TEXTERITY_CODESIGN_IDENTITY" "$app_dir"
  fi
  mac_archive="$package_root/texterity-$version-macos-$machine_name.zip"
  ditto -c -k --sequesterRsrc --keepParent "$app_dir" "$mac_archive"
  artifacts="$mac_archive"
else
  portable_archive="$package_root/texterity-$version-linux-$machine_name.tar.gz"
  tar -C "$package_root" -czf "$portable_archive" "texterity-$version"
  artifacts="$portable_archive"

  if ! command -v dpkg-deb >/dev/null 2>&1; then
    echo "dpkg-deb is required to build the Linux release package" >&2
    exit 2
  fi
  deb_arch=$(dpkg --print-architecture)
  deb_root="$package_root/deb-root-$deb_arch"
  if [ -e "$deb_root" ]; then
    echo "refusing to overwrite existing Debian stage directory: $deb_root" >&2
    exit 2
  fi
  mkdir -p \
    "$deb_root/DEBIAN" \
    "$deb_root/usr/bin" \
    "$deb_root/usr/share/applications" \
    "$deb_root/usr/share/doc/texterity" \
    "$deb_root/usr/share/icons/hicolor/scalable/apps" \
    "$deb_root/usr/share/metainfo"
  sed \
    -e "s/@VERSION@/$version/g" \
    -e "s/@ARCHITECTURE@/$deb_arch/g" \
    packaging/linux/control.in > "$deb_root/DEBIAN/control"
  cp target/release/texterity "$deb_root/usr/bin/texterity"
  cp README.md CHANGELOG.md LICENSE THIRD_PARTY_NOTICES.md "$deb_root/usr/share/doc/texterity/"
  cp packaging/linux/com.texterity.TeXterity.desktop "$deb_root/usr/share/applications/"
  cp assets/texterity.svg \
    "$deb_root/usr/share/icons/hicolor/scalable/apps/com.texterity.TeXterity.svg"
  cp packaging/linux/com.texterity.TeXterity.metainfo.xml "$deb_root/usr/share/metainfo/"
  chmod -R u=rwX,go=rX "$deb_root"
  chmod 0755 "$deb_root/usr/bin/texterity"
  deb_artifact="$package_root/texterity_${version}_${deb_arch}.deb"
  dpkg-deb --root-owner-group --build "$deb_root" "$deb_artifact"
  artifacts="$artifacts $deb_artifact"
fi

checksum_file="$package_root/SHA256SUMS"
: > "$checksum_file"
for artifact in $artifacts; do
  artifact_name=$(basename "$artifact")
  artifact_bytes=$(wc -c < "$artifact" | tr -d '[:space:]')
  if [ "$artifact_bytes" -gt 62914560 ]; then
    echo "release artifact exceeds the 60 MiB target: $artifact_name ($artifact_bytes bytes)" >&2
    exit 1
  fi
  if command -v sha256sum >/dev/null 2>&1; then
    (cd "$package_root" && sha256sum "$artifact_name") >> "$checksum_file"
  else
    checksum=$(shasum -a 256 "$artifact" | awk '{print $1}')
    printf '%s  %s\n' "$checksum" "$artifact_name" >> "$checksum_file"
  fi
done

echo "release package(s) and SHA-256 checksums written under $package_root"
