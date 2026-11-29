PRAGMA foreign_keys = ON;

CREATE TABLE chats (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL,
  last_message_id INTEGER,
  FOREIGN KEY (last_message_id) REFERENCES messages (id) -- see trg_chats_last_message_deleted
);

CREATE TABLE messages (
  id INTEGER PRIMARY KEY,
  chat_id INTEGER NOT NULL,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  text TEXT NOT NULL,
  FOREIGN KEY (chat_id) REFERENCES chats (id) ON DELETE CASCADE
);

CREATE TABLE attachments (
  id INTEGER PRIMARY KEY,
  message_id INTEGER NOT NULL,
  file_id INTEGER NOT NULL,
  name TEXT NOT NULL,
  FOREIGN KEY (message_id) REFERENCES messages (id) ON DELETE CASCADE,
  FOREIGN KEY (file_id) REFERENCES files (id) ON DELETE RESTRICT
);

CREATE TABLE files (
  id INTEGER PRIMARY KEY,
  path TEXT NOT NULL UNIQUE,
  size INTEGER NOT NULL
);

CREATE INDEX idx_chats_last_message_id ON chats (last_message_id);

CREATE INDEX idx_messages_chat_id ON messages (chat_id);

CREATE INDEX idx_attachments_message_id ON attachments (message_id);

CREATE INDEX idx_attachments_file_id ON attachments (file_id);

CREATE TRIGGER trg_chats_last_message_inserted AFTER INSERT ON messages BEGIN
UPDATE chats
SET
  last_message_id = NEW.id
WHERE
  id = NEW.chat_id;

END;

CREATE TRIGGER trg_chats_last_message_deleted AFTER DELETE ON messages WHEN OLD.id = (
  SELECT
    last_message_id
  FROM
    chats
  WHERE
    id = OLD.chat_id
) BEGIN
UPDATE chats
SET
  last_message_id = (
    SELECT
      id
    FROM
      messages
    WHERE
      chat_id = OLD.chat_id
    ORDER BY
      id DESC
    LIMIT
      1
  )
WHERE
  id = OLD.chat_id;

END;