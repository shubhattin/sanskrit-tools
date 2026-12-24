CREATE TABLE "cheda_texts" (
	"id" text PRIMARY KEY NOT NULL,
	"user_id" text NOT NULL,
	"title" text NOT NULL,
	"text" text NOT NULL,
	"hash" varchar(64) NOT NULL,
	"words" integer NOT NULL,
	"lang" varchar(8) NOT NULL,
	"choices" jsonb DEFAULT '{}'::jsonb NOT NULL,
	"pinned" boolean DEFAULT false NOT NULL,
	"created_at" timestamp with time zone DEFAULT now() NOT NULL,
	"updated_at" timestamp with time zone DEFAULT now() NOT NULL
);
--> statement-breakpoint
CREATE UNIQUE INDEX "cheda_texts_user_hash_idx" ON "cheda_texts" USING btree ("user_id","hash");--> statement-breakpoint
CREATE INDEX "cheda_texts_user_updated_idx" ON "cheda_texts" USING btree ("user_id","updated_at");