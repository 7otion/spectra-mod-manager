use serde::{Deserialize, Serialize};

use super::{API, client, fetch_json};
use crate::error::AppError;

const GRAPHQL: &str = "https://api.nexusmods.com/v2/graphql";
const GRAPH_QUERY: &str = "query Details($ids: [CompositeIdInput!]!) { legacyMods(ids: $ids) { nodes { tags { name } modRequirements { nexusRequirements(count: 50) { nodes { modId gameId modName externalRequirement url notes } } } } } }";

#[derive(Deserialize, Serialize)]
pub struct ModDetails {
    name: String,
    game_id: u32,
    summary: Option<String>,
    description: Option<String>,
    version: Option<String>,
    created_timestamp: i64,
    updated_timestamp: i64,
    author: Option<String>,
    uploaded_by: Option<String>,
    picture_url: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    requirements: Vec<NexusRequirement>,
}

#[derive(Deserialize, Serialize)]
pub struct NexusRequirement {
    mod_id: u32,
    game_id: u32,
    mod_name: String,
    external: bool,
    url: String,
    notes: String,
}

#[derive(Serialize)]
struct GraphRequest {
    query: &'static str,
    variables: GraphVariables,
}

#[derive(Serialize)]
struct GraphVariables {
    ids: [CompositeId; 1],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CompositeId {
    game_id: u32,
    mod_id: u32,
}

#[derive(Deserialize)]
struct GraphReply {
    data: Option<GraphData>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GraphData {
    legacy_mods: GraphPage,
}

#[derive(Deserialize)]
struct GraphPage {
    nodes: Vec<GraphMod>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GraphMod {
    tags: Vec<Tag>,
    mod_requirements: RequirementsReply,
}

#[derive(Deserialize)]
struct Tag {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RequirementsReply {
    nexus_requirements: RequirementPage,
}

#[derive(Deserialize)]
struct RequirementPage {
    nodes: Vec<RequirementNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RequirementNode {
    mod_id: String,
    game_id: String,
    mod_name: String,
    external_requirement: bool,
    url: String,
    notes: String,
}

impl RequirementNode {
    fn into_requirement(self) -> NexusRequirement {
        NexusRequirement {
            mod_id: self.mod_id.parse().unwrap_or(0),
            game_id: self.game_id.parse().unwrap_or(0),
            mod_name: self.mod_name,
            external: self.external_requirement,
            url: self.url,
            notes: self.notes,
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn nexus_mod_details(
    api_key: String,
    domain: String,
    mod_id: u32,
) -> Result<ModDetails, AppError> {
    let client = client(&api_key)?;
    let mut details: ModDetails =
        fetch_json(&client, &format!("{API}/games/{domain}/mods/{mod_id}.json")).await?;
    match graph_of(&client, details.game_id, mod_id).await {
        Ok(Some(node)) => {
            details.tags = node.tags.into_iter().map(|tag| tag.name).collect();
            details.requirements = node
                .mod_requirements
                .nexus_requirements
                .nodes
                .into_iter()
                .map(RequirementNode::into_requirement)
                .collect();
        }
        Ok(None) => {}
        Err(error) => {
            tracing::warn!("couldn't read Nexus tags and requirements for mod {mod_id}: {error}")
        }
    }
    Ok(details)
}

async fn graph_of(
    client: &reqwest::Client,
    game_id: u32,
    mod_id: u32,
) -> Result<Option<GraphMod>, AppError> {
    let request = GraphRequest {
        query: GRAPH_QUERY,
        variables: GraphVariables {
            ids: [CompositeId { game_id, mod_id }],
        },
    };
    let response = client.post(GRAPHQL).json(&request).send().await?;
    let status = response.status();
    if !status.is_success() {
        return Err(AppError::Custom(format!("GraphQL answered {status}")));
    }
    let reply: GraphReply = response.json().await?;
    Ok(reply
        .data
        .and_then(|data| data.legacy_mods.nodes.into_iter().next()))
}
