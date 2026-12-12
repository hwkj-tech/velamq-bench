ALTER TABLE agent_tasks ADD COLUMN control_revision INTEGER NOT NULL DEFAULT 0;
ALTER TABLE agent_tasks ADD COLUMN rate_quotas_json TEXT NOT NULL DEFAULT '[]';
