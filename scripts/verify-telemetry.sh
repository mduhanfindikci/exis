#!/usr/bin/env bash
set -euo pipefail

# Read-only, zero-root macOS telemetry cross-check for EXIS.
# Compares native sysctl / vm_stat / ioreg readings against EXIS UI values.

echo "=== EXIS Read-Only Telemetry Cross-Check (Zero-Root) ==="
echo "Date:            $(/bin/date '+%Y-%m-%d %H:%M:%S %Z')"
echo "Arch:            $(/usr/bin/uname -m)"
echo "macOS Version:   $(/usr/bin/sw_vers -productVersion) ($(/usr/bin/sw_vers -buildVersion))"
echo "Model ID:        $(/usr/sbin/sysctl -n hw.model 2>/dev/null || echo unknown)"
echo "Chip:            $(/usr/sbin/sysctl -n machdep.cpu.brand_string 2>/dev/null || echo unknown)"

MEM_BYTES="$(/usr/sbin/sysctl -n hw.memsize 2>/dev/null || echo 0)"
MEM_GB="$(/usr/bin/awk -v b="$MEM_BYTES" 'BEGIN { printf "%.1f", b / 1073741824 }')"
PRESSURE="$(/usr/sbin/sysctl -n kern.memorystatus_vm_pressure_level 2>/dev/null || echo unknown)"
WIRED_MB="$(/usr/sbin/sysctl -n iogpu.wired_limit_mb 2>/dev/null || echo 0)"
SWAP_RAW="$(/usr/sbin/sysctl -n vm.swapusage 2>/dev/null || echo unknown)"

echo "Total RAM:       ${MEM_GB} GB (${MEM_BYTES} bytes)"
echo "Memory Pressure: ${PRESSURE} (1=Normal, 2=Warn, 4=Critical)"
echo "GPU Wired Limit: ${WIRED_MB} MB"
echo "Swap Usage:      ${SWAP_RAW}"

echo ""
echo "--- vm_stat summary ---"
/usr/bin/vm_stat | /usr/bin/head -n 12

echo ""
echo "--- Apple Silicon GPU (AGXAccelerator) ---"
if /usr/sbin/ioreg -r -c AGXAccelerator -d 1 2>/dev/null | /usr/bin/grep -E '"model"|"PerformanceStatistics"' | /usr/bin/head -n 4; then
  true
else
  echo "AGXAccelerator not found."
fi

echo ""
echo "--- Disk Root (/) ---"
/bin/df -h /

echo ""
echo "Done. Zero root privileges or SMC writes were used."
