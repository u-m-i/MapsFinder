FROM rust:1.95-slim-bookworm AS build
# The data is looked up next to the manifest, so build where it will be at run time
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY cli cli
COPY finder finder
RUN cargo build --release --locked --bin finder

FROM debian:bookworm-slim
COPY --from=build /app/target/release/finder /usr/local/bin/finder
ENV HOST=0.0.0.0 PORT=8080
USER nobody
EXPOSE $PORT
CMD ["finder", "serve"]
