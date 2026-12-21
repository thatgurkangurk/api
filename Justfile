set dotenv-load := true

default: dev

dev:
    watchexec \
        --restart \
        --watch src \
        --watch Cargo.toml \
        --exts rs,toml,env \
        -- cargo run

migrate-generate name:
    toasty migrate generate --flavor postgresql --name "{{name}}"

migrate-apply:
    toasty migrate apply --url "$DATABASE_URL"
