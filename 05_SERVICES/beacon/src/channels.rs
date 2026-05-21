use crate::types::EscalationRecord;

#[derive(Debug, Clone)]
pub enum NotificationChannel { Webhook { url: String }, Log }

pub fn notify(record: &EscalationRecord, channels: &[NotificationChannel]) {
    for ch in channels {
        match ch {
            NotificationChannel::Log => {
                tracing::info!(
                    escalation_id = %record.escalation_id,
                    agent_id = %record.agent_id,
                    class = ?record.class,
                    "escalation created"
                );
            }
            NotificationChannel::Webhook { url } => {
                tracing::info!(url = %url, id = %record.escalation_id, "webhook (stub)");
            }
        }
    }
}
