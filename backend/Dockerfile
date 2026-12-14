FROM rust:1-bookworm AS build
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends cmake pkg-config && rm -rf /var/lib/apt/lists/*

# Cache the dependency build with stub sources.
COPY Cargo.toml Cargo.lock* ./
RUN mkdir src && echo "pub fn stub() {}" > src/lib.rs && echo "fn main() {}" > src/main.rs
RUN cargo build --release

# Rebuild with the real sources: only our crates recompile.
COPY migrations migrations
COPY src src
RUN touch src/lib.rs src/main.rs && cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=build /app/target/release/digest-backend /usr/local/bin/digest-backend
ENV PORT=8080
EXPOSE 8080
ENTRYPOINT ["digest-backend"]
