-- Copyright (C) 2026 Micah Robertson
-- SPDX-License-Identifier: AGPL-3.0-only

CREATE TABLE registry_sources(path TEXT PRIMARY KEY, digest TEXT NOT NULL);
CREATE TABLE plugin_approval(singleton INTEGER PRIMARY KEY CHECK(singleton=1), digest TEXT NOT NULL);
ALTER TABLE app_attempts ADD COLUMN delegated INTEGER NOT NULL DEFAULT 0;
ALTER TABLE app_attempts ADD COLUMN terminal INTEGER NOT NULL DEFAULT 0;
UPDATE app_attempts SET terminal=stopped, delegated=(identity LIKE '%delegated-task%');
ALTER TABLE app_attempts ADD COLUMN pin TEXT NOT NULL DEFAULT '';
CREATE TABLE coordinator(singleton INTEGER PRIMARY KEY CHECK(singleton=1),authority TEXT NOT NULL);

ALTER TABLE agent_runs ADD COLUMN retired INTEGER NOT NULL DEFAULT 0;
UPDATE agent_runs SET retired=1 WHERE job IN (SELECT id FROM jobs WHERE state<>'active' OR owner<>'okhema-runner');
-- The work claim remains the sole authority. These rows narrow it, never grant it.
CREATE VIEW active_attempts(job,kind,generation,can_write) AS
 SELECT job,'app',generation,pending=0 AND running=1 AND stopped=0 AND terminal=0
 FROM app_attempts WHERE retired=0
 UNION ALL
 SELECT job,'runner',generation,0 FROM agent_runs WHERE retired=0
 UNION ALL
 SELECT job,'dispatch',1,state='running' FROM dispatches WHERE state IN ('uncertain','running','settling','archiving','held');

ALTER TABLE app_attempts ADD COLUMN native_seq INTEGER;
-- The intent and source revision survive a crash between SQLite and the Markdown projection.
CREATE TABLE pending_assessments(job TEXT PRIMARY KEY REFERENCES jobs, generation INTEGER NOT NULL,
    body TEXT NOT NULL, proof TEXT NOT NULL, previous TEXT NOT NULL);
