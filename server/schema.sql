-- Everything Aphelion's server keeps. No email, no password, no IP address, and not who invited whom.
CREATE TABLE IF NOT EXISTS people (
  no INTEGER PRIMARY KEY AUTOINCREMENT, -- the member number. A number is never given out twice
  name TEXT NOT NULL UNIQUE,
  code TEXT NOT NULL UNIQUE,            -- a hash of the recovery code. The code itself is only on your computer
  invited INTEGER NOT NULL DEFAULT 0,   -- how many, not who
  joined TEXT NOT NULL                  -- the month, like 2026-12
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
