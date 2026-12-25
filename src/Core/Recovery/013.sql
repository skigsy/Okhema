-- Copyright (C) 2026 Micah Robertson
-- SPDX-License-Identifier: AGPL-3.0-only

-- Preserve the claim during a native wait, including a failed observer read.
DROP VIEW active_attempts;
CREATE VIEW active_attempts(job,kind,generation,can_write) AS
 SELECT job,'app',generation,pending=0 AND running=1 AND stopped=0 AND terminal=0
 FROM app_attempts WHERE retired=0
 UNION ALL
 SELECT job,'runner',generation,0 FROM agent_runs WHERE retired=0
 UNION ALL
 SELECT job,'dispatch',1,state='running' FROM dispatches
 WHERE state IN ('uncertain','running','waiting','settling','archiving','held');
