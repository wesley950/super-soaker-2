FROM rust:1.90 AS builder

RUN apt update
RUN apt install -y libpq-dev

COPY ./Cargo.toml ./Cargo.lock /app/

WORKDIR /app

COPY src/bin/dummy.rs ./src/bin/dummy.rs

RUN cargo build --release --bin dummy

COPY . .

RUN cargo build --release


FROM ubuntu:24.04 AS runtime

RUN apt update
RUN apt install -y libpq5 ca-certificates libssl3

COPY --from=builder /app/target/release/ingest /usr/local/bin/ingest
COPY --from=builder /app/target/release/article-generator /usr/local/bin/article-generator

CMD ["sh"]