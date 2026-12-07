FROM rust:1.95-slim
WORKDIR /reproduction
COPY Cargo.toml Cargo.lock ./
COPY src src
RUN cargo build --locked
ENTRYPOINT ["target/debug/cranelift-jit-panic-reproduction"]
