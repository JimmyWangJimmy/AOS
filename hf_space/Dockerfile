# Multi-stage verifiable build: compiles zero-dependency Rust AOS TCB from source inside Hugging Face Space
FROM rust:1.85-slim AS builder

WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

RUN cargo test --workspace --release && \
    cargo build --release -p aos-cli && \
    strip /build/target/release/aos

FROM python:3.12-slim

ENV PYTHONUNBUFFERED=1 \
    AOS_BIN=/usr/local/bin/aos \
    PORT=7860

RUN useradd -m -u 1000 user

COPY --from=builder /build/target/release/aos /usr/local/bin/aos
WORKDIR /app
COPY app.py /app/app.py
COPY static /app/static

RUN chown -R user:user /app
USER user

EXPOSE 7860
CMD ["python3", "/app/app.py", "--host", "0.0.0.0", "--port", "7860"]
