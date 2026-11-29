SELECT
  m.id AS "id!",
  m.created_at,
  m.updated_at,
  m.text,
  json_group_array(
    json_object(
      'id',
      a.id,
      'name',
      a.name,
      'file',
      json_object('id', f.id, 'path', f.path, 'size', f.size)
    )
  ) FILTER (
    WHERE
      a.id IS NOT NULL
  ) AS "attachments!: _"
FROM
  messages m
  LEFT JOIN attachments a ON a.message_id = m.id
  LEFT JOIN files f ON f.id = a.file_id
WHERE
  m.chat_id = ?
  AND m.id < ?
GROUP BY
  m.id
ORDER BY
  m.id DESC
LIMIT
  ?