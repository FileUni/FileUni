CREATE TABLE IF NOT EXISTS yh_plg_chat_bootstrap (
  id TEXT PRIMARY KEY,
  owner_user_id TEXT,
  transport_mode TEXT NOT NULL,
  persistence_mode TEXT NOT NULL,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
