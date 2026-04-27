#!/bin/bash
# Generate the 40 clique-cycle instances used in the paper (n = 5, 10, ..., 200).
# The Python generator creates n = 5..300; this script removes the extra instances.

set -e
cd "$(dirname "$0")"

echo "Generating clique-cycle instances..."
python3 generate_clique2.py

# Remove instances not used in the paper (n = 205, 210, ..., 300)
for n in $(seq 205 5 300); do
    rm -f "clique$(printf '%03d' $n).col" "clique$(printf '%03d' $n)_01.dat"
done

echo ""
echo "Kept 40 instances: clique005 to clique200 (n = 5, 10, ..., 200)"
ls *.col | wc -l | xargs -I{} echo "  {} .col files"
ls *.dat | wc -l | xargs -I{} echo "  {} .dat files"
