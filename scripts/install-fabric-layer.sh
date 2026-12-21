#!/usr/bin/env bash
# Builds the Soulshale server and the Fabric layer plugin and installs the plugin package into a
# server folder: <server>/plugins/fabric/ (plugin.toml, the plugin library, the launcher and
# bridge jars). Fabric mods then go into <server>/mods/.
#
# Usage: scripts/install-fabric-layer.sh [server-dir] [--release-fast]
#   server-dir      where the plugin package is installed (default: ./run)
#   --release-fast  build with the optimised release-fast profile instead of debug
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
server="${1:-run}"
profile=debug
if [[ "${1:-}" == "--release-fast" ]]; then
  server=run
  profile=release-fast
elif [[ "${2:-}" == "--release-fast" ]]; then
  profile=release-fast
fi

cd "$repo"
if [[ "$profile" == "release-fast" ]]; then
  cargo build --profile release-fast -p soulshale -p soulshale-fabric-layer
else
  cargo build -p soulshale -p soulshale-fabric-layer
fi

# Building the Java bridge jars and the pinned Fabric runtime: the soulshale-fabric test does
# both (it downloads the runtime jars with SHA-256 verification into target/fabric-bridge).
cargo test -p soulshale-fabric --no-run >/dev/null
cargo test -p soulshale-fabric --test fabric_host >/dev/null

lib="$repo/target/$profile"
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) libname="soulshale_fabric_layer.dll" ;;
  Darwin) libname="libsoulshale_fabric_layer.dylib" ;;
  *) libname="libsoulshale_fabric_layer.so" ;;
esac

mkdir -p "$server/plugins/fabric" "$server/mods"
cp "$lib/$libname" "$server/plugins/fabric/"
cp "$repo/crates/soulshale-fabric-layer/plugin.toml" "$server/plugins/fabric/"
cp "$repo/target/fabric-bridge/soulshale-fabric-launcher.jar" "$server/plugins/fabric/"
cp "$repo/target/fabric-bridge/soulshale-fabric-bridge.jar" "$server/plugins/fabric/"

echo "Fabric layer installed into $server/plugins/fabric/"
echo "Put Fabric mod jars into $server/mods/ and start the server with Java 21+ (SOULSHALE_JAVA or java on PATH)."
echo "The server binary is $lib/soulshale (soulshale.exe on Windows); copy it next to your server folder if needed."
