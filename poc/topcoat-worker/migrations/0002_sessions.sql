CREATE TABLE poc_sessions (
    token_hash BLOB PRIMARY KEY NOT NULL CHECK (length(token_hash) = 32),
    user_id INTEGER NOT NULL,
    expires_at_ms REAL NOT NULL,
    created_at_ms REAL NOT NULL
);

CREATE INDEX idx_poc_sessions_user_id
    ON poc_sessions (user_id);

CREATE INDEX idx_poc_sessions_expires_at
    ON poc_sessions (expires_at_ms);

CREATE TABLE poc_user_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL,
    name TEXT NOT NULL,
    created_at_ms REAL NOT NULL
);

CREATE INDEX idx_poc_user_items_user_id_id
    ON poc_user_items (user_id, id DESC);
