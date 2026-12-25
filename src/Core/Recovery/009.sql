-- Copyright (C) 2026 Micah Robertson
-- SPDX-License-Identifier: MIT

ALTER TABLE observations ADD COLUMN kind TEXT NOT NULL DEFAULT 'manual' CHECK(kind IN ('manual','probe','verify'));
