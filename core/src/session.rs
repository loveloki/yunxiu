use crate::llm::Message;

/// 单次对话的数据
#[derive(Debug, Default)]
pub struct Session {
    messages: Vec<Message>,
}

impl Session {
    pub fn new() -> Self {
        Self {
            messages: Vec::new(),
        }
    }

    /// 获取所有消息
    pub fn messages(&self) -> &Vec<Message> {
        &self.messages
    }

    /// 添加一条新的消息
    pub fn add_message(&mut self, message: Message) {
        self.messages.push(message);
    }
}
