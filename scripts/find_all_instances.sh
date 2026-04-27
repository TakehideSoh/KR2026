#!/bin/bash
# Find all .dat files and their corresponding .col files

find /home/soh/02_prog/srip/benchmark -name "*.dat" | while read dat; do
    # Pattern 1: instance_NN.dat -> instance.col
    base="${dat%_[0-9][0-9].dat}"
    col="${base}.col"

    if [ ! -f "$col" ]; then
        # Pattern 2: instance.dat -> instance.col
        base="${dat%.dat}"
        col="${base}.col"
    fi

    if [ -f "$col" ]; then
        echo "$col $dat"
    else
        echo "# WARNING: No .col for $dat" >&2
    fi
done
