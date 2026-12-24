
// Properties based on https://developers.google.com/maps/documentation/geocoding/guides-v3/requests-geocoding
use serde_json;
use reqwest;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Geocoding {
    pub key: String,

    // One of these depending on request type
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub latlng: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub place_id: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub components: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub result_type: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub location_type: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounds: Option<String>,
}

const scheme: str = "https";

impl Geocoding {
    pub fn to_query_string(&self) -> String {
        serde_urlencoded::to_string(self).expect("geocoding query serialization")
    }
}

pub async fn fetch(address: string) -> serde_json::Value{

  // Get the API_KEY from .env

  let mut request = Geocoding {
    address: address,
  };

  let codedQuery = request.to_query_string();

  // Add template string
  let response = reqwest::get().await?;

  Ok(response)
}
