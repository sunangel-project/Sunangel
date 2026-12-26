use anyhow::Error;
use dotenv::dotenv;
use log::info;
use messages_common::handle_messages;
use sky_service::messaging::{self, GROUP, handle_message_fun};

#[tokio::main]
async fn main() -> Result<(), Error> {
    dotenv()?;
    env_logger::init();

    info!("Starting up (version {})", version_common::BACKEND_VERSION);

    let (jetstream, store) = messaging::setup_nats().await;
    let messages = messaging::messages(&jetstream).await;

    handle_messages(
        &jetstream,
        GROUP,
        messages,
        handle_message_fun(&jetstream, &store),
    )
    .await;

    Ok(())
}
