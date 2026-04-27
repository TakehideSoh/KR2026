#!/bin/bash

# Run benchmarks for all instances in a directory
# Usage: ./run_all.sh <solver> <track> <instances_dir> [options]
#
# This script finds all .col/.dat pairs and runs benchmarks on them

set -e

SOLVER="$1"
TRACK="$2"
INSTANCES_DIR="$3"
shift 3

if [ -z "$SOLVER" ] || [ -z "$TRACK" ] || [ -z "$INSTANCES_DIR" ]; then
    echo "Usage: $0 <solver> <track> <instances_dir> [options]"
    echo ""
    echo "Options are passed to run_benchmark.sh"
    exit 1
fi

if [ ! -d "$INSTANCES_DIR" ]; then
    echo "Error: Instances directory '$INSTANCES_DIR' not found"
    exit 1
fi

echo "=============================================="
echo "Batch Benchmark Runner"
echo "=============================================="
echo "Solver:     $SOLVER"
echo "Track:      $TRACK"
echo "Instances:  $INSTANCES_DIR"
echo "=============================================="
echo ""

# Find all .dat files
DAT_FILES=$(find "$INSTANCES_DIR" -name "*.dat" | sort)

if [ -z "$DAT_FILES" ]; then
    echo "No .dat files found in $INSTANCES_DIR"
    exit 1
fi

TOTAL=$(echo "$DAT_FILES" | wc -l)
CURRENT=0
SUCCESS=0
FAILED=0

for DAT_FILE in $DAT_FILES; do
    CURRENT=$((CURRENT + 1))

    # Get corresponding .col file
    BASE_NAME=$(basename "$DAT_FILE" | sed 's/_[0-9]*\.dat$/.col/')
    DIR_NAME=$(dirname "$DAT_FILE")
    COL_FILE="$DIR_NAME/$BASE_NAME"

    if [ ! -f "$COL_FILE" ]; then
        echo "[$CURRENT/$TOTAL] Warning: COL file not found for $DAT_FILE, skipping..."
        FAILED=$((FAILED + 1))
        continue
    fi

    echo ""
    echo "[$CURRENT/$TOTAL] Processing: $(basename "$DAT_FILE")"
    echo "----------------------------------------------"

    if /solvers/run_benchmark.sh "$SOLVER" "$TRACK" "$COL_FILE" "$DAT_FILE" "$@"; then
        SUCCESS=$((SUCCESS + 1))
    else
        echo "Warning: Benchmark failed for $DAT_FILE"
        FAILED=$((FAILED + 1))
    fi
done

echo ""
echo "=============================================="
echo "Batch Benchmark Summary"
echo "=============================================="
echo "Total:   $TOTAL"
echo "Success: $SUCCESS"
echo "Failed:  $FAILED"
echo "=============================================="
