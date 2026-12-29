-- Once, for the database that was there before it, and before the new worker.js goes online: npx wrangler d1 execute aphelion-names --remote --file seen.sql
ALTER TABLE people ADD COLUMN seen TEXT NOT NULL DEFAULT '';
