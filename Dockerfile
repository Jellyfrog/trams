FROM rust:latest AS builder

WORKDIR /build

# Cache dependencies by copying manifests first.
COPY Cargo.toml Cargo.lock ./
COPY lag-api/Cargo.toml lag-api/Cargo.toml
COPY lag-tui/Cargo.toml lag-tui/Cargo.toml

# Create dummy source files to build dependencies.
RUN mkdir -p lag-api/src lag-tui/src \
    && echo "pub fn lib() {}" > lag-api/src/lib.rs \
    && echo "fn main() {}" > lag-tui/src/main.rs \
    && cargo build --release -p lag-tui 2>/dev/null || true \
    && rm -rf lag-api/src lag-tui/src

# Copy actual source code.
COPY lag-api/ lag-api/
COPY lag-tui/ lag-tui/

# Build release binary.
RUN cargo build --release -p lag-tui

# Runtime stage: distroless.
FROM gcr.io/distroless/cc-debian12

COPY --from=builder /build/target/release/lag-tui /lag-tui
COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/

ENTRYPOINT ["/lag-tui"]
