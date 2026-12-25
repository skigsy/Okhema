-- Copyright (C) 2026 Micah Robertson
-- SPDX-License-Identifier: MIT

ALTER TABLE systems ADD COLUMN check_cmd TEXT;
ALTER TABLE systems ADD COLUMN checked_at INTEGER;
CREATE INDEX observation_time ON observations(system,at DESC,id DESC);
