# syntax=docker/dockerfile:1

ARG IMAGE_VARIANT=trixie
ARG RUST_VERSION=1.100


FROM rust:${RUST_VERSION}-${IMAGE_VARIANT} AS rust_img


FROM rust_img AS binstall
ARG TRUNK_VERSION=0.22.2
ARG BINSTALL_URL=https://raw.githubusercontent.com/cargo-bins/cargo-binstall/main/install-from-binstall-release.sh
RUN curl -L --proto '=https' --tlsv1.2 -sSf ${BINSTALL_URL} | bash && \
    mkdir -p /opt/binstall && cargo binstall --locked -y --no-track --root /opt/binstall \
    just just-lsp cargo-deny cargo-nextest trunk@${TRUNK_VERSION}


FROM rust_img AS dev
ENV LANG=C.UTF-8 \
    LC_ALL=C.UTF-8
ARG WORKSPACE=/ws
ARG USERNAME=foxconnect
RUN useradd --create-home --user-group --no-log-init "$USERNAME"
WORKDIR ${WORKSPACE}
USER ${USERNAME}
COPY --from=binstall /opt/binstall/bin/ /usr/local/bin/
RUN rustup component add clippy rustfmt rust-src rust-docs && \
    rustup target add x86_64-unknown-linux-musl wasm32-unknown-unknown
CMD sleep infinity


FROM dev AS builder
ENV CARGO_HOME=/var/cache/cargo \
    XDG_CACHE_HOME=/ws/target
RUN --mount=type=bind,source=crates,target=crates \
    --mount=type=bind,source=examples,target=examples \
    --mount=type=bind,source=Cargo.toml,target=Cargo.toml \
    --mount=type=bind,source=Cargo.lock,target=Cargo.lock \
    --mount=type=cache,target=/ws/target,uid=1000,gid=1000 \
    --mount=type=cache,target=/var/cache/cargo,uid=1000,gid=1000 \
    cargo nextest run --locked --workspace && \
    cargo install --locked --path crates/foxconnect --target x86_64-unknown-linux-musl \
        --root /tmp/out --no-track


FROM scratch AS final
COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --from=builder /etc/resolv.conf /etc/resolv.conf
COPY --from=builder /tmp/out/bin/foxconnect /foxconnect
ENTRYPOINT ["/foxconnect"]
