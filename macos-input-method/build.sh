#!/bin/zsh
# Builds build/HandyInput.app. SIGN_ID picks the certificate; it must be the one
# Handy is signed with, or the input method refuses Handy.
set -e
cd "${0:a:h}"
SIGN_ID=${SIGN_ID:-$(security find-identity -v -p codesigning | awk 'NR==1 && /\)/{print $2}')}
[[ -n $SIGN_ID ]] || { echo "No signing certificate found" >&2; exit 1 }
swift build -c release
APP=build/HandyInput.app
rm -rf $APP; mkdir -p $APP/Contents/MacOS
cp Info.plist $APP/Contents/
cp .build/release/HandyInput $APP/Contents/MacOS/
codesign --force --options runtime --sign $SIGN_ID $APP
swiftc -O Tools/enable-input.swift -o build/enable-input -framework Carbon
