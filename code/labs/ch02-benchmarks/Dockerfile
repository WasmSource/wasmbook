FROM rust:1.82-alpine AS builder
WORKDIR /bench
COPY fib_bench.rs .
RUN rustc -C opt-level=3 -C target-feature=+crt-static fib_bench.rs -o fib_app

FROM alpine:3.20
COPY --from=builder /bench/fib_app /fib_app
ENTRYPOINT ["/fib_app"]
