# Multi-stage build for srip with runsolver
# Build context should be /home/soh/02_prog (parent directory)
# Uses CaDiCaL 3.0.0 with BVE enabled for better performance

# === Builder stage ===
FROM rust:1.83-bookworm AS builder

# C++ build tools (required for cadical-sys-v3, runsolver, and Cardinality-CDCL)
RUN apt-get update && apt-get install -y \
    cmake \
    clang \
    git \
    libnuma-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /build

# Build runsolver
RUN git clone https://github.com/utpalbora/runsolver.git && \
    cd runsolver/src && \
    make

# Build Cardinality-CDCL
RUN git clone https://github.com/jreeves3/Cardinality-CDCL.git && \
    cd Cardinality-CDCL && \
    sh build.sh

# Copy dependencies
COPY clique4rust /build/clique4rust
COPY cadical-sys-v3 /build/cadical-sys-v3

# Copy srip (dist version)
COPY srip/dist /build/srip

# Fix path dependencies and build
WORKDIR /build/srip
RUN sed -i 's|path = "../clique4rust"|path = "/build/clique4rust"|' Cargo.toml && \
    sed -i 's|path = "../cadical-sys-v3"|path = "/build/cadical-sys-v3"|' Cargo.toml && \
    sed -i 's|edition = "2024"|edition = "2021"|' ../clique4rust/Cargo.toml && \
    cargo build --release

# === Runtime stage ===
FROM debian:bookworm-slim

# Install runtime dependencies for runsolver
RUN apt-get update && apt-get install -y \
    numactl \
    libstdc++6 \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /build/srip/target/release/srip /usr/local/bin/
COPY --from=builder /build/runsolver/src/runsolver /usr/local/bin/
COPY --from=builder /build/Cardinality-CDCL/cardinality-cadical/build/cadical /usr/local/bin/cardinality-cadical

# Default entrypoint: run srip via runsolver
# Usage: docker run -v /path/to/benchmark:/data srip [runsolver options] srip /data/graph.col /data/instance.dat [max_steps]
ENTRYPOINT ["runsolver"]
