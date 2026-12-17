# UNTESTED: written for the single-VPS Alpha plan; not yet built in this project's environment.
FROM rust:1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
RUN cargo build --release --bin save-cloud-api --bin save-cloud-worker

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/* \
 && useradd --system --create-home --home-dir /data savecloud
COPY --from=build /src/target/release/save-cloud-api /usr/local/bin/
COPY --from=build /src/target/release/save-cloud-worker /usr/local/bin/
USER savecloud
ENV SAVECLOUD_DATA_DIR=/data SAVECLOUD_BIND=0.0.0.0:8787
VOLUME /data
EXPOSE 8787
CMD ["save-cloud-api"]
