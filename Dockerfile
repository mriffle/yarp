# Keep the container compiler aligned with the repository MSRV. Bullseye's
# older glibc also keeps the resulting binary compatible with the Jammy image.
FROM rust:1.79.0-slim-bullseye AS builder

WORKDIR /build
COPY Cargo.toml Cargo.lock README.md ./
COPY src ./src
COPY benches ./benches
RUN cargo build --locked --release --bin yarp

FROM ubuntu:jammy

ARG BUILD_DATE="unknown"
ARG VCS_REF="unknown"
ARG VERSION="development"

LABEL org.opencontainers.image.authors="Michael Riffle <mriffle@uw.edu>" \
      org.opencontainers.image.created="$BUILD_DATE" \
      org.opencontainers.image.description="Proteomics target-decoy FASTA generator" \
      org.opencontainers.image.revision="$VCS_REF" \
      org.opencontainers.image.source="https://github.com/mriffle/yarp" \
      org.opencontainers.image.title="YARP" \
      org.opencontainers.image.version="$VERSION"

RUN groupadd --system --gid 10001 yarp \
    && useradd --system --uid 10001 --gid yarp --home-dir /nonexistent \
        --shell /usr/sbin/nologin yarp \
    && install -d -o yarp -g yarp /work

COPY --from=builder /build/target/release/yarp /usr/local/bin/yarp
COPY entrypoint.sh /usr/local/bin/entrypoint.sh
RUN chmod 0755 /usr/local/bin/yarp /usr/local/bin/entrypoint.sh

USER 10001:10001
WORKDIR /work
ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
