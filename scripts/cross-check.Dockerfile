# The Linux build machine for scripts/cross-check.sh: Rust, bun and Tauri's system libraries.
FROM rust:1-bookworm

# llvm and clang compile the Windows resource file when the Windows code is checked.
# libasound2-dev is ALSA, for the microphone. cmake builds the C++ speech library.
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential cmake curl file pkg-config unzip wget clang llvm \
    libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev \
    librsvg2-dev libssl-dev libxdo-dev libasound2-dev \
    && rm -rf /var/lib/apt/lists/*

RUN rustup component add clippy rustfmt && rustup target add x86_64-pc-windows-msvc
ENV CC_x86_64_pc_windows_msvc=clang
# The speech library must not tune itself to the CPU of the container: on ARM that
# does not compile with this GCC.
ENV TRANSCRIBE_CMAKE_ARGS=-DGGML_NATIVE=OFF

ARG BUN_VERSION
ENV BUN_INSTALL=/usr/local
RUN curl -fsSL https://bun.sh/install | bash -s "bun-v${BUN_VERSION}"

# The same rule as on the owner's machine: no npm package younger than 7 days.
RUN printf '[install]\nminimumReleaseAge = 604800\n' > /root/.bunfig.toml

WORKDIR /work
