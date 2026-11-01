# Shared Dockerfile for all three APIs.
# Build:  docker build --build-arg APP=axum-api -t axum-api .
FROM rust:1-bookworm AS build
ARG APP
WORKDIR /src
COPY ${APP}/ ./
RUN cargo build --release && cp target/release/${APP} /app

FROM debian:bookworm-slim
COPY --from=build /app /app
ENTRYPOINT ["/app"]
