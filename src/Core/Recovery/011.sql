-- Copyright (C) 2026 Micah Robertson
-- SPDX-License-Identifier: AGPL-3.0-only

CREATE TABLE agent_runs(
 job TEXT PRIMARY KEY REFERENCES jobs,
 system TEXT NOT NULL,
 generation INTEGER NOT NULL CHECK(generation>0),
 phase TEXT NOT NULL CHECK(phase IN ('running','stopping','paused','cancelled','complete')),
 digest TEXT NOT NULL
);
