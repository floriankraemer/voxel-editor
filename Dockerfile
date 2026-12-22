# syntax=docker/dockerfile:1
FROM rust:1.96-bookworm AS toolchain
RUN apt-get update \
    && apt-get install -y --no-install-recommends gcc-mingw-w64-x86-64 \
    && rm -rf /var/lib/apt/lists/*
RUN rustup target add x86_64-pc-windows-gnu

# `make check`: formatting, lints (thresholds in clippy.toml) and tests with a coverage floor.
FROM toolchain AS check
RUN rustup component add rustfmt clippy llvm-tools-preview \
    && cargo install cargo-llvm-cov --version 0.9.1 --locked
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo fmt --check \
    && cargo clippy --workspace --all-targets --locked -- -D warnings \
    && cargo llvm-cov --workspace --locked --fail-under-lines 85

FROM toolchain AS build

ARG TRIPLE
ARG EXE
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked --target "$TRIPLE" -p voxel_editor -p voxel_mcp_server \
    && mkdir /out \
    && cp "target/$TRIPLE/release/voxel-editor$EXE" "target/$TRIPLE/release/voxel-mcp-server$EXE" /out/

FROM scratch
COPY --from=build /out/ /
