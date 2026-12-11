# Stage 1: Build client & Inertia SSR bundles
FROM node:22-bookworm-slim AS frontend
WORKDIR /app
RUN corepack enable && corepack prepare pnpm@latest --activate
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml tsconfig.json vite.config.ts ./
RUN pnpm install --frozen-lockfile
COPY resources ./resources
COPY public ./public
RUN pnpm run build:ssr

# Stage 2: Build Rust release binary (PostgreSQL feature)
FROM rust:bookworm AS backend
WORKDIR /app
COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY database ./database
COPY resources ./resources
COPY public ./public
COPY --from=frontend /app/public/build ./public/build
COPY --from=frontend /app/bootstrap/ssr ./bootstrap/ssr
RUN cargo build --release --no-default-features --features postgres

# Stage 3: Minimal production runtime with Node SSR
FROM debian:bookworm-slim AS runtime
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl nodejs \
    && rm -rf /var/lib/apt/lists/*
COPY --from=backend /app/target/release/nesavent /usr/local/bin/nesavent
COPY --from=frontend /app/public ./public
COPY --from=frontend /app/bootstrap/ssr ./bootstrap/ssr
COPY resources/views ./resources/views
RUN mkdir -p /app/storage/app/public /app/storage/logs
EXPOSE 8000
HEALTHCHECK --interval=15s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8000/up || exit 1
CMD ["nesavent"]
