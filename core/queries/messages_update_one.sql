UPDATE messages
SET
  text = COALESCE(?, text),
  updated_at = ?
WHERE
  id = ?
RETURNING
  id,
  created_at,
  updated_at,
  text,
  COALESCE(
    (
      SELECT
        json_group_array(
          json_object(
            'id',
            a.id,
            'name',
            a.name,
            'file',
            json_object('id', f.id, 'path', f.path, 'size', f.size)
          )
        )
      FROM
        attachments a
        JOIN files f ON f.id = a.file_id
      WHERE
        a.message_id = messages.id
    ),
    json_array()
  ) AS "attachments!: _"