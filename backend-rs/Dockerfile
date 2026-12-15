FROM rust:1-slim AS build
WORKDIR /app
# query! prüft SQL beim Kompilieren: im Build gibt es keine DB, also gilt der eingecheckte Cache in .sqlx/.
ENV SQLX_OFFLINE=true

# Abhängigkeiten zuerst bauen, damit Docker sie cached, solange sich Cargo.toml/Cargo.lock nicht ändern.
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo "fn main() {}" > src/main.rs && echo "" > src/lib.rs \
    && cargo build --release --locked && rm -rf src

COPY .sqlx .sqlx
COPY migrations migrations
COPY src src
# touch: Cargo soll die echten Quellen neu bauen, nicht den Platzhalter aus dem Cache.
RUN touch src/main.rs src/lib.rs && cargo build --release --locked

FROM debian:bookworm-slim
WORKDIR /app
COPY --from=build /app/target/release/recur-backend /usr/local/bin/recur-backend
EXPOSE 8080
ENTRYPOINT ["recur-backend"]
