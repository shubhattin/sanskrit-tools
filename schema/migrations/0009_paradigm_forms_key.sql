-- paradigm_forms: key (form_slp1, paradigm_id) instead of (paradigm_id, form_slp1).
-- Form first, the key serves every lookup by form, so paradigm_forms_form_idx goes;
-- a small index on paradigm_id keeps the ON DELETE CASCADE from paradigms fast.
--
-- The new indexes are built first and the key then adopts its index, so the swap
-- itself is catalog-only. On a populated database, build them beforehand without
-- blocking reads (CONCURRENTLY cannot run in drizzle's migration transaction):
--   CREATE UNIQUE INDEX CONCURRENTLY "paradigm_forms_form_slp1_paradigm_id_pk" ON "paradigm_forms" ("form_slp1","paradigm_id");
--   CREATE INDEX CONCURRENTLY "paradigm_forms_paradigm_idx" ON "paradigm_forms" ("paradigm_id");
-- A failed CONCURRENTLY build leaves an invalid index behind: drop it and build again.
DO $$ BEGIN
  IF EXISTS (SELECT 1 FROM pg_index WHERE indrelid = 'paradigm_forms'::regclass AND NOT indisvalid) THEN
    RAISE EXCEPTION 'paradigm_forms has an invalid index (failed CREATE INDEX CONCURRENTLY): drop it first';
  END IF;
END $$;--> statement-breakpoint
CREATE UNIQUE INDEX IF NOT EXISTS "paradigm_forms_form_slp1_paradigm_id_pk" ON "paradigm_forms" USING btree ("form_slp1","paradigm_id");--> statement-breakpoint
CREATE INDEX IF NOT EXISTS "paradigm_forms_paradigm_idx" ON "paradigm_forms" USING btree ("paradigm_id");--> statement-breakpoint
ALTER TABLE "paradigm_forms" DROP CONSTRAINT "paradigm_forms_paradigm_id_form_slp1_pk";--> statement-breakpoint
ALTER TABLE "paradigm_forms" ADD CONSTRAINT "paradigm_forms_form_slp1_paradigm_id_pk" PRIMARY KEY USING INDEX "paradigm_forms_form_slp1_paradigm_id_pk";--> statement-breakpoint
DROP INDEX "paradigm_forms_form_idx";
