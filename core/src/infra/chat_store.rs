use sqlx::SqlitePool;

use crate::domain::chat::ChatModel;
use crate::domain::id::IdModel;
use crate::domain::message::MessageModel;
use crate::infra::error::Result;

pub struct ChatStore {
    db: SqlitePool,
}

impl ChatStore {
    pub fn new(db: SqlitePool) -> Self {
        Self { db }
    }

    pub async fn select(
        &self,
        last_message_id_cursor: Option<IdModel>,
        desc: bool,
        limit: usize,
    ) -> Result<Vec<ChatModel>> {
        let limit = i64::try_from(limit).expect("Limit should be less than i64::MAX");

        let chats = if desc {
            let last_message_id_cursor = last_message_id_cursor.unwrap_or(IdModel::from(i64::MAX));
            sqlx::query_as!(
                ChatRow,
                r#"
SELECT
  c.id AS "id!",
  c.name AS "name!",
  json_object(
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
  ) AS "last_message: _"
FROM
  chats c
  LEFT JOIN messages m ON m.id = c.last_message_id
  LEFT JOIN attachments a ON a.message_id = m.id
  LEFT JOIN files f ON f.id = a.file_id
WHERE
  c.last_message_id < ?
GROUP BY
  c.id
ORDER BY
  c.last_message_id DESC
LIMIT
  ?"#,
                last_message_id_cursor,
                limit
            )
            .fetch_all(&self.db)
            .await?
        } else {
            let last_message_id_cursor = last_message_id_cursor.unwrap_or(IdModel::from(-1_i64));
            sqlx::query_as!(
                ChatRow,
                r#"
SELECT
  c.id AS "id!",
  c.name AS "name!",
  json_object(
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
  ) AS "last_message: _"
FROM
  chats c
  LEFT JOIN messages m ON m.id = c.last_message_id
  LEFT JOIN attachments a ON a.message_id = m.id
  LEFT JOIN files f ON f.id = a.file_id
WHERE
  c.last_message_id > ?
GROUP BY
  c.id
ORDER BY
  c.last_message_id ASC
LIMIT
  ?"#,
                last_message_id_cursor,
                limit
            )
            .fetch_all(&self.db)
            .await?
        };

        Ok(chats.into_iter().map(ChatRow::into_model).collect())
    }

    pub async fn find(&self, id: IdModel) -> Result<Option<ChatModel>> {
        let chat = sqlx::query_as!(
            ChatRow,
            r#"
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
  c.id = ?
GROUP BY
  m.id
LIMIT
  1"#,
            id
        )
        .fetch_optional(&self.db)
        .await?;

        Ok(chat.map(ChatRow::into_model))
    }

    pub async fn insert(
        &self,
        id: IdModel,
        name: String,
        last_message: Option<MessageModel>,
    ) -> Result<ChatModel> {
        sqlx::query!(
            "INSERT INTO chats (id, name, last_message_id) VALUES (?, ?, ?)",
            id,
            name,
            last_message.as_ref().map(|m| m.id)
        )
        .execute(&self.db)
        .await?;

        Ok(ChatModel {
            id,
            name,
            last_message,
        })
    }

    #[allow(clippy::option_option)]
    pub async fn update(
        &self,
        id: IdModel,
        name: Option<String>,
        last_message: Option<Option<MessageModel>>,
    ) -> Result<Option<ChatModel>> {
        let mut tx = self.db.begin().await?;

        let exists = sqlx::query_scalar!("SELECT EXISTS(SELECT 1 FROM chats WHERE id = ?)", id)
            .fetch_one(&mut *tx)
            .await?;

        if exists == 0 {
            return Ok(None);
        }

        if let Some(name) = name {
            sqlx::query!("UPDATE chats SET name = ? WHERE id = ?", name, id)
                .execute(&mut *tx)
                .await?;
        }

        if let Some(last_message) = last_message {
            sqlx::query!(
                "UPDATE chats SET last_message_id = ? WHERE id = ?",
                last_message.map(|m| m.id),
                id
            )
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        self.find(id).await
    }

    pub async fn delete(&self, id: IdModel) -> Result<bool> {
        let result = sqlx::query!("DELETE FROM chats WHERE id = ?", id)
            .execute(&self.db)
            .await?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn exists(&self, id: IdModel) -> Result<bool> {
        let exists = sqlx::query_scalar!("SELECT EXISTS(SELECT 1 FROM chats WHERE id = ?)", id)
            .fetch_one(&self.db)
            .await?;

        Ok(exists != 0)
    }
}

struct ChatRow {
    id: IdModel,
    name: String,
    last_message: Option<String>,
}

impl ChatRow {
    fn into_model(self) -> ChatModel {
        let last_message = self.last_message.map(|json| {
            serde_json::from_str(&json)
                .unwrap_or_else(|e| panic!("Database should contain valid JSON {json}: {e}"))
        });

        ChatModel {
            id: self.id,
            name: self.name,
            last_message,
        }
    }
}
