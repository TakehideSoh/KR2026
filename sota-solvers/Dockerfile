##################
# Stage 1: Build runsolver
##################

FROM ubuntu:20.04 AS runsolver-builder

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && \
    apt-get install -y \
        build-essential \
        git \
        libnuma-dev \
    && rm -rf /var/lib/apt/lists/*

RUN git clone https://github.com/utpalbora/runsolver.git /runsolver && \
    cd /runsolver/src && \
    make -j $(nproc)


##################
# Stage 2: Build PARIS dependencies
##################

FROM ubuntu:20.04 AS paris-builder

ENV TZ=Europe/Zurich
ENV DEBIAN_FRONTEND=noninteractive
RUN ln -snf /usr/share/zoneinfo/$TZ /etc/localtime && echo $TZ > /etc/timezone
RUN apt-get update && \
    apt-get -y upgrade && \
    apt-get install -y \
        autoconf \
        bash \
        build-essential \
        ca-certificates \
        cmake \
        curl \
        default-jre \
        g++ \
        git \
        libgmp3-dev \
        python3 \
        python3-distutils \
        python3-pip \
        unzip \
        patchelf \
    && rm -rf /var/lib/apt/lists/*

# Copy CPLEX from local installation
COPY benchmark/cplex /opt/ibm/ILOG/CPLEX_Studio
ENV CPLEX_ROOT=/opt/ibm/ILOG/CPLEX_Studio

# Install CPLEX Python bindings
RUN cd $CPLEX_ROOT/python && python3 setup.py install

# Clone the core-challenge repository
RUN git clone --depth 1 https://github.com/AI-Planning/core-challenge-2023.git /core-challenge-2023

# Build SCIP (fallback if CPLEX not available for some configs)
ENV SCIP_INSTALLER=/scip_installer.sh
ENV SCIPOPTDIR=/scip
COPY benchmark/scip_installer.sh $SCIP_INSTALLER
RUN mkdir scip && \
    cd scip && \
    chmod u+x $SCIP_INSTALLER && \
    $SCIP_INSTALLER --skip-licencse --exclude-subdir && \
    rm $SCIP_INSTALLER && \
    pip3 install pyscipopt==4.3.0

# Build Scorpion
RUN cd /core-challenge-2023/src/scorpion && ./build.py && \
    strip --strip-all builds/release/bin/downward && \
    strip --strip-all builds/release/bin/preprocess-h2

# Build SymK
RUN cd /core-challenge-2023/src/symk && ./build.py && \
    strip --strip-all builds/release/bin/downward && \
    strip --strip-all builds/release/bin/preprocess


##################
# Stage 3: Final runtime image
##################

FROM ubuntu:20.04 AS runner

ARG MINIFORGE_NAME=Miniforge3
ARG MINIFORGE_VERSION=23.1.0-1

ENV CONDA_DIR=/opt/conda
ENV LANG=C.UTF-8 LC_ALL=C.UTF-8
ENV PATH=${CONDA_DIR}/bin:${PATH}
ENV DEBIAN_FRONTEND=noninteractive

# Install system dependencies
RUN apt-get update && \
    apt-get install --no-install-recommends -y \
        wget \
        bzip2 \
        ca-certificates \
        git \
        tini \
        ruby \
        python3 \
        python3-pip \
        time \
        libgfortran5 \
        liblapack-dev \
        libtbb-dev \
        libnuma-dev \
        procps \
        libpython2.7 \
        libreadline-dev \
    && rm -rf /var/lib/apt/lists/* \
    && ln -sf /lib/x86_64-linux-gnu/libreadline.so.8 /lib/x86_64-linux-gnu/libreadline.so.7

# Install Miniforge (for clingo)
RUN wget --no-hsts --quiet https://github.com/conda-forge/miniforge/releases/download/${MINIFORGE_VERSION}/${MINIFORGE_NAME}-${MINIFORGE_VERSION}-Linux-$(uname -m).sh -O /tmp/miniforge.sh && \
    /bin/bash /tmp/miniforge.sh -b -p ${CONDA_DIR} && \
    rm /tmp/miniforge.sh && \
    conda clean --tarballs --index-cache --packages --yes && \
    find ${CONDA_DIR} -follow -type f -name '*.a' -delete && \
    find ${CONDA_DIR} -follow -type f -name '*.pyc' -delete && \
    conda clean --force-pkgs-dirs --all --yes && \
    echo ". ${CONDA_DIR}/etc/profile.d/conda.sh && conda activate base" >> /etc/skel/.bashrc && \
    echo ". ${CONDA_DIR}/etc/profile.d/conda.sh && conda activate base" >> ~/.bashrc

# Install clingo for NU-ASP
RUN conda install -y -c conda-forge clingo

# Install Python dependencies for PARIS
RUN pip3 install cheetah3 psutil natsort==8.3.1

# Copy runsolver from builder
COPY --from=runsolver-builder /runsolver/src/runsolver /usr/local/bin/runsolver
RUN chmod +x /usr/local/bin/runsolver

# Copy CPLEX runtime libraries and Python bindings
COPY --from=paris-builder /opt/ibm/ILOG/CPLEX_Studio /opt/ibm/ILOG/CPLEX_Studio
COPY --from=paris-builder /usr/local/lib/python3.8/dist-packages/cplex* /usr/local/lib/python3.8/dist-packages/
COPY --from=paris-builder /usr/local/lib/python3.8/dist-packages/docplex* /usr/local/lib/python3.8/dist-packages/
ENV CPLEX_ROOT=/opt/ibm/ILOG/CPLEX_Studio

# Copy NU-ASP solver
COPY NU-ASP_team/solver-dir /solvers/nu-asp

# Copy reconfaigeration solver (pre-built binary)
COPY reconfaigeration/solver-dir/reconfaigeration /solvers/reconfaigeration/reconfaigeration
COPY reconfaigeration/solver-dir/aigtoaig /solvers/reconfaigeration/aigtoaig
COPY reconfaigeration/solver-dir/camical /solvers/reconfaigeration/camical
COPY reconfaigeration/solver-dir/abc /solvers/reconfaigeration/abc
COPY reconfaigeration/solver-dir/example /solvers/reconfaigeration/example
RUN chmod +x /solvers/reconfaigeration/reconfaigeration \
    /solvers/reconfaigeration/aigtoaig \
    /solvers/reconfaigeration/camical \
    /solvers/reconfaigeration/abc/bin/*

# Copy PARIS solvers from builder
WORKDIR /solvers/scorpion
COPY --from=paris-builder /core-challenge-2023/src/scorpion/fast-downward.py ./
COPY --from=paris-builder /core-challenge-2023/src/scorpion/builds/release/bin/ ./builds/release/bin/
COPY --from=paris-builder /core-challenge-2023/src/scorpion/driver ./driver

WORKDIR /solvers/symk
COPY --from=paris-builder /core-challenge-2023/src/symk/fast-downward.py ./
COPY --from=paris-builder /core-challenge-2023/src/symk/builds/release/bin/ ./builds/release/bin/
COPY --from=paris-builder /core-challenge-2023/src/symk/driver ./driver

WORKDIR /solvers/mip
COPY --from=paris-builder /core-challenge-2023/src/mip .
COPY --from=paris-builder /scip/lib /scip/lib
COPY --from=paris-builder /scip/include /scip/include
COPY --from=paris-builder /usr/local/lib/python3.8/dist-packages/pyscipopt* /usr/local/lib/python3.8/dist-packages/

WORKDIR /solvers/paris-driver
COPY --from=paris-builder /core-challenge-2023/src/driver .

# Copy benchmark scripts and test instances
COPY benchmark/run_benchmark.sh /solvers/run_benchmark.sh
COPY benchmark/run_all.sh /solvers/run_all.sh
COPY NU-ASP_team/test-instances /test-instances

RUN chmod +x /solvers/run_benchmark.sh /solvers/run_all.sh

WORKDIR /solvers

ENTRYPOINT ["/bin/bash"]
