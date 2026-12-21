# syntax=docker/dockerfile:1

# --- build the Rust backend (prost codegen for proto/ happens in build.rs) ---
FROM rust:1.96-bookworm AS builder

RUN apt-get update \
    && apt-get install -y --no-install-recommends protobuf-compiler \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /build

# proto/ sits next to backend/ so that build.rs can resolve ../proto.
COPY proto/ /build/proto/
COPY backend/ /build/backend/

WORKDIR /build/backend

# Cache the cargo registry and the build directory between image builds.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/build/backend/target \
    cargo build --release \
    && cp target/release/films-backend /tmp/films-backend

# --- runtime image ---
FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 app \
    && useradd --system --uid 10001 --gid app --no-create-home --shell /usr/sbin/nologin app

COPY --from=builder /tmp/films-backend /usr/local/bin/films-backend

ENV ADDR=0.0.0.0:8080
EXPOSE 8080

# Never run the API as root.
USER app

CMD ["films-backend"]
