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
  OR c.last_message_id > ?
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::datetime::DateTimeModel;
    use chrono::{TimeZone, Utc};
    use sqlx::sqlite::SqlitePoolOptions;

    async fn setup() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!().run(&pool).await.unwrap();
        pool
    }

    fn dt(year: i32, month: u32, day: u32) -> DateTimeModel {
        DateTimeModel(Utc.with_ymd_and_hms(year, month, day, 0, 0, 0).unwrap())
    }

    async fn seed_chat(pool: &SqlitePool, id: IdModel, name: &str) {
        sqlx::query("INSERT INTO chats (id, name) VALUES (?, ?)")
            .bind(id)
            .bind(name)
            .execute(pool)
            .await
            .unwrap();
    }

    async fn seed_message(
        pool: &SqlitePool,
        id: IdModel,
        chat_id: IdModel,
        text: &str,
        created_at: DateTimeModel,
    ) {
        sqlx::query(
            "INSERT INTO messages (id, chat_id, created_at, updated_at, text) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(chat_id)
        .bind(&created_at)
        .bind(&created_at)
        .bind(text)
        .execute(pool)
        .await
        .unwrap();
    }

    async fn get_message(pool: &SqlitePool, msg_id: IdModel, chat_id: IdModel) -> MessageModel {
        let store = ChatStore::new(pool.clone());
        let msg = store
            .find(chat_id)
            .await
            .unwrap()
            .unwrap()
            .last_message
            .unwrap();
        assert_eq!(msg.id, msg_id);
        msg
    }

    #[tokio::test]
    async fn insert_without_message() {
        let pool = setup().await;
        let store = ChatStore::new(pool);
        let chat = store
            .insert(IdModel::from(1_u64), "test".into(), None)
            .await
            .unwrap();
        assert_eq!(chat.name, "test");
        assert!(chat.last_message.is_none());
    }

    #[tokio::test]
    async fn insert_with_message() {
        let pool = setup().await;
        let chat_id = IdModel::from(1_u64);
        let msg_id = IdModel::from(10_u64);
        seed_chat(&pool, chat_id, "test").await;
        seed_message(&pool, msg_id, chat_id, "hello", dt(2024, 1, 1)).await;
        let msg = get_message(&pool, msg_id, chat_id).await;
        let store = ChatStore::new(pool);
        let chat = store
            .insert(IdModel::from(2_u64), "other".into(), Some(msg))
            .await
            .unwrap();
        assert_eq!(chat.last_message.unwrap().text, "hello");
    }

    #[tokio::test]
    async fn find_existing() {
        let pool = setup().await;
        let chat_id = IdModel::from(1_u64);
        let msg_id = IdModel::from(10_u64);
        seed_chat(&pool, chat_id, "test").await;
        seed_message(&pool, msg_id, chat_id, "hi", dt(2024, 1, 1)).await;
        let store = ChatStore::new(pool);
        let found = store.find(chat_id).await.unwrap().unwrap();
        assert_eq!(found.name, "test");
        assert_eq!(found.last_message.unwrap().text, "hi");
    }

    #[tokio::test]
    async fn find_missing() {
        let pool = setup().await;
        let store = ChatStore::new(pool);
        assert!(store.find(IdModel::from(999_u64)).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn select_asc() {
        let pool: sqlx::Pool<sqlx::Sqlite> = setup().await;
        seed_chat(&pool, IdModel::from(1_u64), "first").await;
        seed_message(
            &pool,
            IdModel::from(10_u64),
            IdModel::from(1_u64),
            "a",
            dt(2024, 1, 1),
        )
        .await;
        seed_chat(&pool, IdModel::from(2_u64), "second").await;
        seed_message(
            &pool,
            IdModel::from(20_u64),
            IdModel::from(2_u64),
            "b",
            dt(2024, 1, 2),
        )
        .await;
        seed_chat(&pool, IdModel::from(3_u64), "third").await;
        seed_message(
            &pool,
            IdModel::from(30_u64),
            IdModel::from(3_u64),
            "c",
            dt(2024, 1, 3),
        )
        .await;
        let store = ChatStore::new(pool);
        let chats = store.select(None, false, 10).await.unwrap();
        assert_eq!(chats.len(), 3);
        assert_eq!(chats[0].name, "first");
        assert_eq!(chats[2].name, "third");
    }

    #[tokio::test]
    async fn select_desc() {
        let pool = setup().await;
        seed_chat(&pool, IdModel::from(1_u64), "first").await;
        seed_message(
            &pool,
            IdModel::from(10_u64),
            IdModel::from(1_u64),
            "a",
            dt(2024, 1, 1),
        )
        .await;
        seed_chat(&pool, IdModel::from(2_u64), "second").await;
        seed_message(
            &pool,
            IdModel::from(20_u64),
            IdModel::from(2_u64),
            "b",
            dt(2024, 1, 2),
        )
        .await;
        seed_chat(&pool, IdModel::from(3_u64), "third").await;
        seed_message(
            &pool,
            IdModel::from(30_u64),
            IdModel::from(3_u64),
            "c",
            dt(2024, 1, 3),
        )
        .await;
        let store = ChatStore::new(pool);
        let chats = store.select(None, true, 10).await.unwrap();
        assert_eq!(chats.len(), 3);
        assert_eq!(chats[0].name, "third");
        assert_eq!(chats[2].name, "first");
    }

    #[tokio::test]
    async fn select_with_cursor() {
        let pool = setup().await;
        seed_chat(&pool, IdModel::from(1_u64), "first").await;
        seed_message(
            &pool,
            IdModel::from(10_u64),
            IdModel::from(1_u64),
            "a",
            dt(2024, 1, 1),
        )
        .await;
        seed_chat(&pool, IdModel::from(2_u64), "second").await;
        seed_message(
            &pool,
            IdModel::from(20_u64),
            IdModel::from(2_u64),
            "b",
            dt(2024, 1, 2),
        )
        .await;
        seed_chat(&pool, IdModel::from(3_u64), "third").await;
        seed_message(
            &pool,
            IdModel::from(30_u64),
            IdModel::from(3_u64),
            "c",
            dt(2024, 1, 3),
        )
        .await;
        let store = ChatStore::new(pool);
        let chats = store
            .select(Some(IdModel::from(20_u64)), false, 10)
            .await
            .unwrap();
        assert_eq!(chats.len(), 1);
        assert_eq!(chats[0].name, "third");
    }

    #[tokio::test]
    async fn select_with_limit() {
        let pool = setup().await;
        seed_chat(&pool, IdModel::from(1_u64), "first").await;
        seed_message(
            &pool,
            IdModel::from(10_u64),
            IdModel::from(1_u64),
            "a",
            dt(2024, 1, 1),
        )
        .await;
        seed_chat(&pool, IdModel::from(2_u64), "second").await;
        seed_message(
            &pool,
            IdModel::from(20_u64),
            IdModel::from(2_u64),
            "b",
            dt(2024, 1, 2),
        )
        .await;
        let store = ChatStore::new(pool);
        let chats = store.select(None, false, 1).await.unwrap();
        assert_eq!(chats.len(), 1);
    }

    #[tokio::test]
    async fn select_empty() {
        let pool = setup().await;
        let store = ChatStore::new(pool);
        assert!(store.select(None, false, 10).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn update_name() {
        let pool = setup().await;
        let chat_id = IdModel::from(1_u64);
        seed_chat(&pool, chat_id, "old").await;
        seed_message(&pool, IdModel::from(10_u64), chat_id, "hi", dt(2024, 1, 1)).await;
        let store = ChatStore::new(pool);
        let updated = store
            .update(chat_id, Some("new".into()), None)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(updated.name, "new");
    }

    #[tokio::test]
    async fn update_last_message() {
        let pool = setup().await;
        let chat_id = IdModel::from(1_u64);
        let first_msg_id = IdModel::from(10_u64);
        let second_msg_id = IdModel::from(20_u64);
        seed_chat(&pool, chat_id, "test").await;
        seed_message(&pool, first_msg_id, chat_id, "hello", dt(2024, 1, 1)).await;
        seed_message(&pool, second_msg_id, chat_id, "world", dt(2024, 1, 2)).await;
        let msg = get_message(&pool, second_msg_id, chat_id).await;
        let store = ChatStore::new(pool.clone());
        sqlx::query("UPDATE chats SET last_message_id = ? WHERE id = ?")
            .bind(first_msg_id)
            .bind(chat_id)
            .execute(&pool)
            .await
            .unwrap();
        let updated = store
            .update(chat_id, None, Some(Some(msg)))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(updated.last_message.unwrap().text, "world");
    }

    #[tokio::test]
    async fn update_clear_last_message() {
        let pool = setup().await;
        let chat_id = IdModel::from(1_u64);
        seed_chat(&pool, chat_id, "test").await;
        seed_message(
            &pool,
            IdModel::from(10_u64),
            chat_id,
            "hello",
            dt(2024, 1, 1),
        )
        .await;
        let store = ChatStore::new(pool);
        let updated = store.update(chat_id, None, Some(None)).await.unwrap();
        assert!(updated.is_some());
    }

    #[tokio::test]
    async fn update_missing() {
        let pool = setup().await;
        let store = ChatStore::new(pool);
        assert!(
            store
                .update(IdModel::from(999_u64), Some("x".into()), None)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn delete_existing() {
        let pool = setup().await;
        let chat_id = IdModel::from(1_u64);
        seed_chat(&pool, chat_id, "test").await;
        let store = ChatStore::new(pool);
        assert!(store.delete(chat_id).await.unwrap());
        assert!(!store.exists(chat_id).await.unwrap());
    }

    #[tokio::test]
    async fn delete_missing() {
        let pool = setup().await;
        let store = ChatStore::new(pool);
        assert!(!store.delete(IdModel::from(999_u64)).await.unwrap());
    }

    #[tokio::test]
    async fn exists_true() {
        let pool = setup().await;
        let chat_id = IdModel::from(1_u64);
        seed_chat(&pool, chat_id, "test").await;
        let store = ChatStore::new(pool);
        assert!(store.exists(chat_id).await.unwrap());
    }

    #[tokio::test]
    async fn exists_false() {
        let pool = setup().await;
        let store = ChatStore::new(pool);
        assert!(!store.exists(IdModel::from(999_u64)).await.unwrap());
    }
}
