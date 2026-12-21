ALTER TABLE "ttcore_profiles" RENAME COLUMN "line1" TO "name";
ALTER TABLE "ttcore_profiles" ALTER COLUMN "line2" DROP NOT NULL;
ALTER TABLE "ttcore_profiles" RENAME COLUMN "line2" TO "handle";
ALTER TABLE "ttcore_profiles" ADD COLUMN "avatar_url" TEXT;
CREATE UNIQUE INDEX "index_ttcore_profiles_by_name" ON "ttcore_profiles" ("name");
