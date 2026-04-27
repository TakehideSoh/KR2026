#!/bin/bash
# Create instance list from benchmark directory

BENCHMARK_DIR="/home/soh/02_prog/srip/benchmark/2022benchmark/benchmark"

for dir in color04 grid handcrafted power queen; do
    for dat in "$BENCHMARK_DIR/$dir"/*.dat; do
        if [ -f "$dat" ]; then
            # Extract base name without _NN.dat suffix
            base=$(echo "$dat" | sed 's/_[0-9]*\.dat$//')
            col="${base}.col"
            if [ -f "$col" ]; then
                echo "$col $dat"
            fi
        fi
    done
done
