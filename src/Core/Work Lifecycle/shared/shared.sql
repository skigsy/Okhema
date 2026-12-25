-- Copyright (C) 2026 Micah Robertson
-- SPDX-License-Identifier: AGPL-3.0-only

-- Opt-in enrollment only. The underlying jobs, scopes and blocker view are
-- those used by the local CLI. Never create a parallel writable claims table.
CREATE TABLE shared_enrollment(singleton INTEGER PRIMARY KEY CHECK(singleton=1),
 generation TEXT NOT NULL CHECK(length(generation)>0),policy_digest TEXT NOT NULL CHECK(length(policy_digest)=64)) STRICT;
CREATE TABLE shared_watermark(singleton INTEGER PRIMARY KEY CHECK(singleton=1),
 revision INTEGER NOT NULL CHECK(revision>=0)) STRICT;
INSERT INTO shared_watermark VALUES(1,0);
CREATE TABLE shared_phase(
 ticket TEXT PRIMARY KEY REFERENCES jobs(id),
 phase TEXT NOT NULL CHECK(phase IN ('dispatching','investigating','working','executing','verifying','done','abandoned')),
 opened INTEGER NOT NULL DEFAULT(unixepoch()), closed INTEGER,
 fingerprint TEXT NOT NULL, message_id TEXT NOT NULL UNIQUE,
 CHECK((phase IN ('done','abandoned'))=(closed IS NOT NULL))
) STRICT;
CREATE VIEW work_owner AS
 SELECT j.id AS ticket,j.request_id,j.owner,p.phase,p.opened,j.deadline,p.closed,
        j.incident AS event_id,p.fingerprint,p.message_id
 FROM jobs j JOIN shared_phase p ON j.id=p.ticket;
CREATE VIEW work_scope AS SELECT job AS ticket,path AS scope FROM scopes;
CREATE VIEW work_log AS
 SELECT e.rowid AS seq,e.job AS ticket,e.at,e.action,e.note AS detail FROM events e;
CREATE TRIGGER append_work_log INSTEAD OF INSERT ON work_log BEGIN
 INSERT INTO events(job,owner,action,note,at)
 VALUES(NEW.ticket,(SELECT owner FROM jobs WHERE id=NEW.ticket),NEW.action,NEW.detail,coalesce(NEW.at,unixepoch()));
END;
CREATE TABLE work_request(
 request_id TEXT PRIMARY KEY, requester TEXT NOT NULL, parent TEXT REFERENCES jobs(id),
 scopes TEXT NOT NULL, evidence TEXT NOT NULL, opened INTEGER NOT NULL DEFAULT(unixepoch()),
 closed INTEGER, outcome TEXT
) STRICT;
CREATE INDEX work_request_active ON work_request(closed,opened);
CREATE TABLE work_notice(
 request_id TEXT NOT NULL REFERENCES work_request(request_id), recipient TEXT NOT NULL,
 reason TEXT NOT NULL, message_id TEXT UNIQUE NOT NULL, state TEXT NOT NULL,
 PRIMARY KEY(request_id,recipient,reason)
) STRICT;

-- An enrolled copy is deliberately invisible to older Solo writers.
-- Only the host adapter may open it, with an independent fence check.
PRAGMA user_version=1000013;
