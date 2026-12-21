CREATE TABLE "users" (
    "id" TEXT NOT NULL,
    "discord_id" TEXT NOT NULL,
    "username" TEXT NOT NULL,
    "avatar" TEXT,
    PRIMARY KEY ("id")
);
CREATE UNIQUE INDEX "index_users_by_discord_id" ON "users" ("discord_id");
CREATE TABLE "session_rows" (
    "id" TEXT NOT NULL,
    "data" BYTEA NOT NULL,
    "expiry_unix" BIGINT NOT NULL,
    PRIMARY KEY ("id")
);
