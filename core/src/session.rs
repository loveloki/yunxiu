use crate::llm::Message;

/// 单次对话的数据
#[derive(Debug, Default)]
pub struct Session {
    messages: Vec<Message>,
    last_failed_message: Option<Message>,
}

impl Session {
    pub fn new() -> Self {
        Self {
            messages: Vec::new(),
            last_failed_message: None,
        }
    }

    /// 获取所有消息
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    /// 添加一条新的消息
    pub fn add_message(&mut self, message: Message) {
        self.messages.push(message);
    }

    /// 移除最后一条信息并返回
    pub fn pop_message(&mut self) -> Option<Message> {
        self.messages.pop()
    }

    /// 获取上一次失败的消息
    /// 当新的消息处理成功后会清理上次失败的消息
    pub fn last_failed_message(&self) -> Option<&Message> {
        self.last_failed_message.as_ref()
    }

    /// 设置上一次失败的消息，可以设置为 None
    pub fn set_last_failed_message(&mut self, message: Option<Message>) {
        self.last_failed_message = message
    }
}
