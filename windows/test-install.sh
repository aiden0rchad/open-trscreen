#!/bin/bash
# The installer with stand-ins for Windows, then the same with Ctrl+C in the middle. Needs PowerShell; give its path in PWSH.
set -uo pipefail; cd "$(dirname "$0")"; P=${PWSH:-pwsh}
"$P" -NoProfile test-install.ps1 || exit 1
set -m
note=$(mktemp); "$P" -NoProfile test-install.ps1 -Interrupt "$note" >/dev/null 2>&1 & job=$!
for _ in $(seq 60); do root=$(tail -1 "$note"); [ -n "$root" ] && [ -e "$root/Program Files/TRscreen/before" ] && break; sleep 0.5; done
[ -e "$root/Program Files/TRscreen/before" ] || { echo "Ctrl+C: never got there"; kill $job; exit 1; }
sleep 2; kill -INT $job; wait $job
if [ -s "$root/after" ] && ! grep -q BAD "$root/after"; then echo "Ctrl+C while waiting for the cooler: OK"; else echo "Ctrl+C: BAD"; cat "$root/after"; exit 1; fi
