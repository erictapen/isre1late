-- SPDX-FileCopyrightText: 2026 Kerstin Humm <mail@erictapen.name>
--
-- SPDX-License-Identifier: GPL-3.0-or-later

-- delay_records.fetched_json_id and delay_events.from_id/to_id keep their values, they just don't
-- reference a row anymore.
ALTER TABLE delay_records DROP CONSTRAINT IF EXISTS delay_records_fetched_json_id_fkey;
ALTER TABLE delay_events DROP CONSTRAINT IF EXISTS delay_events_from_id_fkey;
ALTER TABLE delay_events DROP CONSTRAINT IF EXISTS delay_events_to_id_fkey;

-- fetched_json.id used to supply delay_records.fetched_json_id, so that column's own BIGSERIAL
-- sequence was never advanced. The crawler draws from it from now on, so it has to continue where
-- the fetched_json ids left off, or it would collide with the rows that are already there.
SELECT setval(
    pg_get_serial_sequence('delay_records', 'fetched_json_id'),
    COALESCE((SELECT MAX(fetched_json_id) FROM delay_records), 0) + 1,
    false
);

DROP TABLE IF EXISTS fetched_json;
