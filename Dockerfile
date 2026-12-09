# syntax=docker/dockerfile:1

FROM rust:alpine AS builder

RUN apk add --no-cache \
    build-base \
    ca-certificates \
    clang-dev \
    cmake \
    git \
    llvm-dev \
    musl-dev \
    nasm \
    perl \
    pkgconfig

WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY fixtures ./fixtures

ARG TARGETARCH
RUN set -eux; \
    case "${TARGETARCH:-amd64}" in \
      amd64) RUST_TARGET="x86_64-unknown-linux-musl" ;; \
      arm64) RUST_TARGET="aarch64-unknown-linux-musl" ;; \
      *) echo "Unsupported TARGETARCH: ${TARGETARCH}" >&2; exit 1 ;; \
    esac; \
    rustup target add "$RUST_TARGET"; \
    cargo build --release --locked --target "$RUST_TARGET" -p bs-cli; \
    cp "target/${RUST_TARGET}/release/bs" /bs; \
    strip /bs

FROM scratch

COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=builder /bs /bs

ENV SSL_CERT_FILE=/etc/ssl/certs/ca-certificates.crt
EXPOSE 8080

ENTRYPOINT ["/bs"]
CMD ["mcp"]
