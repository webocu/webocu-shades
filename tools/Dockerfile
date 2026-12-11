# The whole build environment of WebOCU Shades: docker (and make) is all the host needs.
#   - the webosbrew NDK (openlgtv/buildroot-nc4) for the ARM build and for SDL-webOS
#   - Rust stable with the armv7 target, rustfmt and clippy
#   - SDL2, SDL2_image and SDL2_ttf for the desktop simulator and screenshots
#   - ssh/sshpass for the TV, rsvg for the glyphs, Pillow for BMP -> PNG
#   - busybox, to run the root scripts under the shell the TV has (tools/test-autostart.sh)
# The layers up to ares-cli-rs are WebOCU Dock's, word for word, so Docker reuses them.
FROM debian:bookworm-slim

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
        build-essential cmake ninja-build pkg-config git curl ca-certificates xz-utils file patch \
        libsdl2-dev libsdl2-image-dev libsdl2-ttf-dev fonts-dejavu-core \
        librsvg2-bin python3 python3-pil binutils \
        openssh-client sshpass \
    && rm -rf /var/lib/apt/lists/*

# webosbrew NDK. A buildroot SDK only works from the path its relocate-sdk.sh ran at, so it is
# relocated here once and never moved. webos-b17b4cc (GCC 12.2, glibc 2.12 sysroot) is the release
# the vplayer build uses as well.
ARG NDK_VERSION=webos-b17b4cc
ARG NDK_ASSET=arm-webos-linux-gnueabi_sdk-buildroot.tar.gz
ENV WEBOS_NDK=/opt/arm-webos-linux-gnueabi_sdk-buildroot
RUN curl -fsSL "https://github.com/openlgtv/buildroot-nc4/releases/download/${NDK_VERSION}/${NDK_ASSET}" \
        | tar -xz -C /opt \
    && "$WEBOS_NDK/relocate-sdk.sh" \
    && test -x "$WEBOS_NDK/bin/arm-webos-linux-gnueabi-gcc"

# Rust, pinned: the TV build turns soft-float off (.cargo/config.toml), which later releases may refuse.
# The toolchain is read-only at run time; CARGO_HOME (crate cache) is a folder in the repo.
ARG RUST_VERSION=1.100.0
ENV RUSTUP_HOME=/opt/rustup PATH=/opt/cargo/bin:$PATH
RUN curl -fsSL https://sh.rustup.rs | CARGO_HOME=/opt/cargo sh -s -- -y --no-modify-path --profile minimal \
        --default-toolchain "$RUST_VERSION" -c rustfmt -c clippy \
    && CARGO_HOME=/opt/cargo rustup target add armv7-unknown-linux-gnueabi \
    && chmod -R a+rX /opt/rustup /opt/cargo

# ares-cli-rs: ares-package builds the ipk.
ARG ARES_VERSION=v0.7.0
RUN curl -fsSL "https://github.com/webosbrew/ares-cli-rs/releases/download/${ARES_VERSION}/ares-cli-rs-${ARES_VERSION}-linux-x86_64.tar.gz" \
        | tar -xz -C /tmp \
    && find /tmp -maxdepth 3 -type f -name 'ares-*' -perm -u+x -exec install -m 0755 {} /usr/local/bin/ \; \
    && rm -rf /tmp/* \
    && command -v ares-package

RUN git config --system --add safe.directory '*'
ENV HOME=/tmp

# Last, so that the layers above stay the dock's: the TV's shell for the scripts' tests.
RUN apt-get update && apt-get install -y --no-install-recommends busybox && rm -rf /var/lib/apt/lists/*
