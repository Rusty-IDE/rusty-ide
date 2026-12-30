#!/bin/sh
# Makes "Rusty IDE.app" for this Mac, and signs it. Nothing is published or sent to Apple.
#
# It is signed with the first certificate for signing code in the Keychain, or with the one in RUSTY_SIGN_WITH: its name, or its
# long number in `security find-identity -v -p codesigning`. macOS recognises the app by it, also after the next build.
# Without a certificate the app works too, but macOS asks again for the keys after each build.
set -eu

cd "$(dirname "$0")/../.."
here=packaging/macos
built="${CARGO_TARGET_DIR:-target}"
app="$built/Rusty IDE.app"

cargo build --release --locked --package rusty-ide
program="$built/release/rusty-ide"

# What was there may be signed, and would not fit any more.
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$program" "$app/Contents/MacOS/"
cp $here/icon.icns "$app/Contents/Resources/"
cp $here/Info.plist "$app/Contents/"

# The end of a line such as "path+file:///rusty-ide/crates/ide#rusty-ide@0.2.0".
version="$(cargo pkgid --package rusty-ide | sed 's/.*[#@]//')"
oldest="$(otool -l "$program" | awk '$1 == "minos" { print $2 }')"
for entry in "CFBundleShortVersionString $version" "CFBundleVersion $version" "LSMinimumSystemVersion $oldest"; do
	plutil -insert "${entry% *}" -string "${entry#* }" "$app/Contents/Info.plist"
done

certificate="${RUSTY_SIGN_WITH:-$(security find-identity -v -p codesigning | awk '$1 == "1)" { print $2 }')}"
if [ -z "$certificate" ]; then
	echo "There is no certificate for signing code. macOS will ask for the keys again after each build."
fi
# "-" signs without a certificate.
codesign --force --options runtime --timestamp=none --entitlements $here/entitlements.plist \
	--sign "${certificate:--}" "$app"
codesign --verify --strict "$app"

echo "Made $app, version $version."
echo "Drag it into the folder Applications, or start it with: open \"$app\""
