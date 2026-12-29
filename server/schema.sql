-- Everything Aphelion's server keeps. No password, no IP address, and not who invited whom. A mail address only in a report, if the person who sent it wants an answer.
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
  type TEXT NOT NULL DEFAULT '',        -- what Aphelion Wrapped said, when you show that badge
  seen TEXT NOT NULL DEFAULT ''         -- the last day Aphelion asked for this name, like 2026-12-26. Never shown to anyone. Empty for an iPhone, which isn't counted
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
-- Names that someone said something about. Read by the owner in the dashboard, and gone when they are answered or the name is deleted.
CREATE TABLE IF NOT EXISTS reports (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  no INTEGER NOT NULL,                  -- whose name
  name TEXT NOT NULL,                   -- the name as it was then
  why TEXT NOT NULL,                    -- hate, rude, pretend, private, illegal or other
  note TEXT NOT NULL DEFAULT '',
  email TEXT NOT NULL DEFAULT '',       -- only if the person who reported wants an answer
  at INTEGER NOT NULL,
  told INTEGER NOT NULL DEFAULT 0       -- the dashboard has told the owner, and has mailed that the report arrived
);
CREATE INDEX IF NOT EXISTS reports_no ON reports(no);
-- Names the owner has taken away. Nobody can have them again.
CREATE TABLE IF NOT EXISTS removed (
  name TEXT PRIMARY KEY,
  why TEXT NOT NULL,                    -- the reason, in words. The person who had the name can read it in Aphelion
  code TEXT NOT NULL DEFAULT '',        -- the same hash of the recovery code as in people. Emptied after six months
  at INTEGER NOT NULL
);
-- The hashed keys that belonged to a removed name, so their devices can say what happened. Deleted after six months.
CREATE TABLE IF NOT EXISTS gone (key TEXT PRIMARY KEY, name TEXT NOT NULL, at INTEGER NOT NULL);
-- No. 1 is the owner's, so everyone else begins at 2.
INSERT INTO sqlite_sequence (name, seq) SELECT 'people', 1 WHERE NOT EXISTS (SELECT 1 FROM sqlite_sequence WHERE name = 'people');
