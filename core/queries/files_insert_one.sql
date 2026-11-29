INSERT INTO
  files (id, path, size)
VALUES
  (?, ?, ?)
ON CONFLICT (path) DO UPDATE
SET
  path = excluded.path
RETURNING
  *