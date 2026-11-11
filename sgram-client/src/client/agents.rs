use crate::Client;
use crate::message::InputMessage;
use crate::update::Update;
use sgram_session::types::PeerRef;

/// A coordinator for multi-agent architectures over Telegram.
///
/// This allows bots to communicate structured data with each other.
#[derive(Clone)]
pub struct AgentCoordinator {
    client: Client,
}

impl AgentCoordinator {
    pub fn new(client: Client) -> Self {
        Self { client }
    }

    /// Sends a text payload command to another bot/agent.
    ///
    /// The payload is typically a serialized JSON string. The message is sent
    /// silently so it won't disturb users.
    pub async fn send_command<C: Into<PeerRef>>(
        &self,
        peer: C,
        command_name: &str,
        payload: &str,
    ) -> Result<(), sgram_mtsender::InvocationError> {
        let text = format!("__AGENT_CMD__:{}:{}", command_name, payload);

        let mut msg = InputMessage::new().text(text);
        msg = msg.silent(true);

        self.client.send_message(peer, msg).await?;
        Ok(())
    }

    /// Parses an incoming update to see if it's an agent command.
    /// Returns `Some((command_name, payload))` if it is, `None` otherwise.
    pub fn parse_command(update: &Update) -> Option<(String, String)> {
        if let Update::NewMessage(msg) = update
            && let Some(text) = msg.text().strip_prefix("__AGENT_CMD__:")
        {
            let parts: Vec<&str> = text.splitn(2, ':').collect();
            if parts.len() == 2 {
                return Some((parts[0].to_string(), parts[1].to_string()));
            }
        }
        None
    }
}
