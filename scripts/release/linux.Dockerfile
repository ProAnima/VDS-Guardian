# The Linux build machine of a local release (docs/RELEASE_SIGNING.md): Ubuntu 24.04 with the
# packages of the CI runner, Rust 1.96.0 and Node.js 22. Base images are pinned by digest and the
# build runs as an unprivileged user (sec-dep-image). The image holds no source and no secret: the
# source arrives as a `git archive` on stdin and the updater key only as `docker run -e`.
#
#   docker build -t vds-guardian-linux-release -f scripts/release/linux.Dockerfile scripts/release

FROM node:22-bookworm-slim@sha256:c88745c2d38bc82ba20d2bdfdb18423b1d2b8968dbcfc6dbae140044ed14b31e AS node
FROM rust:1.96.0-slim-bookworm@sha256:4732ca96fd086cb9be682050c3f0176288eebaac2b80aa2bcefccfaf198e1950 AS rust

FROM ubuntu:24.04@sha256:b70dd3c4c01054b2d52f59986b17a9b070612a0a8eee1bc8a8dde885bd120e18

ARG DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
  && apt-get install -y --no-install-recommends \
    build-essential ca-certificates curl file git openssh-client pkg-config xdg-utils xz-utils \
    libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev libfuse2t64 \
  && rm -rf /var/lib/apt/lists/*

RUN useradd --create-home --uid 10001 --shell /bin/bash builder \
  && install -d -o builder -g builder /work /work/target /home/builder/.npm /out

ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo
ENV PATH=/usr/local/cargo/bin:$PATH
COPY --from=rust --chown=builder:builder /usr/local/rustup /usr/local/rustup
COPY --from=rust --chown=builder:builder /usr/local/cargo /usr/local/cargo
COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY --from=node /usr/local/lib/node_modules/npm /usr/local/lib/node_modules/npm
RUN ln -s ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm \
  && ln -s ../lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx

USER builder
# rust-toolchain.toml asks for these; installed here so a build never writes the toolchain.
RUN rustup component add clippy rustfmt --toolchain 1.96.0 \
  && install -d /usr/local/cargo/registry /usr/local/cargo/git

# linuxdeploy is an AppImage itself; a container has no FUSE, so it unpacks itself instead.
ENV APPIMAGE_EXTRACT_AND_RUN=1 CI=true
WORKDIR /work
