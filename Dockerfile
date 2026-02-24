FROM rust:latest AS builder

WORKDIR /build

# Cache dependencies by copying manifests first.
COPY Cargo.toml Cargo.lock ./
COPY trams-api/Cargo.toml trams-api/Cargo.toml
COPY trams-tui/Cargo.toml trams-tui/Cargo.toml

# Create dummy source files to build dependencies.
RUN mkdir -p trams-api/src trams-tui/src \
    && echo "pub fn lib() {}" > trams-api/src/lib.rs \
    && echo "fn main() {}" > trams-tui/src/main.rs \
    && cargo build --release -p trams-tui 2>/dev/null || true \
    && rm -rf trams-api/src trams-tui/src

# Copy actual source code.
COPY trams-api/ trams-api/
COPY trams-tui/ trams-tui/

# Build release binary.
RUN cargo build --release -p trams-tui

# Runtime stage: distroless.
FROM gcr.io/distroless/cc-debian12

COPY --from=builder /build/target/release/trams /trams
COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/

ENTRYPOINT ["/trams"]
