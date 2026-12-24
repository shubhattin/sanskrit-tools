ALTER TYPE "public"."lang" ADD VALUE 'kn';--> statement-breakpoint
CREATE TABLE "ai_cache" (
	"key" text PRIMARY KEY NOT NULL,
	"kind" varchar(32) NOT NULL,
	"model" text NOT NULL,
	"response" jsonb NOT NULL,
	"created_at" timestamp with time zone DEFAULT now() NOT NULL
);
--> statement-breakpoint
CREATE INDEX "ai_cache_created_at_idx" ON "ai_cache" USING btree ("created_at");