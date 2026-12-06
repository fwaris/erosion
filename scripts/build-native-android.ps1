param([Parameter(Mandatory)][string]$Package, [Parameter(Mandatory)][string]$OutputDirectory)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$framework = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
. "$PSScriptRoot/android-env.ps1"
$sdk=$env:ANDROID_HOME
$ndk=$env:ANDROID_NDK_HOME
if(!$ndk){$ndk="$sdk/ndk/27.3.13750724"}
$jbin="$env:JAVA_HOME/bin"
$out=$OutputDirectory
cargo run --quiet --locked --manifest-path "$framework/build-tool/Cargo.toml" --target-dir target/erosion-tools -- $Package android "$out/plugins"
if ($LASTEXITCODE) { throw 'Native plugin registration failed' }
$archive="lib"+$Package.Replace("-", "_")+".a"
New-Item -Force -ItemType Directory "$out/classes","$out/headers" | Out-Null
& "$jbin/javac" --release 8 -h "$out/headers" -d "$out/classes" "$framework/framework/android/src/dev/erosion/host/ErosionBridge.java"
foreach($pair in @(@('aarch64-linux-android','arm64-v8a'),@('x86_64-linux-android','x86_64'))){
    $triple,$abi=$pair
    cargo build --locked --release --target $triple -p $Package --target-dir "$PWD/target"
    New-Item -ItemType Directory -Force "$out/lib/$abi" | Out-Null
    # Upgraded apps may still have the previous host library in their generated JNI directory.
    $legacyLibrary = Join-Path $out "lib/$abi/libstudy.so"
    if (Test-Path -LiteralPath $legacyLibrary) { Remove-Item -LiteralPath $legacyLibrary }
    & "$ndk/toolchains/llvm/prebuilt/windows-x86_64/bin/clang.exe" "--target=${triple}28" -shared -O2 '-Wl,-z,max-page-size=16384' '-Wl,--exclude-libs,ALL' '-Wl,--strip-all' "-I$framework/native-host" "-I$out/headers" "$framework/framework/android/bridge.c" "target/$triple/release/$archive" -ldl -lm -llog -o "$out/lib/$abi/liberosion.so"
}
