set no-exit-message
set dotenv-load
set script-interpreter := ["just", "script-runner"]

[windows]
set shell := ["cmd.exe", "/D", "/C"]

[private]
@default:
    just --list --list-submodules

[private]
[env("PYTHONPATH", source_directory() + "/scripts")]
@script-runner +script:
    uv run --quiet --no-project --script {{ script }}

# Install frontend build prerequisites
@setup:
    rustup target add wasm32-unknown-unknown
    cargo install --locked trunk --version 0.22.2

# Run with the demo configuration
@dev:
    cargo run --locked -p foxconnect -- "examples/icc_dumps/*/*.d"

# Build the standalone server with its embedded browser app
@build:
    cargo build --locked --release -p foxconnect

# Format all rust files
@fmt:
    cargo fmt --all
alias f := fmt

# Run clippy fix
@fix:
    cargo clippy --quiet --workspace --all-features --all-targets --no-deps --fix --allow-dirty

# Run Clippy for all targets/features
@check:
    cargo clippy --quiet --workspace --all-features --all-targets --no-deps
alias c := check

# Run nextest for all targets/features with the given filter
@test *filter:
    cargo nextest run --cargo-quiet --workspace --all-targets --all-features -- {{ filter }}
alias t := test

# Full verification sweep + format
@verify: check test fmt
alias v := verify

# Delete all files not tracked by git
@clean:
    git clean -xfd

# Print the size of the final binary in megabytes
[arg("set-baseline", long, short="b", value="True", help="stores the returned value as a baseline for subsequent run comparisons")]
[script]
size set-baseline="False":
    import size
    size.run(
        project="foxconnect",
        binary_name="foxconnect",
        set_baseline={{ set-baseline }},
    )

# Builds a named docker volume and populates it with the contents of the given path
@build-volume path:
    docker volume create --name icc_dumps
    docker container create --name dummy --volume icc_dumps:/icc_dumps alpine
    docker cp {{ path }} dummy:/icc_dumps
    docker rm dummy
