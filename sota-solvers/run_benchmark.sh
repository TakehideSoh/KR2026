#!/bin/bash

# Benchmark runner for NU-ASP, PARIS, and reconfaigeration solvers
# Usage: ./run_benchmark.sh <solver> <track> <col_file> <dat_file> [options]
#
# Solvers: nu-asp, paris, reconf
# Tracks: existent, shortest, longest
#
# Options:
#   -t, --time-limit    CPU time limit in seconds (default: 1200)
#   -w, --wall-limit    Wall clock time limit in seconds (default: 1800)
#   -m, --mem-limit     Memory limit in MB (default: 8192)
#   -o, --output-dir    Output directory for logs (default: /results)

set -e

# Default values
TIME_LIMIT=1200
WALL_LIMIT=1800
MEM_LIMIT=8192
OUTPUT_DIR="/results"

# Parse arguments
SOLVER=""
TRACK=""
COL_FILE=""
DAT_FILE=""

while [[ $# -gt 0 ]]; do
    case $1 in
        -t|--time-limit)
            TIME_LIMIT="$2"
            shift 2
            ;;
        -w|--wall-limit)
            WALL_LIMIT="$2"
            shift 2
            ;;
        -m|--mem-limit)
            MEM_LIMIT="$2"
            shift 2
            ;;
        -o|--output-dir)
            OUTPUT_DIR="$2"
            shift 2
            ;;
        *)
            if [ -z "$SOLVER" ]; then
                SOLVER="$1"
            elif [ -z "$TRACK" ]; then
                TRACK="$1"
            elif [ -z "$COL_FILE" ]; then
                COL_FILE="$1"
            elif [ -z "$DAT_FILE" ]; then
                DAT_FILE="$1"
            fi
            shift
            ;;
    esac
done

# Validate arguments
if [ -z "$SOLVER" ] || [ -z "$TRACK" ] || [ -z "$COL_FILE" ] || [ -z "$DAT_FILE" ]; then
    echo "Usage: $0 <solver> <track> <col_file> <dat_file> [options]"
    echo ""
    echo "Solvers: nu-asp, paris, reconf"
    echo "Tracks: existent, shortest, longest"
    echo ""
    echo "Options:"
    echo "  -t, --time-limit    CPU time limit in seconds (default: 1200)"
    echo "  -w, --wall-limit    Wall clock time limit in seconds (default: 1800)"
    echo "  -m, --mem-limit     Memory limit in MB (default: 8192)"
    echo "  -o, --output-dir    Output directory for logs (default: /results)"
    exit 1
fi

# Create output directory
mkdir -p "$OUTPUT_DIR"

# Get instance name for log files
INSTANCE_NAME=$(basename "$DAT_FILE" .dat)
TIMESTAMP=$(date +%Y%m%d_%H%M%S)
LOG_PREFIX="${OUTPUT_DIR}/${SOLVER}_${TRACK}_${INSTANCE_NAME}_${TIMESTAMP}"

WATCH_LOG="${LOG_PREFIX}_watch.log"
VALUES_LOG="${LOG_PREFIX}_values.log"
SOLVER_OUTPUT="${LOG_PREFIX}_output.log"

echo "=============================================="
echo "Benchmark Configuration"
echo "=============================================="
echo "Solver:      $SOLVER"
echo "Track:       $TRACK"
echo "COL file:    $COL_FILE"
echo "DAT file:    $DAT_FILE"
echo "CPU limit:   ${TIME_LIMIT}s"
echo "Wall limit:  ${WALL_LIMIT}s"
echo "Memory:      ${MEM_LIMIT}MB"
echo "Output dir:  $OUTPUT_DIR"
echo "=============================================="

# Build solver command
case $SOLVER in
    nu-asp)
        case $TRACK in
            existent)
                SOLVER_CMD="python3 /solvers/nu-asp/run_3.py $COL_FILE $DAT_FILE --existent"
                ;;
            shortest)
                SOLVER_CMD="python3 /solvers/nu-asp/run_3.py $COL_FILE $DAT_FILE --shortest"
                ;;
            longest)
                SOLVER_CMD="python3 /solvers/nu-asp/run_3.py $COL_FILE $DAT_FILE --longest"
                ;;
            *)
                echo "Error: Invalid track '$TRACK' for nu-asp"
                exit 1
                ;;
        esac
        ;;
    paris)
        case $TRACK in
            existent)
                SOLVER_CMD="/solvers/paris-driver/run.py --config existent-single $COL_FILE $DAT_FILE"
                ;;
            shortest)
                SOLVER_CMD="/solvers/paris-driver/run.py --config shortest-single $COL_FILE $DAT_FILE"
                ;;
            longest)
                SOLVER_CMD="/solvers/paris-driver/run.py --config longest-single $COL_FILE $DAT_FILE"
                ;;
            *)
                echo "Error: Invalid track '$TRACK' for paris"
                exit 1
                ;;
        esac
        ;;
    reconf|reconfaigeration)
        # reconfaigeration solver supports: existent, shortest, longest
        # Must run from solver directory due to relative path dependencies
        cd /solvers/reconfaigeration
        SOLVER_CMD="./reconfaigeration $COL_FILE $DAT_FILE $TRACK"
        ;;
    *)
        echo "Error: Unknown solver '$SOLVER'"
        echo "Available solvers: nu-asp, paris, reconf"
        exit 1
        ;;
esac

echo "Running: $SOLVER_CMD"
echo ""

# Run with runsolver
runsolver \
    --timestamp \
    -C "$TIME_LIMIT" \
    -W "$WALL_LIMIT" \
    -R "$MEM_LIMIT" \
    -V "$((MEM_LIMIT * 10))" \
    -w "$WATCH_LOG" \
    -v "$VALUES_LOG" \
    -o "$SOLVER_OUTPUT" \
    $SOLVER_CMD

echo ""
echo "=============================================="
echo "Benchmark completed"
echo "=============================================="
echo "Watch log:     $WATCH_LOG"
echo "Values log:    $VALUES_LOG"
echo "Solver output: $SOLVER_OUTPUT"
echo "=============================================="

# Print summary from values log
if [ -f "$VALUES_LOG" ]; then
    echo ""
    echo "Resource usage summary:"
    cat "$VALUES_LOG"
fi
