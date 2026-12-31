FROM rust:1-slim-bookworm AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src src
COPY migrations migrations
RUN cargo build --release --locked

FROM debian:bookworm-slim
WORKDIR /app
RUN useradd --system app
COPY --from=build /app/target/release/nirnama-store ./
COPY frontend frontend
USER app
ENV PORT=8080
EXPOSE 8080
CMD ["./nirnama-store"]
