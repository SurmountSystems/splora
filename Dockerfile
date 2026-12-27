# debian:bookworm-slim index digest from docker-library/repo-info
# https://github.com/docker-library/repo-info/blob/master/repos/debian/remote/bookworm-slim.md
FROM debian:bookworm-slim@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c AS base

ENV CARGO_NET_GIT_FETCH_WITH_CLI=true

RUN apt update -qy && \
    apt install -qy librocksdb-dev curl

FROM base as build

RUN apt install -qy git clang cmake

ENV RUSTUP_HOME=/rust
ENV CARGO_HOME=/cargo 
ENV PATH=/cargo/bin:/rust/bin:$PATH

RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain 1.101.0

WORKDIR /build
COPY . .

ARG CARGO_EXTRA_ARGS=""
RUN cargo build --release --bin electrs ${CARGO_EXTRA_ARGS}

FROM base as deploy

COPY --from=build /build/target/release/electrs /bin/electrs

EXPOSE 50001

ENTRYPOINT ["/bin/electrs"]
