-- SPDX-FileCopyrightText: 2026 Kerstin Humm <mail@erictapen.name>
--
-- SPDX-License-Identifier: GPL-3.0-or-later

-- The archived urls and bodies are gone for good, so this only brings back the empty table and its
-- indexes. The foreign keys can't be restored either, as the ids they pointed at don't exist
-- anymore.
CREATE TABLE IF NOT EXISTS fetched_json
          ( id BIGSERIAL NOT NULL PRIMARY KEY
          , fetched_at TIMESTAMP WITH TIME ZONE NOT NULL
          , url TEXT NOT NULL
          , body TEXT NOT NULL
          );

CREATE INDEX fetched_json_fetched_at_index ON fetched_json (fetched_at);
CREATE INDEX fetched_json_url_index ON fetched_json (url);
