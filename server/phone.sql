-- For the iPhone app 1.2, once, before the new worker.js goes online: npx wrangler d1 execute aphelion-names --remote --file phone.sql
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
