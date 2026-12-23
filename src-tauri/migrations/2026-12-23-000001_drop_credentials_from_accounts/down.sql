-- The old logins are gone
ALTER TABLE accounts ADD COLUMN credentials TEXT;
