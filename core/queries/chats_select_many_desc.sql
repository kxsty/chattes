SELECT
  c.id AS "id!",
  c.name AS "name!",
  CASE
    WHEN m.id IS NOT NULL THEN json_object(
      'id',
      m.id,
      'created_at',
      m.created_at,
      'updated_at',
      m.updated_at,
      'text',
      m.text,
      'attachments',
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
      )
    )
  END AS "last_message: _"
FROM
  chats c
  LEFT JOIN messages m ON m.id = c.last_message_id
  LEFT JOIN attachments a ON a.message_id = m.id
  LEFT JOIN files f ON f.id = a.file_id
WHERE
  c.last_message_id IS NULL
  OR c.last_message_id < ?
GROUP BY
  c.id
ORDER BY
  c.last_message_id DESC
LIMIT
  ?