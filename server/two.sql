-- Aphelion Two, once, for the database that was there before it: npx wrangler d1 execute aphelion-names --remote --file two.sql
ALTER TABLE people ADD COLUMN face TEXT NOT NULL DEFAULT '';
ALTER TABLE people ADD COLUMN badges TEXT NOT NULL DEFAULT '';
ALTER TABLE people ADD COLUMN type TEXT NOT NULL DEFAULT '';
