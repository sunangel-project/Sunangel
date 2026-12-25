use std::time::Duration;

use anyhow::{Context as _, Error};
use async_nats::jetstream::{AckKind, Context, Message};
use bytes::Bytes;
use futures_util::StreamExt;
use log::{debug, error, info, warn};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::time::MissedTickBehavior;

use crate::{DEFAULT_ACK_WAIT, MessageStream, try_get_request_id};

const ERR_STREAM: &str = "ERRORS";

pub async fn handle_messages(
    jetstream: &Context,
    group: &str,
    mut messages: MessageStream,
    mut handle_message: impl AsyncFnMut(Message) -> anyhow::Result<()>,
) {
    // TODO: return to concurrently processing
    while let Some(message) = messages.next().await {
        info!("Received message {message:?}");

        match message {
            Ok(message) => {
                let handle_message_result =
                    tokio::time::timeout(Duration::from_mins(20), handle_message(message.clone()));
                tokio::pin!(handle_message_result);

                let mut interval = tokio::time::interval(DEFAULT_ACK_WAIT / 6);
                interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
                loop {
                    tokio::select! {
                        result = &mut handle_message_result => {
                            let result = result.map_err(|err| err.into()).flatten();
                            process_handle_message_result(jetstream, group, &message, result).await;
                            break;
                        },
                        _ = interval.tick() => {
                            debug!("sending out ack in progress");
                            if let Err(err) = message.ack_with(AckKind::Progress).await {
                                warn!("could not send in-progress message: {}", err)
                            }
                        },
                    }
                }
            }
            Err(err) => {
                error!("Problem with received message: {err}");
                send_error_without_message(jetstream, err.into())
                    .await
                    .unwrap_or_else(|err| error!("Could not send out error message: {err}"));
            }
        }
    }
}

async fn process_handle_message_result(
    jetstream: &Context,
    group: &str,
    message: &Message,
    result: anyhow::Result<()>,
) {
    debug!("received result: {result:?}");
    match result {
        Ok(()) => message
            .ack()
            .await
            .unwrap_or_else(|err| error!("Could not ack received message: {err}")),
        Err(err) => {
            error!("Could not handle received message: {err}");

            match send_error_with_message(jetstream, group, message, err).await {
                Ok(()) => message
                    .ack_with(AckKind::Term)
                    .await
                    .unwrap_or_else(|err| error!("Could not term received message: {err}")),
                Err(err) => error!("Could not send error message: {err}"),
            };
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct ErrorMessage {
    request_id: String,
    sender: String,
    reason: String,
    input: String,
}

async fn send_error_with_message(
    jetstream: &Context,
    group: &str,
    message: &Message,
    error: Error,
) -> Result<(), Error> {
    let request_id = try_get_request_id(&message.payload).unwrap_or("UNKNOWN".to_string());

    let payload = json!(ErrorMessage {
        request_id: request_id.clone(),
        sender: group.to_string(),
        reason: error.to_string(),
        input: format!("{message:?}"),
    })
    .to_string()
    .into();

    send_error(jetstream, format!("{ERR_STREAM}.{request_id}"), payload).await
}

async fn send_error_without_message(
    jetstream: &Context,
    error: async_nats::Error,
) -> Result<(), Error> {
    send_error(
        jetstream,
        format!("{ERR_STREAM}.api"),
        error.to_string().into(),
    )
    .await
    .context("could not send error message")
}

async fn send_error(jetstream: &Context, queue: String, payload: Bytes) -> Result<(), Error> {
    let published = jetstream.publish(queue, payload).await?;
    published.await?;

    Ok(())
}
