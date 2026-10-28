use reqwest::header::HeaderValue;
use serde::{Deserialize, Serialize};

use crate::error::AppError;

pub mod adopt_nexus_key;
mod client;
pub mod connect_nexus;
pub mod disconnect_nexus;
pub mod has_nexus_key;
mod key_store;
mod link;
pub mod nexus_download_url;
pub mod nexus_mod_details;
pub mod resolve_nxm_link;
pub mod set_nxm_handler;
mod sso;

const NXM_SCHEME: &str = "nxm";

#[derive(Serialize)]
pub struct NexusAccount {
    user_name: String,
    is_premium: bool,
}

#[derive(Deserialize)]
#[serde(try_from = "String")]
pub struct NexusApiKey {
    text: String,
    header: HeaderValue,
}

impl TryFrom<String> for NexusApiKey {
    type Error = AppError;

    fn try_from(text: String) -> Result<Self, AppError> {
        let header =
            HeaderValue::from_str(&text).map_err(|error| AppError::Custom(error.to_string()))?;
        Ok(Self { text, header })
    }
}
