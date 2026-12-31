-- For the database that is there already. Once, before the new worker.js: wrangler d1 execute aphelion-names --remote --file fall.sql
-- The leaderboard of Cosmillion, the game for when there is no internet. Only people who chose to be on it, and gone when they leave it or delete their name.
CREATE TABLE IF NOT EXISTS falls (
  no INTEGER PRIMARY KEY REFERENCES people(no) ON DELETE CASCADE,
  points INTEGER NOT NULL,              -- all of them together. Of two computers, the better one
  answers INTEGER NOT NULL,             -- how many questions that took
  best INTEGER NOT NULL                 -- the best round
);
CREATE INDEX IF NOT EXISTS falls_points ON falls(points);
