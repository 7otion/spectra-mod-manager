use reqwest::header::{HeaderMap, HeaderValue};
use reqwest::{Response, StatusCode};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::key_store::NexusKeyStore;
use super::link::NxmLink;
use super::{NexusAccount, NexusApiKey};
use crate::blocking;
use crate::error::AppError;

const API: &str = "https://api.nexusmods.com/v1";
const GRAPHQL: &str = "https://api.nexusmods.com/v2/graphql";

pub struct Nexus {
    http: reqwest::Client,
}

#[derive(Deserialize)]
struct ValidatedUser {
    name: String,
    is_premium: bool,
}

#[derive(Deserialize)]
struct DownloadLink {
    #[serde(rename = "URI")]
    uri: String,
}

#[derive(Deserialize)]
struct Failure {
    message: Option<String>,
}

impl Nexus {
    pub fn new(api_key: &NexusApiKey) -> Result<Self, AppError> {
        let mut headers = HeaderMap::new();
        headers.insert("apikey", api_key.header.clone());
        headers.insert("accept", HeaderValue::from_static("application/json"));
        let http = reqwest::Client::builder()
            .default_headers(headers)
            .user_agent(concat!("SpectraModManager/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self { http })
    }

    pub async fn connected() -> Result<Self, AppError> {
        let api_key = blocking::run(NexusKeyStore::load)
            .await?
            .ok_or_else(|| AppError::Custom("Nexus Mods isn't connected.".to_owned()))?;
        Self::new(&api_key)
    }

    pub async fn validate(self) -> Result<Option<NexusAccount>, AppError> {
        let response = self
            .http
            .get(format!("{API}/users/validate.json"))
            .send()
            .await?;
        if matches!(
            response.status(),
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
        ) {
            return Ok(None);
        }
        let user: ValidatedUser = Self::read_json(response).await?;
        Ok(Some(NexusAccount {
            user_name: user.name,
            is_premium: user.is_premium,
        }))
    }

    pub async fn mod_details<T: DeserializeOwned>(
        &self,
        domain: &str,
        mod_id: u32,
    ) -> Result<T, AppError> {
        self.get_json(&format!("games/{domain}/mods/{mod_id}.json"), &[])
            .await
    }

    pub async fn file_details<T: DeserializeOwned>(&self, link: &NxmLink) -> Result<T, AppError> {
        self.get_json(&format!("{}.json", Self::file_path(link)), &[])
            .await
    }

    pub async fn download_url(&self, link: &NxmLink) -> Result<String, AppError> {
        let mut query = Vec::new();
        if let Some(key) = &link.key {
            query.push(("key", key.clone()));
        }
        if let Some(expires) = link.expires {
            query.push(("expires", expires.to_string()));
        }
        let links: Vec<DownloadLink> = self
            .get_json(
                &format!("{}/download_link.json", Self::file_path(link)),
                &query,
            )
            .await?;
        links
            .into_iter()
            .next()
            .map(|link| link.uri)
            .ok_or_else(|| AppError::Custom("Nexus Mods offered no download server.".to_owned()))
    }

    pub async fn graph<T: DeserializeOwned>(
        &self,
        request: &impl Serialize,
    ) -> Result<T, AppError> {
        self.post_json(GRAPHQL, request).await
    }

    async fn get_json<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T, AppError> {
        let mut request = self.http.get(format!("{API}/{path}")).build()?;
        if !query.is_empty() {
            request.url_mut().query_pairs_mut().extend_pairs(query);
        }
        Self::read_json(self.http.execute(request).await?).await
    }

    async fn post_json<T: DeserializeOwned>(
        &self,
        url: &str,
        body: &impl Serialize,
    ) -> Result<T, AppError> {
        Self::read_json(self.http.post(url).json(body).send().await?).await
    }

    async fn read_json<T: DeserializeOwned>(response: Response) -> Result<T, AppError> {
        let status = response.status();
        if status.is_success() {
            return Ok(response.json().await?);
        }
        let detail = response.text().await.unwrap_or_default();
        let message = serde_json::from_str::<Failure>(&detail)
            .ok()
            .and_then(|failure| failure.message)
            .unwrap_or_else(|| status.to_string());
        Err(AppError::from_status(
            status,
            format!("Nexus Mods: {message}"),
        ))
    }

    fn file_path(link: &NxmLink) -> String {
        format!(
            "games/{}/mods/{}/files/{}",
            link.domain, link.mod_id, link.file_id
        )
    }
}
