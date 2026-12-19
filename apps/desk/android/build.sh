#!/usr/bin/env bash
set -eo pipefail
cd "$(dirname "$0")"
sdk="$ANDROID_HOME"
if [[ -z "$sdk" ]]; then sdk="$HOME/Android/Sdk"; fi
if [[ ! -x "$JAVA_HOME/bin/javac" ]]; then
  for dir in "$HOME"/Android/jdk-21* "$sdk"/../jdk/jdk-* /usr/lib/jvm/*; do
    if [[ -x "$dir/bin/javac" ]]; then export JAVA_HOME="$dir"; break; fi
  done
fi
export PATH="$JAVA_HOME/bin:$sdk/build-tools/36.0.0:$PATH"
platform="$sdk/platforms/android-36/android.jar"
tmp=$(mktemp -d);trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/gen" "$tmp/classes" "$tmp/dex" build
javac --release 11 -d "$tmp" src/app/arima/desk/Endpoint.java test/EndpointTest.java
java -cp "$tmp" EndpointTest
# JVM test sources never enter the dex or Android app classpath.
javac --release 11 -cp "$tmp" -d "$tmp/test" test/JSONObject.java src/app/arima/desk/Client.java test/ClientTest.java
java -cp "$tmp/test:$tmp" app.arima.desk.ClientTest
aapt2 compile --dir res -o "$tmp/res.zip"
aapt2 link -I "$platform" --manifest AndroidManifest.xml --java "$tmp/gen" -o "$tmp/unaligned.apk" "$tmp/res.zip"
javac --release 11 -encoding UTF-8 -cp "$platform" -d "$tmp/classes" src/app/arima/desk/*.java "$tmp/gen/app/arima/desk/R.java"
d8 --min-api 28 --lib "$platform" --output "$tmp/dex" "$tmp/classes/app/arima/desk/"*.class
(cd "$tmp/dex" && zip -q "$tmp/unaligned.apk" classes.dex)
zipalign -p -f 4 "$tmp/unaligned.apk" "$tmp/app.apk"
export SIGN_PASS="$(python3 -c 'import secrets;print(secrets.token_urlsafe(24))')"
keytool -genkeypair -keystore "$tmp/test.p12" -alias test -keyalg RSA -keysize 3072 -validity 365 -dname "CN=ArimaOps local test" -storepass:env SIGN_PASS
out=build/ArimaOps-v0.7-test.apk
apksigner sign --ks "$tmp/test.p12" --ks-pass env:SIGN_PASS --out "$out" "$tmp/app.apk"
apksigner verify --verbose "$out"
zipalign -c 4 "$out"
aapt dump badging "$out" | grep -E '^(package|sdkVersion|targetSdkVersion|uses-permission|launchable-activity)'
