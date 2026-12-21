CREATE TABLE "ttcore_clips" (
    "id" TEXT NOT NULL,
    "created_by_id" TEXT NOT NULL,
    "video_id" TEXT NOT NULL,
    "url" TEXT NOT NULL,
    "title" TEXT NOT NULL,
    "selected" BOOLEAN NOT NULL,
    "created_at" TIMESTAMPTZ(6) NOT NULL,
    "overridden_profile_data_id" TEXT,
    "songs" TEXT[] NOT NULL,
    "thumbnail" BYTEA,
    "note" TEXT,
    PRIMARY KEY ("id")
);
CREATE INDEX "index_ttcore_clips_by_created_by_id" ON "ttcore_clips" ("created_by_id");
CREATE INDEX "index_ttcore_clips_by_video_id" ON "ttcore_clips" ("video_id");
CREATE UNIQUE INDEX "index_ttcore_clips_by_url" ON "ttcore_clips" ("url");
CREATE INDEX "index_ttcore_clips_by_overridden_profile_data_id" ON "ttcore_clips" ("overridden_profile_data_id");
CREATE TABLE "ttcore_profiles" (
    "id" TEXT NOT NULL,
    "line1" TEXT NOT NULL,
    "line2" TEXT NOT NULL,
    PRIMARY KEY ("id")
);
CREATE TABLE "ttcore_videos" (
    "id" TEXT NOT NULL,
    "title" TEXT NOT NULL,
    "submissions_open" BOOLEAN NOT NULL,
    "created_at" TIMESTAMPTZ(6) NOT NULL,
    "message" TEXT,
    "message_updated_at" TIMESTAMPTZ(6),
    "hidden" BOOLEAN,
    PRIMARY KEY ("id")
);
CREATE UNIQUE INDEX "index_ttcore_videos_by_title" ON "ttcore_videos" ("title");
