use std::path::PathBuf;

use chrono::Utc;
use serde::Deserialize;
use sqlx::{QueryBuilder, SqlitePool};

use crate::domain::attachment::AttachmentModel;
use crate::domain::datetime::DateTimeModel;
use crate::domain::file::FileModel;
use crate::domain::id::IdModel;
use crate::domain::message::MessageModel;
use crate::infra::error::Result;

pub struct MessageStore {
    db: SqlitePool,
}

impl MessageStore {
    pub const fn new(db: SqlitePool) -> Self {
        Self { db }
    }

    pub async fn select(
        &self,
        chat_id: IdModel,
        id_cursor: Option<IdModel>,
        limit: usize,
        desc: bool,
    ) -> Result<Vec<MessageModel>> {
        let limit = i64::try_from(limit).expect("Limit should be less than i64::MAX");

        let messages = if desc {
            let id_cursor = id_cursor.unwrap_or(IdModel::from(i64::MAX));
            sqlx::query_as!(
                MessageRow,
                r#"
SELECT
  m.id AS "id!",
  m.created_at,
  m.updated_at,
  m.text,
  json_group_array (
    json_object (
      'id',
      a.id,
      'name',
      a.name,
      'file',
      json_object ('id', f.id, 'path', f.path, 'size', f.size)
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
  ?"#,
                chat_id,
                id_cursor,
                limit
            )
            .fetch_all(&self.db)
            .await?
        } else {
            let id_cursor = id_cursor.unwrap_or(IdModel::from(-1_i64));
            sqlx::query_as!(
                MessageRow,
                r#"
SELECT
  m.id AS "id!",
  m.created_at,
  m.updated_at,
  m.text,
  json_group_array (
    json_object (
      'id',
      a.id,
      'name',
      a.name,
      'file',
      json_object ('id', f.id, 'path', f.path, 'size', f.size)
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
  AND m.id > ?
GROUP BY
  m.id
ORDER BY
  m.id ASC
LIMIT
  ?"#,
                chat_id,
                id_cursor,
                limit
            )
            .fetch_all(&self.db)
            .await?
        };

        let messages = messages.into_iter().map(MessageRow::into_model).collect();

        Ok(messages)
    }

    pub async fn find(&self, id: IdModel) -> Result<Option<MessageModel>> {
        let message = sqlx::query_as!(
            MessageRow,
            r#"
SELECT
  m.id AS "id!",
  m.created_at AS "created_at!",
  m.updated_at AS "updated_at!",
  m.text AS "text!",
  json_group_array (
    json_object (
      'id',
      a.id,
      'name',
      a.name,
      'file',
      json_object ('id', f.id, 'path', f.path, 'size', f.size)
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
  m.id = ?
GROUP BY
  m.id
LIMIT
  1"#,
            id
        )
        .fetch_optional(&self.db)
        .await?;

        let message = message.map(MessageRow::into_model);

        Ok(message)
    }

    pub async fn insert(
        &self,
        id: IdModel,
        chat_id: IdModel,
        created_at: DateTimeModel,
        text: String,
        attachments: Vec<AttachmentModel>,
    ) -> Result<MessageModel> {
        let mut tx = self.db.begin().await?;

        sqlx::query!(
            "INSERT INTO messages (id, chat_id, created_at, updated_at, text) VALUES (?, ?, ?, ?, ?)",
            id,
            chat_id,
            &created_at,
            &created_at,
            &text
        ).execute(&mut *tx).await?;

        let message = MessageModel {
            id,
            text,
            created_at: created_at.clone(),
            updated_at: created_at,
            attachments,
        };

        if message.attachments.is_empty() {
            tx.commit().await?;
            return Ok(message);
        }

        let mut query_builder =
            QueryBuilder::new("INSERT INTO attachments (id, message_id, file_id, name)");

        query_builder.push_values(&message.attachments, |mut b, att| {
            b.push_bind(att.id)
                .push_bind(id)
                .push_bind(att.file.id)
                .push_bind(&att.name);
        });

        let query = query_builder.build();
        query.execute(&mut *tx).await?;

        tx.commit().await?;
        Ok(message)
    }

    pub async fn update(&self, id: IdModel, text: Option<String>) -> Result<Option<MessageModel>> {
        if text.is_none() {
            return self.find(id).await;
        }

        let updated_at = Utc::now();

        let message = sqlx::query_as!(
            MessageRow,
            r#"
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
        json_group_array (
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
    json_array ()
  ) AS "attachments!: _""#,
            text,
            updated_at,
            id
        )
        .fetch_optional(&self.db)
        .await?;

        Ok(message.map(MessageRow::into_model))
    }

    pub async fn delete(&self, id: IdModel) -> Result<Option<MessageModel>> {
        let message = sqlx::query_as!(
            MessageRow,
            r#"
DELETE FROM messages
WHERE
  id = ?
RETURNING
  id AS "id!",
  created_at,
  updated_at,
  text,
  COALESCE(
    (
      SELECT
        json_group_array (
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
    json_array ()
  ) AS "attachments!: _""#,
            id
        )
        .fetch_optional(&self.db)
        .await?;

        Ok(message.map(MessageRow::into_model))
    }
}

struct MessageRow {
    id: IdModel,
    created_at: DateTimeModel,
    updated_at: DateTimeModel,
    text: String,
    attachments: String,
}

impl MessageRow {
    fn into_model(self) -> MessageModel {
        let attachments = serde_json::from_str::<Vec<AttachmentRow>>(&self.attachments)
            .expect("Database should contain valid JSON");

        MessageModel {
            id: self.id,
            created_at: self.created_at,
            updated_at: self.updated_at,
            text: self.text,
            attachments: attachments
                .into_iter()
                .map(AttachmentRow::into_model)
                .collect(),
        }
    }
}

#[derive(Deserialize)]
struct AttachmentRow {
    id: IdModel,
    file_id: IdModel,
    file_path: String,
    file_size: i64,
    name: String,
}

impl AttachmentRow {
    fn into_model(self) -> AttachmentModel {
        AttachmentModel {
            id: self.id,
            file: FileModel {
                id: self.file_id,
                path: PathBuf::from(self.file_path),
                size: self.file_size.cast_unsigned(),
            },
            name: self.name,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::chat_store::ChatStore;

    #[tokio::test]
    async fn message_store_select() {
        let db = db().await;
        let ms = ms(db.clone());
        let cs = cs(db);
        let chat_id = IdModel::from(0_u64);
        cs.insert(chat_id, "Chat name".to_owned(), None)
            .await
            .unwrap();

        for j in 0..10_u64 {
            let id = IdModel::from(j);
            let created_at = DateTimeModel(Utc::now());
            let text = "Insert text".to_owned();
            let attachments = Vec::default();

            ms.insert(
                id,
                chat_id,
                created_at.clone(),
                text.clone(),
                attachments.clone(),
            )
            .await
            .unwrap();
        }

        let messages_asc = ms
            .select(chat_id, None, i64::MAX as usize, false)
            .await
            .unwrap();

        let messages_desc = ms
            .select(chat_id, None, i64::MAX as usize, true)
            .await
            .unwrap();

        assert_eq!(messages_asc.len(), messages_desc.len());

        for (a, b) in messages_asc.iter().zip(messages_desc.iter().rev()) {
            assert_eq!(a, b);
        }
    }

    #[tokio::test]
    async fn test_message_store_insert_message() {
        let db = db().await;
        let ms = ms(db.clone());
        let cs = cs(db);
        let chat_id = IdModel::from(0_u64);
        cs.insert(chat_id, "Chat name".to_owned(), None)
            .await
            .unwrap();

        let id = IdModel::from(0_u64);
        let created_at = DateTimeModel(Utc::now());
        let text = "Insert text".to_owned();
        let attachments = Vec::default();

        let message = ms
            .insert(
                id,
                chat_id,
                created_at.clone(),
                text.clone(),
                attachments.clone(),
            )
            .await
            .unwrap();

        assert_eq!(message.id, id);
        assert_eq!(message.created_at, created_at);
        assert_eq!(message.updated_at, created_at);
        assert_eq!(message.text, text);
        assert_eq!(message.attachments, attachments);
    }

    #[tokio::test]
    async fn test_message_store_update_message() {
        let db = db().await;
        let ms = ms(db.clone());
        let cs = cs(db);
        let chat_id = IdModel::from(0_u64);
        cs.insert(chat_id, "Chat name".to_owned(), None)
            .await
            .unwrap();

        let id = IdModel::from(0_u64);
        let created_at = DateTimeModel(Utc::now());
        let text = "Insert text".to_owned();
        let attachments = Vec::default();

        ms.insert(
            id,
            chat_id,
            created_at.clone(),
            text.clone(),
            attachments.clone(),
        )
        .await
        .unwrap();

        let updated_text = "Update text".to_owned();
        let message = ms
            .update(id, Some(updated_text.clone()))
            .await
            .unwrap()
            .unwrap();

        assert_eq!(message.id, id);
        assert_eq!(message.created_at, created_at);
        assert_ne!(message.updated_at, created_at);
        assert_eq!(message.text, updated_text);
        assert_eq!(message.attachments, attachments);
    }

    #[tokio::test]
    async fn test_message_store_find_message() {
        let db = db().await;
        let ms = ms(db.clone());
        let cs = cs(db);
        let chat_id = IdModel::from(0_u64);
        cs.insert(chat_id, "Chat name".to_owned(), None)
            .await
            .unwrap();

        let id = IdModel::from(0_u64);
        let created_at = DateTimeModel(Utc::now());
        let text = "Insert text".to_owned();
        let attachments = Vec::default();

        ms.insert(
            id,
            chat_id,
            created_at.clone(),
            text.clone(),
            attachments.clone(),
        )
        .await
        .unwrap();

        let updated_text = "Update text".to_owned();
        ms.update(id, Some(updated_text.clone())).await.unwrap();

        let message = ms.find(id).await.unwrap().unwrap();

        assert_eq!(message.id, id);
        assert_eq!(message.created_at, created_at);
        assert_ne!(message.updated_at, created_at);
        assert_eq!(message.text, updated_text);
        assert_eq!(message.attachments, attachments);
    }

    #[tokio::test]
    async fn test_message_store_delete_messages() {
        let db = db().await;
        let ms = ms(db.clone());
        let cs = cs(db);
        let chat_id = IdModel::from(0_u64);
        cs.insert(chat_id, "Chat name".to_owned(), None)
            .await
            .unwrap();

        for j in 0..10_u64 {
            let id = IdModel::from(j);
            let created_at = DateTimeModel(Utc::now());
            let text = "Insert text".to_owned();
            let attachments = Vec::default();

            ms.insert(
                id,
                chat_id,
                created_at.clone(),
                text.clone(),
                attachments.clone(),
            )
            .await
            .unwrap();
        }

        let messages = ms
            .select(chat_id, None, i64::MAX as usize, false)
            .await
            .unwrap();

        for message in messages {
            assert_eq!(message, ms.delete(message.id).await.unwrap().unwrap());
        }

        let messages = ms
            .select(chat_id, None, i64::MAX as usize, false)
            .await
            .unwrap();

        assert_eq!(messages.len(), 0);
    }

    fn ms(db: SqlitePool) -> MessageStore {
        MessageStore::new(db)
    }

    fn cs(db: SqlitePool) -> ChatStore {
        ChatStore::new(db)
    }

    async fn db() -> SqlitePool {
        let db = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!().run(&db).await.unwrap();

        db
    }
}
