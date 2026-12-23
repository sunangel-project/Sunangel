use anyhow::Error;
use dotenv::dotenv;
use log::info;
use messages_common::handle_messages;
use sky_service::messaging::{self, GROUP, handle_message};

#[tokio::main]
async fn main() -> Result<(), Error> {
    dotenv()?;
    env_logger::init();

    info!("Starting up (version {})", version_common::BACKEND_VERSION);

    let (jetstream, store) = messaging::setup_nats().await;
    let messages = messaging::messages(&jetstream).await;

    handle_messages(
        &(jetstream.clone()),
        GROUP,
        messages,
        async move |message| handle_message(&jetstream, &message, &store).await,
    )
    .await;

    Ok(())
}
