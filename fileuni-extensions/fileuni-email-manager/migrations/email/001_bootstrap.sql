CREATE TABLE IF NOT EXISTS yh_plg_email_bootstrap (
  id TEXT PRIMARY KEY,
  owner_user_id TEXT,
  sync_mode TEXT NOT NULL,
  storage_mode TEXT NOT NULL,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
