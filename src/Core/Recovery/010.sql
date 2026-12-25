-- Copyright (C) 2026 Micah Robertson
-- SPDX-License-Identifier: AGPL-3.0-only

-- Extension fields are opaque data, never checks or recovery steps.
ALTER TABLE systems ADD COLUMN metadata TEXT NOT NULL DEFAULT '{}';
ALTER TABLE edges ADD COLUMN metadata TEXT NOT NULL DEFAULT '{}';
CREATE TABLE registry(singleton INTEGER PRIMARY KEY CHECK(singleton=1), metadata TEXT NOT NULL);
INSERT INTO registry VALUES(1,'{}');

CREATE TABLE workspace(singleton INTEGER PRIMARY KEY CHECK(singleton=1), id TEXT NOT NULL, app TEXT);
INSERT INTO workspace(singleton,id) VALUES(1,lower(hex(randomblob(16))));
CREATE TABLE app_attempts(
 job TEXT NOT NULL REFERENCES jobs, generation INTEGER NOT NULL, owner TEXT NOT NULL,
 app TEXT NOT NULL, identity TEXT NOT NULL, revision INTEGER NOT NULL,
 pending INTEGER NOT NULL, stopped INTEGER NOT NULL, running INTEGER NOT NULL, since_event INTEGER NOT NULL,
 retired INTEGER NOT NULL DEFAULT 0,
 PRIMARY KEY(job,generation), UNIQUE(app,identity)
);
CREATE UNIQUE INDEX current_attempt ON app_attempts(job) WHERE retired=0;
