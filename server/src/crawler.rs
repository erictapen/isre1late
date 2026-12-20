// SPDX-FileCopyrightText: 2023 Kerstin Humm <mail@erictapen.name>
//
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::cache::{delay_events_from_delay_record, CacheState};
use crate::models::*;
use crate::transport_rest_vbb_v6::{deserialize, HafasMsg, TripOverview};
use bus::Bus;
use diesel::pg::PgConnection;
use diesel::prelude::*;
use log::{debug, error, info};
use std::collections::{BTreeSet, HashMap};
use std::error::Error;
use std::thread::sleep;
use std::time::{Duration, Instant};
use time::OffsetDateTime;

const TRIPS_PATH: &str = "/trips";

fn fetch_json_and_store_in_db(
    db: &mut PgConnection,
    url: String,
    fetched_at: OffsetDateTime,
) -> Result<(i64, String), Box<dyn Error>> {
    use crate::schema::fetched_json;

    let response_text = reqwest::blocking::get(url.clone())?.text()?;
    let fetched_json = FetchedJson {
        fetched_at,
        url,
        body: response_text.clone(),
    };
    match &diesel::insert_into(fetched_json::table)
        .values(&fetched_json)
        .get_results::<SelectFetchedJson>(db)?[..]
    {
        [sfj] => Ok((sfj.id, response_text)),
        _ => Err("Invalid amount of rows returned".into()),
    }
}

fn hafas_base_url() -> String {
    std::env::var("HAFAS_BASE_URL").expect("HAFAS_BASE_URL must be set")
}

pub fn trips_url(trip_id: &str) -> String {
    format!(
        "{}{TRIPS_PATH}/{}",
        hafas_base_url(),
        urlencoding::encode(trip_id)
    )
}

/// How long we follow a trip we have not fetched any details for yet.
const DEFAULT_TRACKING: time::Duration = time::Duration::hours(4);

/// The time until which a trip should be followed: its expected arrival at the last stop, plus a
/// few minutes.
fn tracking_deadline(to: &TripOverview) -> Option<OffsetDateTime> {
    let last = to.trip.stopovers.last()?;
    let planned_arrival = last.plannedArrival?;
    Some(
        planned_arrival
            + time::Duration::seconds(last.arrivalDelay.unwrap_or(0).max(0))
            + time::Duration::minutes(5),
    )
}

/// The trips to fetch in this round: all currently running ones and those we still follow.
///
/// HAFAS sometimes drops a trip from the list of currently running trips before it has arrived,
/// so trips are followed until their deadline even if they are not listed anymore.
fn trips_to_fetch(
    listed: &[String],
    tracked: &mut HashMap<String, OffsetDateTime>,
    now: OffsetDateTime,
) -> Vec<String> {
    for id in listed {
        tracked.entry(id.clone()).or_insert(now + DEFAULT_TRACKING);
    }
    tracked.retain(|_, deadline| *deadline > now);
    let ids: BTreeSet<String> = listed.iter().chain(tracked.keys()).cloned().collect();
    ids.into_iter().collect()
}

pub fn crawler(
    db: &mut PgConnection,
    mut bus: Bus<DelayRecord>,
    mut cache_state: CacheState,
) -> Result<(), Box<dyn Error>> {
    // It looks like, HAFAS is only cabable of showing new state every 30seconds anyway.
    let loop_interval = Duration::from_secs(30);

    let mut tracked: HashMap<String, OffsetDateTime> = HashMap::new();

    loop {
        let next_execution = Instant::now() + loop_interval;

        let listed: Vec<String> = {
            info!("Fetching currently running trips.");
            let url = format!(
                "{}{TRIPS_PATH}?lineName=RE1&operatorNames=ODEG",
                hafas_base_url()
            );
            let fetched_at = OffsetDateTime::now_utc();
            match fetch_json_and_store_in_db(db, url, fetched_at)
                .map(|(_, json)| deserialize(&json))
            {
                Ok(Ok(HafasMsg::TripsOverview(res))) => {
                    res.trips.into_iter().map(|t| t.id).collect()
                }
                Ok(Ok(_)) => {
                    error!("HafasMsg is not a TripsOverview");
                    vec![]
                }
                Ok(Err(e)) => {
                    error!("Failed to deserialize trips overview: {}", e);
                    vec![]
                }
                Err(e) => {
                    error!("{}", e);
                    vec![]
                }
            }
        };

        let trip_ids = trips_to_fetch(&listed, &mut tracked, OffsetDateTime::now_utc());
        info!(
            "Fetched {} currently running trips, following {} trips.",
            listed.len(),
            trip_ids.len()
        );

        for trip_id in trip_ids {
            // With this endpoint, we can access the delay data per trip.
            let url = trips_url(&trip_id);
            info!("Fetching trip data from {}", url);
            let fetched_at = OffsetDateTime::now_utc();
            let (row_id, json) = match fetch_json_and_store_in_db(db, url, fetched_at) {
                Ok(fj) => fj,
                Err(e) => {
                    error!("{}", e);
                    continue;
                }
            };
            let trip_overview: TripOverview = match deserialize(&json) {
                Ok(HafasMsg::TripOverview(res)) => res,
                Ok(_) => {
                    error!("HafasMsg is not a TripOverview");
                    continue;
                }
                Err(e) => {
                    error!("Failed to deserialize trip overview: {}", e);
                    continue;
                }
            };

            if let Some(deadline) = tracking_deadline(&trip_overview) {
                tracked.insert(trip_id.clone(), deadline);
            }

            let delay_record = delay_record_from_trip_overview(trip_overview, row_id, fetched_at);
            debug!("{:?}", delay_record);
            if let Some(delay_record) = delay_record {
                bus.broadcast(delay_record.clone());

                use crate::schema::delay_records;
                diesel::insert_into(delay_records::table)
                    .values(&delay_record)
                    .execute(db)?;

                let delay_events: Vec<DelayEvent> =
                    delay_events_from_delay_record(&mut cache_state.trip_id_map, &delay_record);

                use crate::schema::delay_events;
                diesel::insert_into(delay_events::table)
                    .values(&delay_events)
                    .execute(db)
                    .unwrap();
            }
        }
        sleep(next_execution - Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn follows_trips_that_are_not_listed_anymore() {
        let now = datetime!(2026-12-20 21:00 UTC);
        let mut tracked = HashMap::new();

        let ids = trips_to_fetch(&["a".to_string(), "b".to_string()], &mut tracked, now);
        assert_eq!(ids, vec!["a", "b"]);

        // "a" arrives at 21:30, "b" at 21:05
        tracked.insert("a".to_string(), datetime!(2026-12-20 21:30 UTC));
        tracked.insert("b".to_string(), datetime!(2026-12-20 21:05 UTC));

        // Neither is listed anymore: "a" is still followed, "b" has arrived
        let later = datetime!(2026-12-20 21:10 UTC);
        assert_eq!(trips_to_fetch(&[], &mut tracked, later), vec!["a"]);
        assert_eq!(
            trips_to_fetch(&[], &mut tracked, datetime!(2026-12-20 21:31 UTC)),
            Vec::<String>::new()
        );
    }
}
