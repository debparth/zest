#!/bin/bash
# Put the built programs and the installer in one package. Usage: zest/package.sh <release name>
# Result: ../zest-linux-x86_64.tar.gz
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"
D=$(mktemp -d); mkdir "$D/zest"
cp ../../target/release-fast/{zest,cli} "$D/zest/"; strip --strip-debug "$D"/zest/{zest,cli}
cp -r install.sh update.sh settings.json kuana-ember.json icon ../LICENSE-GPL ../LICENSE-APACHE "$D/zest/"
echo "$1" > "$D/zest/release"
tar -C "$D" -czf ../../zest-linux-x86_64.tar.gz zest; rm -r "$D"; ls -l ../../zest-linux-x86_64.tar.gz
