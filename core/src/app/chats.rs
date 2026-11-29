use std::sync::Arc;
use std::thread;

use crate::app::ID_GENERATOR;
use crate::app::dto::{Chat, CreateChat, DeleteChat, ListChats, ReadChat, UpdateChat};
use crate::app::error::Error::Validation;
use crate::app::error::Result;
use crate::domain::id::IdModel;
use crate::infra::chat_store::ChatStore;

#[derive(Clone)]
pub struct Chats {
    chat_store: Arc<ChatStore>,
}

impl Chats {
    pub(crate) fn new(chat_store: Arc<ChatStore>) -> Self {
        Self { chat_store }
    }

    pub async fn list(&self, request: ListChats) -> Result<Vec<Chat>> {
        let last_message_id_cursor = request.last_message_id_cursor.map(IdModel::from);

        let chats = self
            .chat_store
            .select_many(last_message_id_cursor, request.desc, request.limit as usize)
            .await?;
        let response = chats.into_iter().map(Chat::from).collect();

        Ok(response)
    }

    pub async fn read(&self, request: ReadChat) -> Result<Option<Chat>> {
        let id = IdModel::from(request.id);

        let chat = self.chat_store.select_one(id).await?;
        let response = chat.map(Chat::from);

        Ok(response)
    }

    pub async fn create(&self, request: CreateChat) -> Result<Chat> {
        let id = IdModel(ID_GENERATOR.next_id(|_| {
            thread::yield_now();
        }));

        if request.name.len() > u8::MAX as usize {
            return Err(Validation("Chat name too long".into()));
        }

        let chat = self.chat_store.insert(id, request.name, None).await?;
        let response = Chat::from(chat);

        Ok(response)
    }

    pub async fn update(&self, request: UpdateChat) -> Result<Option<Chat>> {
        let id = IdModel::from(request.id);

        let chat = self.chat_store.update(id, request.name, None).await?;
        let response = chat.map(Chat::from);

        Ok(response)
    }

    pub async fn delete(&self, request: DeleteChat) -> Result<bool> {
        let id = IdModel::from(request.id);

        let response = self.chat_store.delete(id).await?;

        Ok(response)
    }
}
