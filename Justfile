set dotenv-load := true

default: dev

dev:
    watchexec \
        --restart \
        --watch src \
        --watch Cargo.toml \
        --exts rs,toml,env \
        -- cargo run
