// SPDX-FileCopyrightText: 2023 Kerstin Humm <mail@erictapen.name>
//
// SPDX-License-Identifier: GPL-3.0-or-later

// I'd rather keep the names from the JSON representation.
#![allow(non_snake_case)]

use monostate::MustBe;
use serde::{Deserialize, Serialize};
use serde_with::DisplayFromStr;
use time::OffsetDateTime;

/// Sometimes the nginx server itself returns an error.
const BAD_GATEWAY_FRAGMENT: &str = "502 Bad Gateway";

/// Wrapper function that allows us to deserialize empty strings.
pub fn deserialize(json: &str) -> Result<HafasMsg, serde_json::Error> {
    serde_json::from_str(json).or_else(|e| {
        if json.is_empty() {
            Ok(HafasMsg::EmptyBody())
        } else if let Ok(json_value) = serde_json::from_str::<serde_json::Value>(json) {
            if json_value["trip"]["line"]["id"] != "re1" {
                Ok(HafasMsg::TripOverviewNotRE1())
            } else {
                Err(e)
            }
        } else if json.contains(BAD_GATEWAY_FRAGMENT) {
            Ok(HafasMsg::BadGatewayError())
        } else {
            Err(e)
        }
    })
}

/// Some kind of umbrella type for all the stuff we can receive from HAFAS.
#[derive(Deserialize, Debug)]
#[serde(untagged)]
pub enum HafasMsg {
    TripOverview(TripOverview),
    TripsOverview(TripsOverview),
    TransportRestErr(TransportRestErr),
    HafasErr(HafasErr),
    EmptyBody(),
    BadGatewayError(),
    TripOverviewNotRE1(),
}

#[derive(Deserialize, Debug)]
pub struct TransportRestErr {
    pub message: String,
    pub r#type: String,
    pub errno: String,
    pub code: String,
}

#[derive(Deserialize, Debug)]
pub struct HafasErr {
    pub message: String,
    pub isHafasError: MustBe!(true),
    pub hafasDescription: Option<String>,
}

/// Message we get from calling <https://v6.vbb.transport.rest/trips>
#[derive(Deserialize, Debug)]
pub struct TripsOverview {
    pub trips: Vec<Trip>,
}

/// Message we get from calling <https://v6.vbb.transport.rest/trips/{id}>
#[derive(Deserialize, Debug)]
pub struct TripOverview {
    pub trip: Trip,
    #[serde(with = "time::serde::timestamp::option")]
    pub realtimeDataUpdatedAt: Option<OffsetDateTime>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Trip {
    pub id: String,
    pub origin: TripOrigin,
    pub destination: TripDestination,
    #[serde(with = "time::serde::rfc3339::option")]
    pub departure: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    pub plannedDeparture: OffsetDateTime,
    pub currentLocation: Option<TripLocation>,
    pub stopovers: Vec<TripStopover>,
    pub departureDelay: Option<i64>,
    pub arrivalDelay: Option<i64>,
    #[serde(default)]
    pub cancelled: bool,
    #[serde(default)]
    pub line: Option<TripLine>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct TripLine {
    #[serde(default)]
    pub fahrtNr: Option<String>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct TripOrigin {
    pub name: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct TripDestination {
    pub name: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct TripLocation {
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct TripStopover {
    pub stop: TripStop,
    #[serde(with = "time::serde::rfc3339::option")]
    pub plannedArrival: Option<OffsetDateTime>,
    pub arrivalDelay: Option<i64>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub plannedDeparture: Option<OffsetDateTime>,
    pub departureDelay: Option<i64>,
    #[serde(default)]
    pub cancelled: bool,
}

#[serde_as]
#[derive(Serialize, Deserialize, Debug)]
pub struct TripStop {
    pub name: String,
    #[serde_as(as = "DisplayFromStr")]
    pub id: i64,
    #[serde(rename = "stationDHID", default)]
    pub station_dhid: Option<String>,
}

impl TripStop {
    /// Station ID taken from the DHID, e.g. "de:12069:900220249:1:50" -> 900220249.
    pub fn station_id(&self) -> i64 {
        station_id_from(self.id, self.station_dhid.as_deref())
    }
}

pub fn station_id_from(id: i64, station_dhid: Option<&str>) -> i64 {
    station_dhid
        .and_then(|dhid| dhid.split(':').nth(2))
        .filter(|part| part.len() == 9 && part.starts_with("900"))
        .and_then(|part| part.parse().ok())
        .unwrap_or(id)
}

#[cfg(test)]
mod station_id_tests {
    use super::station_id_from;

    #[test]
    fn station_id() {
        assert_eq!(
            station_id_from(300823001, Some("de:12069:900220249:1:50")),
            900220249
        );
        assert_eq!(
            station_id_from(300823001, Some("de:12069:900220249")),
            900220249
        );
        assert_eq!(
            station_id_from(900550094, Some("de:15003:8010224")),
            900550094
        );
        assert_eq!(station_id_from(900550094, None), 900550094);
    }
}
