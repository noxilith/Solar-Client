#!/usr/bin/env bash
# Builds the built-in Fabric mod and the JVM agent into assets/solar-mod/ (needs JDK 25 on PATH or JAVA_HOME).
set -euo pipefail
cd "$(dirname "$0")/.."
out=assets/solar-mod
mkdir -p "$out"

( cd mod && ./gradlew build --no-daemon -q )
cp mod/build/libs/solarclient-mod-*.jar "$out/solarclient-mod.jar"

# Relative paths only: on Windows runners the JDK tools are native programs and dislike MSYS paths.
rm -rf agent/build && mkdir -p agent/build
javac --release 17 -d agent/build agent/src/gg/stier/solarclient/agent/SolarAgent.java
jar cfm "$out/solar-agent.jar" agent/manifest.mf -C agent/build .
rm -rf agent/build
ls -l "$out"
