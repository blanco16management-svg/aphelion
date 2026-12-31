-- Everything Aphelion's server keeps. No email, no password, no IP address, and not who invited whom.
CREATE TABLE IF NOT EXISTS people (
  no INTEGER PRIMARY KEY AUTOINCREMENT, -- the member number. A number is never given out twice
  name TEXT NOT NULL UNIQUE,
  code TEXT NOT NULL UNIQUE,            -- a hash of the recovery code. The code itself is only on your computer
  invited INTEGER NOT NULL DEFAULT 0,   -- how many, not who
  joined TEXT NOT NULL,                 -- the month, like 2026-12
  rare INTEGER NOT NULL DEFAULT 0,      -- came with a rare code: any length, and a mark that everyone can see
  boss INTEGER NOT NULL DEFAULT 0,      -- makes the rare codes. Only one person does
  -- What you choose to show on your page. Empty until you do.
  face TEXT NOT NULL DEFAULT '',        -- which of Aphelion's pictures
  badges TEXT NOT NULL DEFAULT '',      -- which badges, like early,inviter
  type TEXT NOT NULL DEFAULT ''         -- what Aphelion Wrapped said, when you show that badge
);
-- The computers you use your name on. Each has a secret key of its own, and this is a hash of it.
CREATE TABLE IF NOT EXISTS keys (
  key TEXT PRIMARY KEY,
  no INTEGER NOT NULL REFERENCES people(no) ON DELETE CASCADE,
  at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS keys_no ON keys(no);
-- Computers that made a name once, so that one computer counts as one friend. A hash of a hash, and not whose it is.
CREATE TABLE IF NOT EXISTS computers (id TEXT PRIMARY KEY);
-- Rare codes. Each works once. The code itself was only shown when it was made, and this is a hash of it.
CREATE TABLE IF NOT EXISTS codes (
  code TEXT PRIMARY KEY,
  start TEXT NOT NULL,                  -- its first four characters, to tell them apart. With … behind them the owner chose it
  made INTEGER NOT NULL,
  boss INTEGER NOT NULL DEFAULT 0,      -- the one code that is for the owner
  used INTEGER                          -- the member number of the one who used it, or 0 when they have deleted their name
);
-- The leaderboard of Cosmillion, the game for when there is no internet. Only people who chose to be on it, and gone when they leave it or delete their name.
CREATE TABLE IF NOT EXISTS falls (
  no INTEGER PRIMARY KEY REFERENCES people(no) ON DELETE CASCADE,
  points INTEGER NOT NULL,              -- all of them together. Of two computers, the better one
  answers INTEGER NOT NULL,             -- how many questions that took
  best INTEGER NOT NULL                 -- the best round
);
CREATE INDEX IF NOT EXISTS falls_points ON falls(points);
-- No. 1 is the owner's, so everyone else begins at 2.
INSERT INTO sqlite_sequence (name, seq) SELECT 'people', 1 WHERE NOT EXISTS (SELECT 1 FROM sqlite_sequence WHERE name = 'people');
