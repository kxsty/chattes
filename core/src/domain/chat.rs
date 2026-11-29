use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::domain::{id::IdModel, message::MessageModel};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatModel {
    pub id: IdModel,
    pub name: String,
    pub last_message: Option<MessageModel>,
}

impl PartialEq for ChatModel {
    fn eq(&self, other: &Self) -> bool {
        self.id.eq(&other.id)
    }
}

impl Eq for ChatModel {}

impl PartialOrd for ChatModel {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ChatModel {
    fn cmp(&self, other: &Self) -> Ordering {
        self.last_message
            .cmp(&other.last_message)
            .then(self.id.cmp(&other.id))
    }
}
